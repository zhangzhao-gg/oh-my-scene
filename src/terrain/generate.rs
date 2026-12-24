/*
 * [INPUT]: scenes.txt 地形码、noise 的随机流和 river 的河床
 * [OUTPUT]: Warband 基础高度场与涂色前的地表权重
 * [POS]: 从六个 32 位字段重建确定性地形，独立于 SCO 编辑层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{
    noise::{Random, field},
    river,
};
use crate::sco::Vec3;
use anyhow::{Result, ensure};
use std::f32::consts::PI;

pub(super) const MOVES: [[i32; 2]; 8] = [
    [0, 1],
    [1, 1],
    [1, 0],
    [1, -1],
    [0, -1],
    [-1, -1],
    [-1, 0],
    [-1, 1],
];
#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub w: usize,
    pub h: usize,
    pub step: f32,
}
impl Grid {
    pub fn meters(self) -> [f32; 2] {
        [
            (self.w - 1) as f32 * self.step,
            (self.h - 1) as f32 * self.step,
        ]
    }
    pub fn point(self, i: usize, z: f32) -> Vec3 {
        [
            (i % self.w) as f32 * self.step,
            (i / self.w) as f32 * self.step,
            z,
        ]
    }
    pub fn neighbors(self, i: usize) -> impl Iterator<Item = (usize, usize)> {
        let (x, y) = (i % self.w, i / self.w);
        MOVES
            .iter()
            .enumerate()
            .filter_map(move |(dir, &[dx, dy])| {
                let nx = x.wrapping_add_signed(dx as isize);
                let ny = y.wrapping_add_signed(dy as isize);
                (nx < self.w && ny < self.h).then(|| (dir, ny * self.w + nx))
            })
    }
}
pub(super) struct Key {
    pub grid: Grid,
    terrain: u32,
    pub river_seed: u32,
    pub river: bool,
    pub deep: bool,
    pub region: u32,
    pub hill: f32,
    valley: f32,
    roughness: f32,
}
impl Key {
    pub fn parse(text: &str) -> Result<Self> {
        let s = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text);
        ensure!(
            (40..=48).contains(&s.len()) && s.bytes().all(|v| v.is_ascii_hexdigit()),
            "地形码无效"
        );
        let mut words = [0u32; 6];
        for (slot, bytes) in words.iter_mut().zip(s.as_bytes().rchunks(8)) {
            *slot = u32::from_str_radix(std::str::from_utf8(bytes)?, 16)?;
        }
        let [seed, water, _, size, biome, options] = words;
        let step = (options & 3) + 2;
        let samples = |v: u32| ((v & 1023) / step).clamp(40, 250) as usize + 1;
        Ok(Self {
            grid: Grid {
                w: samples(size),
                h: samples(size >> 10),
                step: step as f32,
            },
            terrain: seed & 0x7fffffff,
            river_seed: water & 0x7fffffff,
            river: size >> 31 != 0,
            deep: water >> 31 != 0,
            region: biome >> 28,
            hill: ((biome >> 7) & 127) as f32,
            valley: (biome & 127) as f32 / 100.,
            roughness: ((biome >> 14) & 127).min(99) as f32,
        })
    }
    pub fn generate(&self) -> Base {
        let mut rng = Random(self.terrain);
        let rock = rng.below(2);
        rng.next();
        if self.region == 2 {
            rng.next();
        }
        let [mx, my] = self.grid.meters();
        let spread = (mx + my) * 0.5 * rng.range(1., 1.5);
        let frequency = (mx + my) * 0.2 * rng.range(1., 1.5);
        let offset = std::array::from_fn(|_| rng.range(0., 10000.));
        let slope = self.valley_mask(offset, frequency);
        let mut heights = self.rim(offset, rng.range(7., 10.));
        self.hills(&mut heights, &slope, spread, &mut rng);
        let min = heights.iter().copied().fold(f32::INFINITY, f32::min);
        for z in &mut heights {
            *z -= min;
        }
        let mut rng = Random(self.river_seed);
        river::carve(self, &mut heights, frequency, &mut rng);
        smooth(self.grid, &mut heights, &mut rng);
        self.surface(heights, rock, &mut rng)
    }
    fn valley_mask(&self, offset: Vec3, frequency: f32) -> Vec<f32> {
        let grid = self.grid;
        if self.valley == 0. {
            return vec![1.; grid.w * grid.h];
        }
        (0..grid.w * grid.h)
            .map(|i| {
                let p = grid.point(i, 0.);
                let coord = std::array::from_fn(|k| p[k] + offset[k]);
                let n = field(coord, frequency, 2, 0.6).iter().sum::<f32>();
                let angle = (n * self.valley * 9.).clamp(0., 1.) * PI;
                (angle.cos() + 1.) * 0.45 + 0.1
            })
            .collect()
    }
    fn rim(&self, offset: Vec3, rise: f32) -> Vec<f32> {
        let Grid { w, h, .. } = self.grid;
        let mut z = vec![0.; w * h];
        // ---- 四角先沿 X 再沿 Y 更新，第二遍的采样高度包含第一遍 ----
        for axis in 0..2 {
            let stride = [1, w][axis];
            let n = [w, h][axis];
            for i in 0..13 {
                let envelope = ((1. - i as f32 / 13.) * 3.2).sin() * rise;
                for j in 0..[h, w][axis] {
                    for k in [i, n - 1 - i] {
                        let id = j * [w, 1][axis] + k * stride;
                        let p = self.grid.point(id, z[id]);
                        let v = field(std::array::from_fn(|k| p[k] + offset[k]), 40., 5, 0.6)[2];
                        z[id] = z[id].max((2. * v + 0.4) * envelope);
                    }
                }
            }
        }
        z
    }
    fn hills(&self, z: &mut [f32], slope: &[f32], spread: f32, rng: &mut Random) {
        let [w, h] = self.grid.meters();
        let bands = (spread / (2.0f32.powf((100. - self.roughness) * 0.045) * 4.)).max(2.);
        let end = bands.log2() as u32;
        let mut intensity = 1.;
        for pass in 0..=end {
            let divisor = (1u32 << pass) as f32;
            let width = spread / divisor;
            let fraction = if pass == end {
                (bands - divisor) / divisor
            } else {
                1.
            };
            let density = w * fraction * h / (width * width * 0.25);
            let count = ((density - 0.5).ceil() * rng.range(0.4, 0.6) * 30.) as usize;
            for _ in 0..count {
                let r = ((0..4).map(|_| rng.next()).sum::<f32>() * 0.125 + 0.05) * width;
                let y = (h + 2. * width) * rng.next() - width;
                let x = (w + 2. * width) * rng.next() - width;
                let peak = rng.range(0.2, 0.3) * r * intensity;
                self.raise(z, slope, [x, y], r, peak);
            }
            intensity -= 0.05;
        }
    }
    fn raise(&self, z: &mut [f32], slope: &[f32], [x, y]: [f32; 2], radius: f32, peak: f32) {
        let Grid { step, w, h } = self.grid;
        let limits = |v: f32, n: usize| {
            let start = ((v - radius) / step).ceil() as usize;
            let end = (((v + radius) / step).floor() + 1.) as usize;
            start..end.min(n)
        };
        for row in limits(y, h) {
            let dy = row as f32 * step - y;
            for col in limits(x, w) {
                let dx = col as f32 * step - x;
                let t = (dx * dx + dy * dy).sqrt() / radius;
                if t >= 1. {
                    continue;
                }
                let i = row * w + col;
                z[i] += ((t * PI).cos() + 1.) * 0.5 * peak * slope[i] * self.hill * 0.01;
            }
        }
    }
    fn surface(&self, mut z: Vec<f32>, rock: usize, rng: &mut Random) -> Base {
        let (soil, plant) = match self.region {
            2 => (5, 3),
            4 | 12 => (4, 0),
            5 | 13 => (6, 0),
            10 => (7, 3),
            11 => (7, 2),
            _ => (5, 2),
        };
        let barren = if soil == 6 { 0.26 } else { 0.19 };
        let mut mix = Vec::with_capacity(z.len());
        for (i, nz) in normals(self.grid, &z).into_iter().enumerate() {
            let mut earth = 1. - ((1. - nz - barren) * 12.).clamp(0., 1.);
            let green = if plant == 0 { 0. } else { grass(self.grid, i) };
            let vegetation = earth * green;
            if green > 0.99 {
                earth = 0.;
            }
            let gravel = if self.river && z[i] < 0. { 1. } else { 0. };
            mix.push([earth, vegetation, gravel]);
            if vegetation + earth < 0.5 {
                z[i] += rng.range(-0.5, 0.5) * (1. - earth) * self.grid.step * 0.7;
            }
        }
        Base {
            z,
            layers: [rock, soil, plant, 8],
            mix,
        }
    }
}

pub(super) struct Base {
    pub z: Vec<f32>,
    pub layers: [usize; 4],
    pub mix: Vec<[f32; 3]>,
}

fn grass(g: Grid, i: usize) -> f32 {
    let p = [(i % g.w) as f32, (i / g.w) as f32, 0.];
    (field(p, 15., 4, 0.6).iter().sum::<f32>() * 4.5 + 0.7).clamp(0., 1.)
}

fn smooth(g: Grid, z: &mut [f32], rng: &mut Random) {
    // ---- 战团按行原地平滑，同一行前一个结果参与下一个点 ----
    for i in 0..z.len() {
        let mut sum = z[i];
        let mut count = 1.;
        for (_, j) in g.neighbors(i) {
            sum += z[j];
            count += 1.;
        }
        z[i] += rng.range(0.2, 0.6) * (sum / count - z[i]).clamp(-10., 2.);
    }
}
fn unit([x, y, z]: Vec3) -> Vec3 {
    let len = (x * x + y * y + z * z).sqrt();
    [x / len, y / len, z / len]
}
fn normals(g: Grid, z: &[f32]) -> Vec<f32> {
    let mut sum = vec![[0.; 3]; z.len()];
    for a in (0..z.len() - g.w).filter(|i| i % g.w != g.w - 1) {
        let (b, c, d) = (a + 1, a + g.w, a + g.w + 1);
        let s = g.step;
        let faces = [
            (
                [a, b, c],
                unit([(z[a] - z[b]) * s, (z[a] - z[c]) * s, s * s]),
            ),
            (
                [b, d, c],
                unit([(z[c] - z[d]) * s, (z[b] - z[d]) * s, s * s]),
            ),
        ];
        for (tri, n) in faces {
            for id in tri {
                for (out, x) in sum[id].iter_mut().zip(n) {
                    *out += x;
                }
            }
        }
    }
    sum.into_iter().map(|v| unit(v)[2]).collect()
}
