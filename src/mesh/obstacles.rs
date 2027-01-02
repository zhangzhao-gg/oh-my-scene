/*
 * [INPUT]: assets 只读资源索引、BRF 物理面、球和胶囊以及 SCO 变换
 * [OUTPUT]: 按植被变体选择的静态碰撞体缓存、世界空间碰撞测试、多层行走面与检测预算
 * [POS]: 碰撞面按精确三角形检测，圆体使用保守包围盒
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::layout::World;
use crate::{
    layout::bounds::{Shape, axes, point, slope},
    sco::{Object, Vec3, height},
};
use anyhow::{Result, ensure};
use std::collections::HashMap;
#[derive(Default)]
pub struct Library {
    bodies: HashMap<String, Option<crate::assets::Body>>,
    faces: usize,
}
impl Library {
    pub fn lookup(&mut self, world: &World, o: &Object) -> Result<Option<Solid>> {
        let Some(d) = world.project.definition(o.kind, &o.name) else {
            return Ok(None);
        };
        let Some(key) = d.collision(o) else {
            return Ok(None);
        };
        if matches!(key, "" | "none" | "0") {
            return Ok(None);
        }
        let Some(c) = &world.catalog else {
            return Ok(None);
        };
        if !self.bodies.contains_key(key) {
            self.bodies.insert(key.to_owned(), c.collision(key)?);
        }
        let Some(body) = &self.bodies[key] else {
            return Ok(None);
        };
        self.faces += body.triangles.len() + body.capsules.len();
        ensure!(self.faces <= 3_000_000, "场景碰撞面过多");
        Ok(Solid::new(body, o))
    }
}
pub struct Solid {
    pub bounds: Shape,
    triangles: Vec<[Vec3; 3]>,
    boxes: Vec<Shape>,
}
impl Solid {
    pub fn near_support(&self, [x, y, z]: Vec3, range: f32) -> bool {
        self.bounds
            .intersects(&Shape::corridor([x, y, z - range], 0.01, 2. * range))
    }
    pub fn cost(&self) -> usize {
        self.triangles.len() + self.boxes.len()
    }
    pub fn supports(&self, x: f32, y: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.triangles
            .iter()
            .filter_map(move |&[a, b, c]| height(x, y, a, b, c).map(|z| (z, slope([a, b, c]))))
    }
    pub fn new(body: &crate::assets::Body, o: &Object) -> Option<Self> {
        let basis = axes(o);
        let at = |v| point(o.position, basis, v);
        let triangles = body.triangles.iter().map(|t| t.map(at)).collect::<Vec<_>>();
        let mut points = triangles.iter().flatten().copied().collect::<Vec<_>>();
        let mut boxes = vec![];
        for &(a, b, r) in &body.capsules {
            let radius = r * o.scale.iter().map(|n| n.abs()).fold(0., f32::max);
            let ends = [at(a), at(b)];
            boxes.push(Shape::box_of(&ends, radius));
            for p in ends {
                points.extend([p.map(|v| v - radius), p.map(|v| v + radius)]);
            }
        }
        if points.is_empty() {
            return None;
        }
        Some(Self {
            bounds: Shape::box_of(&points, 0.01),
            triangles,
            boxes,
        })
    }
    pub fn touches(&self, probe: &Shape) -> bool {
        self.boxes.iter().any(|b| b.intersects(probe))
            || self.triangles.iter().any(|&t| probe.triangle(t))
    }
    pub fn deck(&self, x: f32, y: f32, limit: f32) -> Option<f32> {
        self.triangles
            .iter()
            .filter_map(|&[a, b, c]| height(x, y, a, b, c).filter(|_| slope([a, b, c]) <= limit))
            .max_by(f32::total_cmp)
    }
}
