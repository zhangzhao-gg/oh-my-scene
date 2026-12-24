/*
 * [INPUT]: 网格、山丘高程、河流种子和深水标志
 * [OUTPUT]: 基础地形的河床高差，保留随机序列供平滑使用
 * [POS]: 位于山丘生成与全图平滑之间的有界河道计算
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{
    generate::{Grid, Key, MOVES},
    noise::{Random, field},
};

type Point = [i32; 2];
type Direction = [f32; 2];
fn unit([x, y]: Direction) -> Direction {
    let len = (x * x + y * y).sqrt();
    if len > 0. {
        [x / len, y / len]
    } else {
        [0., 1.]
    }
}
fn direction(from: Point, to: Point) -> Direction {
    unit([(to[0] - from[0]) as f32, (to[1] - from[1]) as f32])
}
fn dot(a: Direction, b: Direction) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn index(g: Grid, [x, y]: Point) -> usize {
    y as usize * g.w + x as usize
}
fn origin(g: Grid, rng: &mut Random) -> Point {
    let edge = |n: usize, r: &mut Random| {
        let inset = 3 + r.below(4);
        if r.next() < 0.5 { n - 1 - inset } else { inset }
    };
    let span = |n: usize, r: &mut Random| 3 + r.below(n - 4);
    let [x, y] = if rng.next() >= 0.5 {
        [span(g.w, rng), edge(g.h, rng)]
    } else {
        [edge(g.w, rng), span(g.h, rng)]
    };
    [x as i32, y as i32]
}
fn outlet(g: Grid, start: Point, rng: &mut Random) -> Option<Point> {
    let size = [g.w, g.h];
    for _ in 0..50 {
        let mut end = [0; 2];
        let axis = usize::from(rng.next() >= 0.5);
        if rng.next() < 0.5 {
            end[axis] = size[axis] as i32;
        }
        end[1 - axis] = rng.below(size[1 - axis]) as i32;
        let dist = (end[0] - start[0]).abs() + (end[1] - start[1]).abs();
        if dist as f32 > (g.w + g.h - 2) as f32 * 0.7 {
            return Some(end);
        }
    }
    None
}
fn boundary(p: Point, delta: Point, g: Grid) -> f32 {
    let mut distance = 0;
    let mut outward = false;
    for (k, n) in [g.w, g.h].into_iter().enumerate() {
        let far = n as i32 - 21;
        distance += (20 - p[k]).max(0) + (p[k] - far).max(0);
        outward |= (p[k] <= 20 && delta[k] <= 0) || (p[k] >= far && delta[k] >= 0);
    }
    if outward {
        distance.min(24) as f32 * -0.04
    } else {
        0.
    }
}
fn choose(weights: [f32; 8], r: &mut Random) -> Option<usize> {
    let threshold = weights.iter().sum::<f32>() * r.next();
    let mut sum = 0.;
    weights.into_iter().position(|v| {
        sum += v;
        sum > threshold
    })
}
struct Path<'a> {
    key: &'a Key,
    z: &'a [f32],
    order: Vec<i32>,
    pos: Point,
    end: Point,
    heading: Direction,
    turns: i32,
}
impl Path<'_> {
    fn step(&self, k: usize) -> Point {
        [self.pos[0] + MOVES[k][0], self.pos[1] + MOVES[k][1]]
    }
    fn steer(&self, k: usize) -> Direction {
        let d = MOVES[k].map(|v| v as f32);
        let v = unit(d);
        unit(std::array::from_fn(|i| self.heading[i] * 0.9 + v[i] * 0.1))
    }
    fn weights(&self) -> ([f32; 8], bool) {
        let g = self.key.grid;
        let aim = direction(self.pos, self.end);
        let mut loops = false;
        let weights = std::array::from_fn(|k| {
            let next = self.step(k);
            let i = index(g, next);
            if self.order[i] != -2 {
                loops |= self.order[i] < self.turns - 30;
                return 0.;
            }
            let d = unit(MOVES[k].map(|v| v as f32));
            let mut fall = (self.z[index(g, self.pos)] - self.z[i]) * 0.9 * 3.;
            if fall < 0. {
                fall *= 0.25 - self.key.hill * 0.0022;
            }
            let w = fall
                + (dot(self.heading, d) + 0.7) * 0.75
                + (dot(aim, d) + 0.7) * 0.5 * 0.65
                + boundary(next, MOVES[k], g);
            w.max(0.) * w * w
        });
        (weights, loops)
    }
    fn follow(mut self, rng: &mut Random) -> Option<Vec<bool>> {
        let g = self.key.grid;
        self.order[index(g, self.pos)] = -1;
        let mut low = f32::INFINITY;
        while self.turns < self.z.len() as i32 {
            let (weights, loops) = self.weights();
            let Some(k) = choose(weights, rng) else {
                break;
            };
            let [x, y] = self.step(k);
            if x < 3 || y < 3 || x > g.w as i32 - 4 || y > g.h as i32 - 4 {
                break;
            }
            self.heading = self.steer(k);
            self.pos = [x, y];
            self.turns += 1;
            let i = index(g, self.pos);
            self.order[i] = self.turns;
            low = low.min(self.z[i]);
            if loops {
                break;
            }
        }
        (low < 3.5).then(|| self.order.iter().map(|n| *n != -2).collect())
    }
}
fn channel(key: &Key, z: &[f32], freq: f32, rng: &mut Random) -> Option<Vec<bool>> {
    let g = key.grid;
    let mut pos = [0, 0];
    for _ in 0..4 {
        let mut best = f32::NEG_INFINITY;
        for _ in 0..20 {
            let candidate = origin(g, rng);
            // ---- 引擎先评估当前点，再决定是否接受下一候选 ----
            let i = index(g, pos);
            let n = field(g.point(i, z[i]), freq, 2, 0.5).iter().sum::<f32>();
            if n >= best {
                pos = candidate;
                best = n;
            }
        }
        let Some(end) = outlet(g, pos, rng) else {
            continue;
        };
        let flow = Path {
            key,
            z,
            order: vec![-2; z.len()],
            pos,
            end,
            heading: direction(pos, end),
            turns: 0,
        };
        if let Some(mask) = flow.follow(rng) {
            return Some(mask);
        }
    }
    None
}
fn widen(g: Grid, mask: &mut [bool], first: bool) {
    let old = mask.to_vec();
    for (i, wet) in mask.iter_mut().enumerate() {
        *wet |= g
            .neighbors(i)
            .any(|(k, j)| old[j] && (!first || matches!(k, 2 | 4 | 5 | 6)));
    }
}
fn bed(g: Grid, z: &mut [f32], mask: Vec<bool>, level: f32) {
    for (v, wet) in z.iter_mut().zip(&mask) {
        if *wet {
            *v = level;
        }
    }
    for (i, height) in z.iter_mut().enumerate() {
        let mut blend = 0.0f32;
        for (k, _) in g.neighbors(i).filter(|&(_, j)| mask[j]) {
            blend = blend.max(if k % 2 == 0 { 0.5 } else { 0.35 });
        }
        *height += (level - *height) * blend;
    }
}
pub(super) fn carve(key: &Key, z: &mut [f32], freq: f32, rng: &mut Random) {
    let channel = key.river.then(|| channel(key, z, freq, rng)).flatten();
    let rolls = rng.below(3);
    let Some(mut mask) = channel else {
        return;
    };
    let g = key.grid;
    let passes = if key.deep {
        0
    } else {
        rolls.min(4usize.saturating_sub(g.step as usize))
    };
    widen(g, &mut mask, true);
    for _ in 0..passes {
        widen(g, &mut mask, false);
    }
    bed(g, z, mask, if key.deep { -2.3 } else { -1.3 });
}
