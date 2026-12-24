/*
 * [INPUT]: 请求坐标、变换后的候选模型、地面水深、模型或寻路面命中
 * [OUTPUT]: 地表法线查询所用 XY、可复用的落点请求、显式 XYZ 或由 XY 推导的底座原点
 * [POS]: 所有摆放、移动和复制的统一落点语义
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{Model, World, bounds::Shape, model};
use crate::{
    sco::{Object, Vec3},
    terrain::Sample,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(untagged)]
pub enum Position {
    Ground([f32; 2]),
    Exact(Vec3),
    Snap(Snap),
}
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Snap {
    xy: [f32; 2],
    #[serde(default)]
    surface: Surface,
    face: Option<usize>,
    model: Option<Model>,
    near_z: Option<f32>,
    #[serde(default)]
    offset: f32,
    anchor: Option<Anchor>,
}
#[derive(Deserialize, Serialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Surface {
    #[default]
    Land,
    Ground,
    Water,
    Nav,
    Model,
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Anchor {
    Origin,
    Base,
}

impl Position {
    pub fn xy(self) -> [f32; 2] {
        match self {
            Self::Ground(p) => p,
            Self::Exact([x, y, _]) => [x, y],
            Self::Snap(s) => s.xy,
        }
    }
    pub fn support(self) -> Option<Model> {
        if let Self::Snap(s) = self {
            s.model
        } else {
            None
        }
    }
    pub fn resolve(self, world: &World, record: &[u8]) -> Result<Vec3> {
        match self {
            Self::Exact(p) => Ok(p),
            Self::Ground(xy) => Snap {
                xy,
                surface: Surface::Land,
                face: None,
                model: None,
                near_z: None,
                offset: 0.,
                anchor: None,
            }
            .resolve(world, record),
            Self::Snap(s) => s.resolve(world, record),
        }
    }
}
impl Snap {
    fn z(self, world: &World, q: &Sample) -> Result<f32> {
        ensure!(
            self.model.is_some() == (self.surface == Surface::Model),
            "model 必须与 surface=model 一起使用"
        );
        ensure!(
            self.near_z.is_none() || self.surface == Surface::Model,
            "near_z 仅用于 model"
        );
        ensure!(
            self.face.is_none() || self.surface == Surface::Nav,
            "face 仅用于 nav"
        );
        match self.surface {
            Surface::Nav => nav(q, self.face),
            Surface::Model => {
                let hits = world.model_hits(self.model.context("请指定 model")?, self.xy)?;
                Ok(model::choose(&hits, self.near_z)?.z)
            }
            Surface::Water => q.water_z.context("此处未检测到水面，请先 probe"),
            Surface::Land | Surface::Ground => {
                ensure!(
                    self.surface != Surface::Land || q.water_z.is_none(),
                    "落点 {:?} 位于水下，请选择岸上坐标或明确指定 water、nav、ground",
                    q.xy
                );
                q.ground_z.with_context(|| {
                    format!(
                        "无法贴地，{}。可提供明确的 XYZ",
                        q.reason.as_deref().unwrap_or("无地形")
                    )
                })
            }
        }
    }
    fn resolve(self, world: &World, record: &[u8]) -> Result<Vec3> {
        let o = Object::from_record(record)?;
        let q = world.land.sample(&world.src.scene, self.xy);
        let z = self.z(world, &q)?;
        let anchor = self
            .anchor
            .unwrap_or(if o.kind == "prop" && self.surface != Surface::Water {
                Anchor::Base
            } else {
                Anchor::Origin
            });
        let base = if anchor == Anchor::Base {
            Shape::of(world, &o)
                .with_context(|| {
                    format!("缺少 {} 的模型底座，请检查资源或指定 anchor=origin", o.name)
                })?
                .low()
                - o.position[2]
        } else {
            0.
        };
        Ok([self.xy[0], self.xy[1], z + self.offset - base])
    }
}
fn nav(q: &Sample, face: Option<usize>) -> Result<f32> {
    let mut hits = q
        .nav_face_z
        .iter()
        .filter(|(id, _)| face.is_none_or(|f| f == *id));
    let (_, z) = hits.next().context("未命中指定寻路面")?;
    ensure!(
        hits.all(|(_, h)| (h - z).abs() < 0.001),
        "此处有多层寻路面，请先 probe 并指定 face"
    );
    Ok(*z)
}
