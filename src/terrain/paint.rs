/*
 * [INPUT]: 基础网格与权重、按原点逐行对齐的 SCO 命名涂层与最终高程
 * [OUTPUT]: 每个顶点的混合权重、涂层编号表、每格三角形方向
 * [POS]: 探针与视图共用的地表分类
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::generate::{Base, Grid};
use crate::sco::Edits;

pub(crate) const KINDS: [&str; 11] = [
    "gray_stone",
    "brown_stone",
    "turf",
    "steppe",
    "snow",
    "earth",
    "desert",
    "forest",
    "pebbles",
    "village",
    "path",
];
pub(super) struct Layer {
    pub name: String,
    pub weights: Vec<u8>,
}
impl Layer {
    fn new(name: &str, len: usize) -> Self {
        Self {
            name: name.into(),
            weights: vec![0; len],
        }
    }
}
pub(super) fn blend(base: &Base, grid: Grid, edits: Option<&Edits>) -> Vec<Layer> {
    let size = base.z.len();
    let mut layers = KINDS
        .iter()
        .map(|n| Layer::new(n, size))
        .collect::<Vec<_>>();
    for (i, weights) in base.mix.iter().enumerate() {
        let mut remaining = 1.;
        for n in (0..3).rev() {
            let amount = weights[n] * remaining;
            layers[base.layers[n + 1]].weights[i] = (amount * 255.).round() as u8;
            remaining -= amount;
        }
        layers[base.layers[0]].weights[i] = (remaining * 255.).round() as u8;
    }
    let src_width = edits.map_or(grid.w, |e| e.size[0]);
    for (name, values) in edits.into_iter().flat_map(|e| &e.layers) {
        if !layers.iter().any(|l| l.name == *name) {
            layers.push(Layer::new(name, size));
        }
        for layer in &mut layers {
            let value = if layer.name == *name { 255u32 } else { 0 };
            for (out, &alpha) in super::overlap(&mut layer.weights, grid.w, values, src_width) {
                let a = u32::from(alpha);
                *out = ((value * a + u32::from(*out) * (255 - a) + 127) / 255) as u8;
            }
        }
    }
    layers.retain(|l| l.weights.iter().any(|&w| w != 0));
    layers
}
pub(super) fn split(grid: Grid, z: &[f32], layers: &[Layer]) -> Vec<u8> {
    let w = grid.w;
    let tags: Vec<_> = (0..z.len())
        .map(|i| {
            layers
                .iter()
                .enumerate()
                .max_by_key(|(_, l)| l.weights[i])
                .map(|(k, _)| k)
        })
        .collect();
    let mut diagonal = vec![0; z.len()];
    for a in (0..z.len() - w).filter(|i| i % w < w - 1) {
        let (b, c, d) = (a + 1, a + w, a + w + 1);
        // ---- 材质连续优先，同一材质时选择较低的对角 ----
        diagonal[a] = u8::from(match (tags[a] == tags[d], tags[b] == tags[c]) {
            (true, false) => true,
            (false, true) => false,
            _ => z[a] + z[d] <= z[b] + z[c],
        });
    }
    diagonal
}
