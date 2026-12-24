/*
 * [INPUT]: 已复读的候选场景、变更记录号、支撑关系、地形和静态几何
 * [OUTPUT]: 逐对象风险、针对性位置建议和覆盖范围
 * [POS]: 变更前检查与只读页面共用的报告，不能替代游戏碰撞验证
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{
    Model, World,
    bounds::{Faces, Shape},
};
use crate::{
    sco::{Object, Scene},
    terrain::Sample,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
pub struct Review {
    pub checked: usize,
    pub without_bounds: usize,
    pub truncated: bool,
    pub findings: Vec<Finding>,
}
#[derive(Serialize)]
pub struct Finding {
    pub id: usize,
    pub other: Option<usize>,
    pub code: &'static str,
    pub message: String,
}
impl Review {
    fn flag(
        &mut self,
        id: usize,
        other: Option<usize>,
        code: &'static str,
        msg: impl Into<String>,
    ) {
        if self.findings.len() >= 500 {
            self.truncated = true;
            return;
        }
        self.findings.push(Finding {
            id,
            other,
            code,
            message: msg.into(),
        })
    }
    fn surface(
        &mut self,
        id: usize,
        o: &Object,
        bounds: Option<Shape>,
        probe: &Sample,
        on_model: bool,
    ) {
        let z = bounds.map_or(o.position[2], |b| b.low());
        if probe.water_z.is_some_and(|level| z < level - 0.05) {
            self.flag(id, None, "underwater", "底部低于当前水位，请复核浸水深度");
        }
        if o.kind == "prop"
            && bounds.is_some_and(|b| {
                probe
                    .nav_face_z
                    .iter()
                    .any(|(_, h)| *h >= z - 0.25 && *h < z + 1. && b.high() > *h + 0.25)
            })
        {
            self.flag(id, None, "on_nav", "物件占用寻路面，检查通行宽度");
        }
        // ---- 桥面和地板可高于地形，仍应检查浸水和占道 ----
        if on_model {
            return;
        }
        let Some(ground) = probe.ground_z else {
            if let Some(reason) = &probe.reason {
                self.flag(id, None, "unknown_ground", reason);
            }
            return;
        };
        if probe
            .nav_face_z
            .iter()
            .any(|(_, h)| (h - z).abs() < 0.25 && *h > ground + 0.3)
        {
            return;
        }
        if probe.slope_deg.is_some_and(|v| v > 25.) {
            self.flag(id, None, "steep", "坡度超过 25°，检查倾斜或穿插");
        }
        let gap = z - probe.water_z.unwrap_or(ground);
        if gap > 0.25 {
            self.flag(
                id,
                None,
                "above_surface",
                format!("底部高出地表或水面约 {gap:.2} m，确认是否有支撑"),
            );
        }
        if z < ground - 0.25 && o.kind != "flora" {
            self.flag(
                id,
                None,
                "below_ground",
                format!("底部低于地形约 {:.2} m", ground - z),
            );
        }
    }
    fn footprint(&mut self, id: usize, world: &World, shape: Shape) {
        let Some(t) = &world.land.mesh else {
            return;
        };
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for [x, y, _] in shape.footprint() {
            let Some(z) = t.height([x, y]) else {
                self.flag(id, None, "outside", "模型边缘超出地形范围");
                return;
            };
            low = low.min(z);
            high = high.max(z);
        }
        if high - low > 0.45 {
            self.flag(
                id,
                None,
                "uneven",
                format!("模型四角地形高差约 {:.2} m", high - low),
            );
        }
    }
}
fn clearance(o: &Object) -> bool {
    matches!(o.kind, "entry" | "passage")
}
struct Checks<'a> {
    scene: &'a Scene,
    shapes: Vec<Option<Shape>>,
    changed: BTreeSet<usize>,
    supports: &'a BTreeMap<usize, Model>,
    original_ids: &'a [Option<usize>],
    faces: Faces,
}
impl Checks<'_> {
    fn overlap(
        &mut self,
        world: &World,
        id: usize,
        j: usize,
        a: Shape,
        b: Shape,
    ) -> Option<(&'static str, &'static str)> {
        let (o, other) = (&self.scene.objects[id], &self.scene.objects[j]);
        if let Some(&Model::Object(base)) = self.supports.get(&id)
            && self.original_ids[j] == Some(base)
        {
            return match self.faces.touches(world, other, &a.above_base()) {
                Some(false) => None,
                Some(true) => Some((
                    "support_overlap",
                    "支撑模型部分网格穿入物体，请检查放置高度",
                )),
                None => Some(("possible_overlap", "无法检查支撑模型与底座的接触")),
            };
        }
        if clearance(o) && clearance(other) {
            return Some(("spawn_overlap", "入口或通道净空重叠"));
        }
        let (body, region) = if clearance(other) { (o, b) } else { (other, a) };
        match self.faces.touches(world, body, &region) {
            Some(false) if clearance(o) || clearance(other) => None,
            Some(false) if self.faces.touches(world, o, &b) == Some(false) => None,
            Some(_) if clearance(o) || clearance(other) => {
                Some(("blocked_entry", "静态网格侵入入口或通道净空"))
            }
            Some(_) => Some(("overlap", "静态网格与另一个模型的包围盒相交")),
            None => Some(("possible_overlap", "包围盒重叠，未能完成逐面检查")),
        }
    }
    fn visit(&mut self, world: &World, id: usize, out: &mut Review) {
        let o = &self.scene.objects[id];
        let [x, y, _] = o.position;
        let q = world.land.sample(self.scene, [x, y]);
        out.checked += 1;
        let on_model = self.supports.contains_key(&id);
        out.surface(id, o, self.shapes[id], &q, on_model);
        let Some(shape) = self.shapes[id] else {
            out.flag(id, None, "missing_bounds", "找不到模型尺寸，无法检查相交");
            return;
        };
        if !clearance(o) && !on_model {
            out.footprint(id, world, shape);
        }
        for j in 0..self.shapes.len() {
            if id == j || j < id && self.changed.contains(&j) {
                continue;
            }
            let Some(other) = self.shapes[j] else {
                continue;
            };
            if !shape.intersects(&other) {
                continue;
            }
            if let Some((code, msg)) = self.overlap(world, id, j, shape, other) {
                let hit = &self.scene.objects[j];
                let name = match hit.kind {
                    "entry" => format!("入口点 {}", hit.number),
                    "passage" => format!("通道 {}", hit.number),
                    _ => hit.name.clone(),
                };
                out.flag(id, Some(j), code, format!("{msg} · #{j} {name}"));
            }
            if out.truncated {
                break;
            }
        }
    }
}
pub fn review(
    world: &World,
    scene: &Scene,
    changed: &[usize],
    supports: &BTreeMap<usize, Model>,
    original_ids: &[Option<usize>],
) -> Review {
    let mut out = Review::default();
    if changed.is_empty() {
        return out;
    }
    let shapes = scene
        .objects
        .iter()
        .map(|o| Shape::of(world, o))
        .collect::<Vec<_>>();
    out.without_bounds = shapes
        .iter()
        .zip(&scene.objects)
        .filter(|(s, o)| s.is_none() && matches!(o.kind, "prop" | "flora"))
        .count();
    let mut pass = Checks {
        scene,
        shapes,
        changed: changed.iter().copied().collect(),
        supports,
        original_ids,
        faces: Faces::default(),
    };
    for &id in changed {
        pass.visit(world, id, &mut out);
        if out.truncated {
            break;
        }
    }
    out
}
