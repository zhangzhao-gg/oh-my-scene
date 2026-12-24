/*
 * [INPUT]: 场景种子、固定置换和梯度表
 * [OUTPUT]: 局部随机流、三维倍频噪声
 * [POS]: 地形生成的确定性数值层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::tables::{GRAD, PERM};
use crate::sco::Vec3;

pub(super) struct Random(pub u32);
impl Random {
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(214013).wrapping_add(2531011);
        ((self.0 >> 16) as usize & 0x7fff) % limit
    }
    pub fn next(&mut self) -> f32 {
        self.below(15817) as f32 / 15817.
    }
    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + self.next() * (to - from)
    }
}

fn weight(d: f32) -> f32 {
    let sq = d * d;
    1. - 3. * sq + 2. * sq * d.abs()
}
fn gradient([x, y, z]: [usize; 3]) -> Vec3 {
    let index = [x, y, z]
        .into_iter()
        .fold(0, |prev, i| PERM[(prev + i) & 255] as usize);
    GRAD[index]
}
fn noise(pos: Vec3, wavelength: f32) -> Vec3 {
    let scaled = pos.map(|v| (v + 1.) / wavelength);
    let base = scaled.map(f32::floor);
    let mut out = [0.; 3];
    for corner in 0..8 {
        let bit = |i: usize| (corner >> (2 - i)) & 1usize;
        let delta: Vec3 = std::array::from_fn(|i| scaled[i] - base[i] - bit(i) as f32);
        let g = gradient(std::array::from_fn(|i| {
            (base[i] as i32 as u8 as usize) + bit(i)
        }));
        let factor = delta.map(weight).into_iter().product::<f32>();
        for k in 0..3 {
            out[k] += delta[k] * factor * g[k];
        }
    }
    out
}
pub(super) fn field(pos: Vec3, wavelength: f32, octaves: usize, gain: f32) -> Vec3 {
    let mut signal = [0.; 3];
    let (mut amp, mut sum) = (1., 0.);
    for octave in 0..octaves {
        let sample = noise(pos, wavelength * amp);
        for k in 0..3 {
            signal[k] += sample[k] * amp;
        }
        sum += amp;
        amp *= if octave == 0 { gain } else { 0.61 };
    }
    signal.map(|v| v / sum)
}
