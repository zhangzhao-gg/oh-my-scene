/*
 * [INPUT]: 最终场景、真实 BRF 碰撞、带参考高度的完整路线和身体尺寸
 * [OUTPUT]: 双向落脚采样、地形与植被变体等碰撞体身体盒检查、首次失败和缺失碰撞声明或资源
 * [POS]: 有界离散静态检查，不模拟角色控制器、动画或连续扫掠
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::obstacles::{Library, Solid};
use crate::{
    layout::{World, bounds::Shape},
    sco::Vec3,
    verification::Status,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}
fn radius() -> f32 {
    0.32
}
fn height() -> f32 {
    2.2
}
fn spacing() -> f32 {
    0.15
}
fn step() -> f32 {
    0.35
}
fn slope() -> f32 {
    45.
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteSpec {
    pub name: String,
    pub waypoints: Vec<Vec3>,
    #[serde(default = "yes")]
    pub bidirectional: bool,
    #[serde(default = "radius")]
    pub radius: f32,
    #[serde(default = "height")]
    pub height: f32,
    #[serde(default = "spacing")]
    pub sample_spacing: f32,
    #[serde(default = "step")]
    pub max_step: f32,
    #[serde(default = "slope")]
    pub max_slope: f32,
}
impl RouteSpec {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && self.name.len() <= 160
                && !self.name.contains(char::is_control),
            "路线名称无效"
        );
        ensure!(
            (2..=256).contains(&self.waypoints.len()),
            "路线需要 2 至 256 个路径点"
        );
        ensure!(
            self.waypoints
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 100000.),
            "路线坐标无效"
        );
        for (v, lo, hi) in [
            (self.radius, 0.1, 2.),
            (self.height, 0.5, 5.),
            (self.sample_spacing, 0.02, 0.5),
            (self.max_step, 0.01, 0.5),
            (self.max_slope, 0., 60.),
        ] {
            ensure!(
                v.is_finite() && (lo..=hi).contains(&v),
                "人物尺寸或路线检查参数越界"
            );
        }
        ensure!(
            self.height > self.max_step && self.sample_spacing <= self.radius,
            "采样间距不能超过半径，身体高度须大于步高"
        );
        ensure!(
            self.waypoints.windows(2).any(|p| p[0] != p[1]),
            "路线不能只有重合路径点"
        );
        ensure!(self.sample_count() <= 20000, "单条路线采样过多");
        Ok(())
    }
    fn sample_count(&self) -> usize {
        self.waypoints
            .windows(2)
            .map(|p| (distance(p[0], p[1]) / self.sample_spacing).ceil() as usize + 1)
            .sum()
    }
}
fn distance(a: Vec3, b: Vec3) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub segment: usize,
    pub position: Vec3,
    pub reason: String,
    pub object: Option<usize>,
}
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Direction {
    pub status: Status,
    pub samples: usize,
    pub failure: Option<Failure>,
}
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteResult {
    pub name: String,
    pub forward: Direction,
    pub reverse: Option<Direction>,
}
pub struct Walk<'a, 'b> {
    world: &'a World<'b>,
    solids: Vec<(usize, Solid)>,
    pub unresolved: Vec<String>,
    budget: usize,
    samples: usize,
}
impl<'a, 'b> Walk<'a, 'b> {
    pub fn new(world: &'a World<'b>) -> Result<Self> {
        let mut lib = Library::default();
        let mut solids = vec![];
        let mut unresolved = vec![];
        for (id, o) in world
            .src
            .scene
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| matches!(o.kind, "prop" | "flora"))
        {
            match lib.lookup(world, o) {
                Ok(Some(solid)) => solids.push((id, solid)),
                other => {
                    if world
                        .project
                        .definition(o.kind, &o.name)
                        .and_then(|d| d.collision(o))
                        .is_none_or(|key| !matches!(key, "" | "0" | "none"))
                    {
                        unresolved.push(format!("collision:{id}:{}", o.name));
                    }
                    if let Err(e) = other {
                        unresolved.push(format!("collision:{id}:{e:#}"));
                    }
                }
            }
        }
        if world.project.sites[&world.src.name].flags & 1 != 0 {
            unresolved.push("interior_collision_not_available_as_scene_props".into());
        }
        Ok(Self {
            world,
            solids,
            unresolved,
            budget: 120_000_000,
            samples: 0,
        })
    }
    pub fn check(&mut self, route: &RouteSpec) -> Result<RouteResult> {
        let forward = self.direction(route, &route.waypoints)?;
        let reverse = if route.bidirectional {
            let points = route.waypoints.iter().rev().copied().collect::<Vec<_>>();
            Some(self.direction(route, &points)?)
        } else {
            None
        };
        Ok(RouteResult {
            name: route.name.clone(),
            forward,
            reverse,
        })
    }
    fn support(&mut self, at: Vec3, q: &RouteSpec) -> Result<Option<f32>> {
        let [x, y, z] = at;
        let ground = self.world.land.ground_sample([x, y]);
        let mut hits = Vec::new();
        if let (Some(h), Some(s)) = (ground.ground_z, ground.slope_deg) {
            hits.push((h, s));
        }
        for (_, solid) in &self.solids {
            if !solid.near_support(at, q.max_step + 0.03) {
                continue;
            }
            self.budget = self
                .budget
                .checked_sub(solid.cost())
                .ok_or_else(|| anyhow::anyhow!("路线三角面检测预算耗尽，请拆分检查"))?;
            hits.extend(solid.supports(x, y));
        }
        Ok(hits
            .into_iter()
            .filter(|&(h, s)| (h - z).abs() <= q.max_step + 0.02 && s <= q.max_slope)
            .min_by(|a, b| (a.0 - z).abs().total_cmp(&(b.0 - z).abs()))
            .map(|h| h.0))
    }
    fn direction(&mut self, q: &RouteSpec, points: &[Vec3]) -> Result<Direction> {
        let mut samples = 0;
        let mut previous: Option<Vec3> = None;
        for (segment, ends) in points.windows(2).enumerate() {
            let n = (distance(ends[0], ends[1]) / q.sample_spacing)
                .ceil()
                .max(1.) as usize;
            for i in 0..=n {
                if segment > 0 && i == 0 {
                    continue;
                }
                self.samples += 1;
                ensure!(self.samples <= 100000, "路线总采样预算耗尽");
                samples += 1;
                let t = i as f32 / n as f32;
                let at: Vec3 = std::array::from_fn(|k| ends[0][k] + t * (ends[1][k] - ends[0][k]));
                let fail = |reason: &str, object| Direction {
                    status: Status::Fail,
                    samples,
                    failure: Some(Failure {
                        segment,
                        position: at,
                        reason: reason.into(),
                        object,
                    }),
                };
                let Some(center) = self.support(at, q)? else {
                    return Ok(fail("unsupported_or_steep", None));
                };
                let mut top = center;
                let mut bottom = center;
                for [u, v] in [
                    [-1., -1.],
                    [-1., 0.],
                    [-1., 1.],
                    [0., -1.],
                    [0., 1.],
                    [1., -1.],
                    [1., 0.],
                    [1., 1.],
                ] {
                    let Some(h) =
                        self.support([at[0] + u * q.radius, at[1] + v * q.radius, center], q)?
                    else {
                        return Ok(fail("unsupported_footprint", None));
                    };
                    top = top.max(h);
                    bottom = bottom.min(h);
                }
                if top - bottom > q.max_step {
                    return Ok(fail("footprint_step", None));
                }
                let foot = [at[0], at[1], top];
                if previous.is_some_and(|p| (p[2] - foot[2]).abs() > q.max_step + 0.001) {
                    return Ok(fail("step_height", None));
                }
                let shape = Shape::corridor(
                    [foot[0], foot[1], foot[2] + 0.02],
                    q.radius,
                    q.height - 0.02,
                );
                if let Some(terrain) = &self.world.land.mesh {
                    if terrain
                        .height([foot[0], foot[1]])
                        .is_some_and(|z| z > shape.low())
                    {
                        return Ok(fail("terrain_collision", None));
                    }
                    for triangle in terrain.triangles_in(
                        [foot[0] - q.radius, foot[1] - q.radius],
                        [foot[0] + q.radius, foot[1] + q.radius],
                    ) {
                        self.budget = self
                            .budget
                            .checked_sub(1)
                            .ok_or_else(|| anyhow::anyhow!("路线三角面检测预算耗尽，请拆分检查"))?;
                        if shape.triangle(triangle) {
                            return Ok(fail("terrain_collision", None));
                        }
                    }
                }
                for (id, solid) in &self.solids {
                    if !solid.bounds.intersects(&shape) {
                        continue;
                    }
                    self.budget = self
                        .budget
                        .checked_sub(solid.cost())
                        .ok_or_else(|| anyhow::anyhow!("路线三角面检测预算耗尽，请拆分检查"))?;
                    if solid.touches(&shape) {
                        return Ok(fail("body_collision", Some(*id)));
                    }
                }
                previous = Some(foot);
            }
        }
        Ok(Direction {
            status: if self.unresolved.is_empty() {
                Status::Pass
            } else {
                Status::Incomplete
            },
            samples,
            failure: None,
        })
    }
}
