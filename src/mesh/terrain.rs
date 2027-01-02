/*
 * [INPUT]: 生成操作后的固定地形、原始分层、可选 BRUS 尾块、绝对高度网格和点或折线画笔
 * [OUTPUT]: 同尺寸高度网格或画笔的高差和材质增量，段外尾块原样保留
 * [POS]: 仅重新编码受影响的图层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use crate::terrain::KINDS;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Heightmap {
    op: String,
    grid: [usize; 2],
    step: f32,
    heights: Vec<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brush {
    op: String,
    center: Option<[f32; 2]>,
    path: Option<Vec<[f32; 2]>>,
    radius: f32,
    #[serde(default)]
    smooth: f32,
    strength: Option<f32>,
    height: Option<f32>,
    delta: Option<f32>,
    material: Option<String>,
}
fn distance([x, y]: [f32; 2], [a, b]: [f32; 2], [c, d]: [f32; 2]) -> f32 {
    let (u, v) = (c - a, d - b);
    let t = (((x - a) * u + (y - b) * v) / (u * u + v * v).max(1e-9)).clamp(0., 1.);
    (x - a - u * t).hypot(y - b - v * t)
}
impl Brush {
    fn points(
        &self,
        w: usize,
        h: usize,
        step: f32,
        budget: &mut usize,
    ) -> Result<Vec<(usize, f32)>> {
        let r = self.radius;
        ensure!(
            (0.01..=10000.).contains(&r) && (0.0..=r).contains(&self.smooth),
            "半径或羽化越界"
        );
        let line = match (&self.path, self.center) {
            (Some(v), None) if (2..=4096).contains(&v.len()) => v.as_slice(),
            (None, Some(p)) => &[p, p],
            _ => bail!("须提供 center 或至少两个点的 path"),
        };
        let mut weights = BTreeMap::<usize, f32>::new();
        for ab in line.windows(2) {
            ensure!(
                ab.iter().flatten().all(|n| n.abs() <= 100000.),
                "笔刷坐标越界"
            );
            let range = |k: usize, size: usize| {
                ((ab[0][k].min(ab[1][k]) - r) / step).ceil() as usize
                    ..=(((ab[0][k].max(ab[1][k]) + r) / step) as usize).min(size - 1)
            };
            for y in range(1, h) {
                for x in range(0, w) {
                    *budget = budget
                        .checked_sub(1)
                        .context("笔刷计算量过大，请缩小范围")?;
                    let d = distance([x as f32 * step, y as f32 * step], ab[0], ab[1]);
                    if d > r {
                        continue;
                    }
                    let a = if self.smooth == 0. {
                        1.
                    } else {
                        ((r - d) / self.smooth).clamp(0., 1.)
                    };
                    if a > 0. {
                        let v = weights.entry(y * w + x).or_default();
                        *v = v.max(a * a * (3. - 2. * a));
                    }
                }
            }
        }
        ensure!(!weights.is_empty(), "笔刷未覆盖格点，检查坐标和半径");
        Ok(weights.into_iter().collect())
    }
}
fn encode(id: i32, name: &str, raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    word(&mut out, name.len());
    out.extend(name.as_bytes());
    word(&mut out, 1);
    let n = raw.len() / stride;
    let blank = |i: usize| raw[i * stride..(i + 1) * stride].iter().all(|&b| b == 0);
    let mut i = 0;
    while i < n {
        let start = i;
        while i < n && blank(i) {
            i += 1;
        }
        word(&mut out, i - start);
        if i == n {
            break;
        }
        let start = i;
        while i < n && !blank(i) {
            i += 1;
        }
        word(&mut out, i - start);
        out.extend(&raw[start * stride..i * stride]);
    }
    out
}
fn mean(z: &[f32], i: usize, w: usize) -> f32 {
    let mut sum = 0.;
    let mut n = 0.;
    for y in (i / w).saturating_sub(1)..=(i / w + 1).min(z.len() / w - 1) {
        for x in (i % w).saturating_sub(1)..=(i % w + 1).min(w - 1) {
            sum += z[y * w + x];
            n += 1.;
        }
    }
    sum / n
}
pub fn apply(world: &World, ops: &[Value], report: &mut Vec<Value>) -> Result<Vec<u8>> {
    let s = &world.src.scene;
    let t = world
        .land
        .mesh
        .as_ref()
        .context("仅支持具有确定地形码与网格的场景")?;
    let (w, h, step) = t.extent();
    let mut z = t.z.clone();
    let mut masks = BTreeMap::new();
    let mut elevated = false;
    let mut budget = 16_000_000usize;
    let mut raw = s
        .terrain
        .as_ref()
        .map(|e| e.raw.clone())
        .unwrap_or_default();
    let mut original = s
        .terrain
        .as_ref()
        .map(|e| e.elevation.clone())
        .unwrap_or_default();
    original.resize(z.len(), 0.);
    for op in ops.iter().filter(|v| brush(v)) {
        if op["op"] == "terrain.heightmap" {
            let map: Heightmap = serde_json::from_value(op.clone())?;
            ensure!(
                map.grid == [w, h] && map.step == step,
                "高度图 grid 或 step 与目标地形不一致"
            );
            ensure!(
                map.heights.len() == z.len(),
                "高度图 heights 数量与 grid 不一致"
            );
            ensure!(
                map.heights
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 100000.),
                "高度图包含无效或越界高度"
            );
            report.push(json!({"op":map.op,"grid":map.grid,"step":map.step,"points":z.len()}));
            z = map.heights;
            elevated = true;
            continue;
        }
        let b: Brush = serde_json::from_value(op.clone())?;
        ensure!(
            b.material.is_none() || b.op == "terrain.paint",
            "material 只适用于 paint"
        );
        ensure!(
            b.height.is_none() || b.op == "terrain.flatten",
            "height 只适用于 flatten"
        );
        ensure!(
            b.delta.is_none() || matches!(b.op.as_str(), "terrain.raise" | "terrain.lower"),
            "delta 只适用于升降"
        );
        let pts = b.points(w, h, step, &mut budget)?;
        let strength = b.strength.unwrap_or(1.);
        ensure!((0.0..=1.).contains(&strength), "strength 须在 0 到 1 之间");
        report.push(json!({"op":b.op,"points":pts.len()}));
        if b.op == "terrain.paint" {
            let name = b.material.context("缺少 material")?;
            let id = KINDS
                .iter()
                .position(|&n| n == name)
                .context("未知地表材质")? as i32;
            let mask = masks.entry(id).or_insert_with(|| {
                s.terrain
                    .iter()
                    .flat_map(|e| &e.layers)
                    .find(|l| l.0 == name)
                    .map(|l| l.1.clone())
                    .unwrap_or_else(|| vec![0; z.len()])
            });
            for (i, a) in pts {
                mask[i] = (mask[i] as f32 * (1. - a) + 255. * strength * a).round() as u8;
            }
            continue;
        }
        elevated = true;
        let mut updates = Vec::with_capacity(pts.len());
        for (i, a) in pts {
            let target = match b.op.as_str() {
                "terrain.flatten" => b.height.context("缺少目标 height")?,
                "terrain.raise" | "terrain.lower" => {
                    let v = b.delta.context("缺少正数 delta")?;
                    ensure!(v > 0., "delta 须为正数");
                    z[i] + if b.op.ends_with("raise") { v } else { -v }
                }
                "terrain.smooth" => mean(&z, i, w),
                _ => bail!("未知地形操作 {}", b.op),
            };
            let next = z[i] + a * strength * (target - z[i]);
            ensure!(next.abs() <= 100000., "高度越界");
            updates.push((i, next));
        }
        for (i, next) in updates {
            z[i] = next;
        }
    }
    let mut replace = |id: i32, name: &str, data: Vec<u8>| -> Result<()> {
        let mut hits = raw.iter_mut().filter(|(n, s, _)| *n == id || s == name);
        if let Some(layer) = hits.next() {
            ensure!(
                layer.0 == id
                    && (layer.1 == name || (id == -7793 && layer.1.is_empty()))
                    && hits.next().is_none(),
                "涂层名称与编号不匹配或重复"
            );
            layer.2 = data;
        } else {
            raw.push((id, name.into(), data));
        }
        Ok(())
    };
    for (id, mask) in masks {
        let name = KINDS[id as usize];
        replace(id, name, encode(id, name, &mask, 1))?;
    }
    if elevated {
        let values: Vec<u8> = original
            .iter()
            .enumerate()
            .flat_map(|(i, v)| (v + (z[i] - t.z[i])).to_le_bytes())
            .collect();
        replace(
            -7793,
            "ground_elevation",
            encode(-7793, "ground_elevation", &values, 4),
        )?;
    }
    let mut out = world.src.data[..s.terrain_at].to_vec();
    out.extend(0xff4ad1a6u32.to_le_bytes());
    word(&mut out, 12 + raw.iter().map(|l| l.2.len()).sum::<usize>());
    for n in [raw.len(), w, h] {
        word(&mut out, n);
    }
    for (_, _, layer) in raw {
        out.extend(layer);
    }
    if let Some(edits) = &s.terrain {
        out.extend_from_slice(&edits.brus);
    }
    Ok(out)
}
