/*
 * [INPUT]: 最终道具、地形网格、BRF 碰撞网格、水位与桥面采样
 * [OUTPUT]: 地面寻路网格和未解析阻挡统计
 * [POS]: 单层寻路初稿生成器
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use crate::layout::{
    Model,
    bounds::{Shape, slope},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    op: String,
    region: String,
    avoid_buildings: bool,
    include_bridges: bool,
    step: Option<f32>,
    max_slope: Option<f32>,
    max_depth: Option<f32>,
}
pub fn apply(world: &World, s: &mut Scene, v: &Value) -> Result<Value> {
    let opts: Settings = serde_json::from_value(v.clone())?;
    ensure!(
        opts.region == "entire_scene",
        "仅支持明确指定 entire_scene 的整体重建"
    );
    let t = world.land.mesh.as_ref().context("需要确定的地形")?;
    let (w, h, spacing) = t.extent();
    let step = opts.step.unwrap_or(spacing);
    let limit = opts.max_slope.unwrap_or(38.);
    let depth = opts.max_depth.unwrap_or(0.35);
    ensure!(
        (1.0..=16.).contains(&step) && (1.0..=65.).contains(&limit) && (0.0..=10.).contains(&depth),
        "步长、坡度或水深越界"
    );
    let cols = ((w - 1) as f32 * spacing / step).floor() as usize + 1;
    let rows = ((h - 1) as f32 * spacing / step).floor() as usize + 1;
    ensure!(rows * cols <= 300_000, "网格过密，请调大 step");
    let mut missing = vec![];
    let mut bridges = vec![];
    let mut blocks = vec![];
    let mut bodies = super::obstacles::Library::default();
    let mut exact = 0;
    for (id, o) in s
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o.kind, "prop" | "flora"))
    {
        let bridge = opts.include_bridges && o.name.to_lowercase().contains("bridge");
        if !bridge && !opts.avoid_buildings {
            continue;
        }
        let obstacle = bodies.lookup(world, o)?;
        if obstacle.is_some() {
            exact += 1;
        }
        let Some(shape) = obstacle
            .as_ref()
            .map(|b| b.bounds)
            .or_else(|| Shape::of(world, o))
        else {
            missing.push(id);
            continue;
        };
        if bridge {
            bridges.push((id, shape, obstacle))
        } else {
            blocks.push((shape, obstacle))
        }
    }
    ensure!(
        rows * cols * (blocks.len() + bridges.len()) <= 120_000_000,
        "计算量过大，请调大 step"
    );
    let mut vertices = vec![];
    let mut valid = vec![];
    let mut hits = 0;
    for j in 0..rows {
        for i in 0..cols {
            let (x, y) = (i as f32 * step, j as f32 * step);
            let mut z = t.height([x, y]).unwrap_or_else(|| {
                t.z[((y / spacing) as usize).min(h - 1) * w + ((x / spacing) as usize).min(w - 1)]
            });
            for (id, shape, body) in &bridges {
                if !shape.intersects(&Shape::corridor(
                    [x, y, shape.low() - 1.],
                    0.05,
                    shape.high() - shape.low() + 2.,
                )) {
                    continue;
                }
                if let Some(body) = body {
                    if let Some(h) = body.deck(x, y, limit).filter(|&h| h > z) {
                        z = h;
                        hits += 1;
                    }
                    continue;
                }
                if let Some(hit) = world
                    .model_hits(Model::Object(*id), [x, y])?
                    .iter()
                    .rev()
                    .find(|p| p.slope_deg <= limit && p.z > z)
                {
                    z = hit.z;
                    hits += 1;
                }
            }
            vertices.push([x, y, z]);
            valid.push(z >= t.plane - depth);
        }
    }
    let mut faces = vec![];
    for j in 0..rows - 1 {
        for i in 0..cols - 1 {
            let a = j * cols + i;
            let ids = [a, a + 1, a + cols + 1, a + cols];
            if !ids.iter().all(|&id| valid[id]) {
                continue;
            }
            let [p, q, r, u] = ids.map(|k| vertices[k]);
            if slope([p, q, r]).max(slope([p, r, u])) > limit {
                continue;
            }
            let center = [
                p[0] + step * 0.5,
                p[1] + step * 0.5,
                (p[2] + q[2] + r[2] + u[2]) * 0.25 + 0.18,
            ];
            let probe = Shape::corridor(center, step * 0.5 + 0.25, 1.75);
            if blocks.iter().any(|(b, body)| {
                b.intersects(&probe) && body.as_ref().is_none_or(|m| m.touches(&probe))
            }) {
                continue;
            }
            faces.push(ids.to_vec());
        }
    }
    ensure!(!faces.is_empty(), "未生成可通行面，请核对水位、坡度和阻挡");
    let mut ids = HashMap::new();
    s.vertices.clear();
    for v in faces.iter_mut().flatten() {
        *v = *ids.entry(*v).or_insert_with(|| {
            s.vertices.push(vertices[*v]);
            s.vertices.len() - 1
        });
    }
    s.faces = faces;
    s.tags = vec![(1, Some(0)); s.faces.len()];
    Ok(
        json!({"op":opts.op,"vertices":s.vertices.len(),"faces":s.faces.len(),"step":step,"unresolved":missing,"bridge_samples":hits,"blockers":blocks.len(),"brf_bodies":exact,"fallback_bounds":blocks.len()+bridges.len()-exact,"scope":"terrain_bodies_and_bounds"}),
    )
}
use std::collections::HashMap;
