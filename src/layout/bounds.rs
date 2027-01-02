/*
 * [INPUT]: assets 只读资源索引、BRF 首帧分件包围盒、面索引与 SCO 的 XYZ 基向量
 * [OUTPUT]: 世界坐标变换、底座高度、分离轴检测与固定三元索引的三角面复核和寻路净空
 * [POS]: 离线几何检查，不依赖渲染器或物理引擎
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::World;
use crate::assets::Geometry;
use crate::sco::{Object, Vec3};
use std::collections::BTreeMap;

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] - b[k])
}
fn cross([x, y, z]: Vec3, [i, j, k]: Vec3) -> Vec3 {
    [y * k - z * j, z * i - x * k, x * j - y * i]
}
pub(crate) fn axes(o: &Object) -> [Vec3; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| o.rotation[i * 3 + j] * o.scale[i]))
}
pub(crate) fn point(origin: Vec3, axes: [Vec3; 3], p: Vec3) -> Vec3 {
    std::array::from_fn(|k| origin[k] + axes[0][k] * p[0] + axes[1][k] * p[1] + axes[2][k] * p[2])
}
fn normals(edges: [Vec3; 3]) -> [Vec3; 3] {
    std::array::from_fn(|i| cross(edges[(i + 1) % 3], edges[(i + 2) % 3]))
}
const UP: Vec3 = [0., 0., 1.];
pub(crate) fn slope([a, b, c]: [Vec3; 3]) -> f32 {
    let [x, y, z] = cross(sub(b, a), sub(c, a));
    x.hypot(y).atan2(z.abs()).to_degrees()
}
#[derive(Clone, Copy)]
pub(crate) struct Shape {
    center: Vec3,
    half: [Vec3; 3],
}
impl Shape {
    pub fn box_of(points: &[Vec3], pad: f32) -> Self {
        let lo: Vec3 = std::array::from_fn(|i| {
            points.iter().map(|v| v[i]).fold(f32::INFINITY, f32::min) - pad
        });
        let hi: Vec3 = std::array::from_fn(|i| {
            points
                .iter()
                .map(|v| v[i])
                .fold(f32::NEG_INFINITY, f32::max)
                + pad
        });
        let center = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
        let half = std::array::from_fn(|i| {
            let mut v = [0.; 3];
            v[i] = (hi[i] - lo[i]).max(0.02) * 0.5;
            v
        });
        Self { center, half }
    }
    pub fn corridor([x, y, z]: Vec3, r: f32, height: f32) -> Self {
        Self {
            center: [x, y, z + height * 0.5],
            half: [[r, 0., 0.], [0., r, 0.], [0., 0., height * 0.5]],
        }
    }
    pub fn of(world: &World, o: &Object) -> Option<Self> {
        if matches!(o.kind, "entry" | "passage") {
            let [x, y, z] = o.position;
            return Some(Self {
                center: [x, y, z + 1.],
                half: [[0.45, 0., 0.], [0., 0.45, 0.], [0., 0., 1.]],
            });
        }
        let cat = world.catalog.as_ref()?;
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &id in world.parts(o) {
            let Some(bounds) = &cat.meshes[id].record.bounds else {
                continue;
            };
            for k in 0..3 {
                min[k] = min[k].min(bounds.min[k]);
                max[k] = max[k].max(bounds.max[k]);
            }
        }
        if !min[0].is_finite() {
            return None;
        }
        let basis = axes(o);
        let center = point(
            o.position,
            basis,
            std::array::from_fn(|k| (min[k] + max[k]) * 0.5),
        );
        let half =
            std::array::from_fn(|k| basis[k].map(|v| v * ((max[k] - min[k]) * 0.5).max(0.01)));
        Some(Self { center, half })
    }
    fn radius(&self, axis: Vec3) -> f32 {
        self.half.iter().map(|&v| dot(v, axis).abs()).sum()
    }
    // ---- 与指定支撑物接触不算穿插。直立底座留出至多 5 cm 的贴面容差 ----
    pub fn above_base(mut self) -> Self {
        let z = self.half[2];
        if z[2] > 0. && z[0].hypot(z[1]) < 0.001 {
            let rise = (z[2] * 0.2).min(0.025);
            self.center[2] += rise;
            self.half[2][2] -= rise;
        }
        self
    }
    pub fn low(&self) -> f32 {
        self.center[2] - self.radius(UP)
    }
    pub fn high(&self) -> f32 {
        self.center[2] + self.radius(UP)
    }
    pub fn footprint(&self) -> [Vec3; 4] {
        [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .map(|v| point(self.center, self.half, v))
    }
    pub fn intersects(&self, other: &Self) -> bool {
        let center = sub(self.center, other.center);
        let separated = |axis: Vec3| {
            let len = dot(axis, axis);
            len > 1e-14
                && dot(center, axis).abs() + 0.005 * len.sqrt()
                    >= self.radius(axis) + other.radius(axis)
        };
        if (0..3).any(|i| separated(std::array::from_fn(|j| u8::from(i == j) as f32))) {
            return false;
        }
        if normals(self.half)
            .into_iter()
            .chain(normals(other.half))
            .any(separated)
        {
            return false;
        }
        !self
            .half
            .iter()
            .any(|&u| other.half.iter().any(|&v| separated(cross(u, v))))
    }
    pub(crate) fn triangle(&self, tri: [Vec3; 3]) -> bool {
        let [a, b, c] = tri.map(|p| sub(p, self.center));
        let edges = [sub(b, a), sub(c, b), sub(a, c)];
        let apart = |axis: Vec3| {
            let r = self.radius(axis);
            let x = [a, b, c].map(|p| dot(p, axis));
            x.iter().all(|v| *v > r) || x.iter().all(|v| *v < -r)
        };
        if normals(self.half).into_iter().any(apart) || apart(cross(edges[0], edges[1])) {
            return false;
        }
        !edges
            .iter()
            .any(|&u| self.half.iter().any(|&v| apart(cross(u, v))))
    }
}

// ---- 先用方向包围盒排除，再逐面检查，避免将空门洞误报成实墙 ----
#[derive(Default)]
pub(crate) struct Faces {
    cache: BTreeMap<usize, Option<Geometry>>,
    vertices: usize,
    remaining: Option<usize>,
}
impl Faces {
    pub fn touches(&mut self, world: &World, o: &Object, shape: &Shape) -> Option<bool> {
        let catalog = world.catalog.as_ref()?;
        let basis = axes(o);
        let mut tested = false;
        for &id in world.parts(o) {
            let mesh = self
                .cache
                .entry(id)
                .or_insert_with(|| {
                    let n = catalog.meshes[id].record.vertices as usize;
                    if n + self.vertices > 2_000_000 {
                        return None;
                    }
                    self.vertices += n;
                    catalog.geometry(id).ok()
                })
                .as_ref()?;
            let remaining = self.remaining.get_or_insert(6_000_000);
            let count = mesh.indices.len() / 3;
            *remaining = remaining.checked_sub(count)?;
            tested |= count != 0;
            let vertex = |i: u32| {
                let offset = i as usize * 3;
                point(
                    o.position,
                    basis,
                    std::array::from_fn(|k| mesh.positions[offset + k]),
                )
            };
            if mesh
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .any(|v| shape.triangle([vertex(v[0]), vertex(v[1]), vertex(v[2])]))
            {
                return Some(true);
            }
        }
        tested.then_some(false)
    }
}
