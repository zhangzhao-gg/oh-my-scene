/*
 * [INPUT]: MOD 或本体植被标记、地形码和叠加笔刷后的地表三角网
 * [OUTPUT]: 可复现的草、灌木、树、岩石估算分布与渲染批次
 * [POS]: 只读自然层，不参与 SCO 编号、落点、寻路或碰撞
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::super::{Landscape, Terrain, noise::Random};
use crate::project::{Def, Project};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

const GRASS: u64 = 0x80000;
const GREEN: u64 = 0x100000;
const ROCK: u64 = 0x200000;
const TREE: u64 = 0x400000;
const GROUPS: [&str; 4] = ["grass", "shrub", "tree", "rock"];
const LIMIT: [usize; 4] = [18000, 1500, 600, 450];
#[derive(Serialize, Default)]
pub struct Nature {
    pub summary: Value,
    pub batches: BTreeMap<String, Batch>,
}
#[derive(Serialize)]
pub struct Batch {
    pub proxy: bool,
    pub kind: &'static str,
    pub items: Vec<[f32; 5]>,
}
fn group(flags: u64) -> usize {
    if flags & GRASS != 0 {
        0
    } else if flags & TREE != 0 {
        2
    } else if flags & ROCK != 0 {
        3
    } else {
        1
    }
}
fn habitat(region: u32) -> u64 {
    match region {
        2 => 8,
        3 => 4,
        10 => 2048,
        11 => 1024,
        4 | 5 | 12 | 13 => 1 << region,
        _ => 0,
    }
}
fn suitable(t: &Terrain, xy: [f32; 2], flags: u64) -> Option<f32> {
    let (tri, b) = t.triangle(xy)?;
    let natural = t
        .layers
        .iter()
        .filter(|l| match l.name.as_str() {
            "turf" | "steppe" | "forest" => true,
            "snow" | "desert" => flags & GREEN == 0,
            _ => false,
        })
        .map(|l| (0..3).map(|i| b[i] * l.weights[tri[i]] as f32).sum::<f32>())
        .sum::<f32>()
        / 255.;
    if natural < 0.5 || t.normal(tri)[2] < 0.77 {
        return None;
    }
    let z = (0..3).map(|i| b[i] * t.z[tri[i]]).sum::<f32>();
    (z > t.plane + 0.05).then_some(z)
}
impl Nature {
    pub fn sample(land: &Landscape, p: &Project, game: Option<&Path>) -> Self {
        let Some(t) = land.mesh.as_ref() else {
            return Self::default();
        };
        let (defs, source) = match p.natural_defs(game) {
            Ok(v) => v,
            Err(e) => {
                return Self {
                    summary: json!({"estimated":true,"reason":e.to_string()}),
                    ..Default::default()
                };
            }
        };
        let [_, _, seed, _, biome, options] = t.code.0;
        let region = habitat(biome >> 28);
        let level = ((biome >> 21) & 127) as f32 / 127.;
        let [w, h] = t.grid.meters();
        let mut result = Self::default();
        let mut counts = [0; 4];
        let mut limited = false;
        let mut candidates = [0.; 4];
        let mut species = vec![];
        for d in &defs {
            if d.flags & region == 0 {
                continue;
            }
            let k = group(d.flags);
            if k == 0 && options & 4 != 0 {
                continue;
            }
            let n = ((d.flags >> 32) & 65535) as f32 * (w * h / 10000.);
            if n > 0. {
                species.push((d, k, n));
                candidates[k] += n
            }
        }
        // ---- 各物种单独使用种子，关草或刷一段路不会重排其他位置 ----
        for (d, k, n) in species {
            let ratio = (LIMIT[k] as f32 / candidates[k]).min(1.);
            let n = if k == 0 { n } else { n * level };
            limited |= ratio < 1. && n > 0.;
            let mut rng = Random((seed & 0x7fffffff) ^ d.index.wrapping_mul(0x9e3779b9));
            let attempts = ((n * ratio + rng.next()) as usize).min(LIMIT[k] - counts[k]);
            counts[k] += result.scatter(t, d, k, attempts, &mut rng);
        }
        let [grass, shrub, tree, rock] = counts;
        result.summary = json!({"estimated":true,"source":source,"limited":limited,"grass":grass,"shrub":shrub,"tree":tree,"rock":rock,"total":grass+shrub+tree+rock});
        result
    }
    fn scatter(
        &mut self,
        t: &Terrain,
        d: &Def,
        k: usize,
        attempts: usize,
        rng: &mut Random,
    ) -> usize {
        let [w, h] = t.grid.meters();
        let mut hits = 0;
        for _ in 0..attempts {
            let x = w * rng.next();
            let y = h * rng.next();
            let yaw = rng.next() * std::f32::consts::TAU;
            let size = rng.range(0.8, 1.2);
            let mesh = &d.meshes[rng.below(d.meshes.len())];
            let Some(z) = suitable(t, [x, y], d.flags) else {
                continue;
            };
            let batch = self.batches.entry(mesh.clone()).or_insert_with(|| Batch {
                proxy: false,
                kind: GROUPS[k],
                items: vec![],
            });
            batch.items.push([x, y, z, yaw, size]);
            hits += 1;
        }
        hits
    }
}
