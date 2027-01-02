/*
 * [INPUT]: 场景声明、SCO 编辑层、生成器、涂层和可选的实测水位
 * [OUTPUT]: 可采样地形、局部碰撞三角面、仅供显示的异尺寸地形和独立于寻路的地面采样
 * [POS]: 查看、布置和校验共享的空间参考
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
pub mod environment;
mod generate;
mod noise;
mod paint;
pub(crate) use paint::KINDS;
mod river;
mod tables;

use crate::{
    project::{Site, Snapshot},
    sco::{Scene, Vec3},
};
use anyhow::{Context, Result};
use generate::{Grid, Key};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Default)]
pub struct Landscape {
    pub mesh: Option<Terrain>,
    pub reason: Option<String>,
    declared: Option<f32>,
    // ---- 尺寸不符时只保留生成参数。预览网格不参与贴地、笔刷、寻路和植被 ----
    preview: Option<GroundSpec>,
}
struct GroundSpec {
    code: environment::Code,
    key: Key,
    sco_grid: [usize; 2],
    level: Option<f32>,
    muddy: bool,
}
pub struct Terrain {
    code: environment::Code,
    grid: Grid,
    pub z: Vec<f32>,
    pub diagonal: Vec<u8>,
    layers: Vec<paint::Layer>,
    pub plane: f32,
    pub source: &'static str,
    pub muddy: bool,
}
#[derive(Serialize, Clone, Default)]
pub struct Sample {
    pub xy: [f32; 2],
    pub ground_z: Option<f32>,
    pub slope_deg: Option<f32>,
    pub normal: Option<Vec3>,
    pub material: Option<String>,
    pub water_z: Option<f32>,
    pub water_depth: Option<f32>,
    pub nav_face_z: Vec<(usize, f32)>,
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Undeclared,
    NoTerrain,
    Random,
    Fixed,
}
impl Source {
    pub fn of(site: &Site) -> Self {
        if !site.declared {
            return Self::Undeclared;
        }
        if site.flags & 1 != 0 || site.flags & 256 == 0 {
            return Self::NoTerrain;
        }
        if site.flags & 512 != 0 {
            return Self::Random;
        }
        Self::Fixed
    }
    fn validate(self) -> Result<()> {
        match self {
            Self::Undeclared => anyhow::bail!("场景未在 scenes.txt 中声明"),
            Self::NoTerrain => anyhow::bail!("室内或未生成地形，请检查模型或寻路面"),
            Self::Random => anyhow::bail!("随机地形会随任务变化"),
            Self::Fixed => Ok(()),
        }
    }
}
impl Landscape {
    pub fn read(site: &Site, s: &Snapshot, level: Option<f32>) -> Self {
        Self::for_scene(site, &s.scene, level)
    }
    pub fn for_scene(site: &Site, s: &Scene, level: Option<f32>) -> Self {
        let mut land = Self {
            declared: site.water_level,
            ..Self::default()
        };
        if let Err(e) = land.build(site, s, level) {
            land.reason = Some(e.to_string());
        }
        land
    }
    fn build(&mut self, site: &Site, s: &Scene, level: Option<f32>) -> Result<()> {
        Source::of(site).validate()?;
        let code = environment::Code::parse(site.terrain_code.as_deref().context("缺少地形码")?)?;
        let key = Key::from_code(code);
        let Grid { w, h, .. } = key.grid;
        let size = s.terrain.as_ref().map_or([w, h], |e| e.size);
        let spec = GroundSpec {
            code,
            key,
            sco_grid: size,
            level,
            muddy: site.flags & 4096 != 0,
        };
        if size == [w, h] {
            self.mesh = Some(spec.generate(s));
        } else {
            self.reason = Some(format!("SCO 网格 {size:?} 与地形码 {w} × {h} 不符"));
            self.preview = (size[0] >= 2 && size[1] >= 2).then_some(spec);
        }
        Ok(())
    }
    pub fn preview_only(&self) -> bool {
        self.preview.is_some()
    }
    pub fn preview_mesh(&self, scene: &Scene) -> Option<Terrain> {
        let spec = self.preview.as_ref()?;
        (scene.terrain.as_ref()?.size == spec.sco_grid).then(|| spec.generate(scene))
    }
    pub fn summary(&self) -> Value {
        if let Some(spec) = &self.preview {
            let grid = spec.key.grid;
            return json!({"available":false,"preview_only":true,"reason":self.reason,
                "sco_grid":spec.sco_grid,"grid":[grid.w,grid.h],"step":grid.step,
                "extent":grid.meters(),"declared_water_z":self.declared});
        }
        let Some(t) = &self.mesh else {
            return json!({"available":false,"reason":self.reason,"declared_water_z":self.declared});
        };
        json!({"available":true,"generator":t.code.info(),"grid":[t.grid.w,t.grid.h],"step":t.grid.step,"extent":t.grid.meters(),
            "water_plane_z":t.plane,"water_source":t.source,"declared_water_z":self.declared,
            "wet_vertices":t.z.iter().filter(|&&v|v<t.plane).count(),
            "layers": t.layers.iter().map(|l|l.name.as_str()).collect::<Vec<_>>()})
    }
    pub fn sample(&self, scene: &Scene, [x, y]: [f32; 2]) -> Sample {
        let mut q = self.ground_sample([x, y]);
        q.nav_face_z = scene.heights(x, y);
        q
    }
    pub fn ground_sample(&self, [x, y]: [f32; 2]) -> Sample {
        let mut q = Sample {
            xy: [x, y],
            ..Default::default()
        };
        if let Some(mesh) = &self.mesh {
            if !mesh.sample(&mut q) {
                q.reason = Some("坐标超出地形范围".into());
            }
        } else {
            q.reason = self.reason.clone();
        }
        q
    }
}

// ---- 两张网格共用原点。按行对齐重叠的格点，避免尾列串到下一行 ----
fn overlap<'a, T: 'a>(
    dest: &'a mut [T],
    width: usize,
    src: &'a [T],
    src_width: usize,
) -> impl Iterator<Item = (&'a mut T, &'a T)> {
    dest.chunks_exact_mut(width)
        .zip(src.chunks_exact(src_width))
        .flat_map(|(row, edits)| row.iter_mut().zip(edits))
}

#[test]
fn overlap_preserves_edges_and_never_wraps_rows() {
    let src = [1, 2, 3, 4, 5, 6];
    for (width, expected) in [(2, [1, 2, 4, 5, 0, 0]), (3, [1, 2, 0, 3, 4, 0])] {
        let mut out = [0; 6];
        for (base, edit) in overlap(&mut out, width, &src, 6 / width) {
            *base = *edit;
        }
        assert_eq!(out, expected);
    }
}

impl GroundSpec {
    fn generate(&self, s: &Scene) -> Terrain {
        let grid = self.key.grid;
        let edits = s.terrain.as_ref();
        let mut base = self.key.generate();
        if let Some(e) = edits {
            for (height, delta) in overlap(&mut base.z, grid.w, &e.elevation, e.size[0]) {
                *height += delta;
            }
        }
        let layers = paint::blend(&base, grid, edits);
        let z = base.z;
        let diagonal = paint::split(grid, &z, &layers);
        // ---- 生成地形的河面使用独立网格。场景表的 -100 常与实际河面不符 ----
        let (plane, source) = match self.level {
            Some(value) => (value, "override"),
            None => (-0.3, "macos_river_estimate"),
        };
        Terrain {
            code: self.code,
            grid,
            z,
            diagonal,
            layers,
            plane,
            source,
            muddy: self.muddy,
        }
    }
}
impl Terrain {
    pub fn triangles_in(
        &self,
        min: [f32; 2],
        max: [f32; 2],
    ) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        let Grid { w, h, step } = self.grid;
        let range = move |lo: f32, hi: f32, n: usize| {
            if hi < 0. || lo > (n - 1) as f32 * step {
                return 0..0;
            }
            (lo / step).floor().max(0.) as usize..((hi / step).floor() as usize + 1).min(n - 1)
        };
        range(min[1], max[1], h).flat_map(move |row| {
            range(min[0], max[0], w).flat_map(move |col| {
                let a = row * w + col;
                let (b, c, d) = (a + 1, a + w, a + w + 1);
                let tris = if self.diagonal[a] == 1 {
                    [[a, b, d], [a, d, c]]
                } else {
                    [[a, b, c], [b, d, c]]
                };
                tris.map(|tri| tri.map(|i| self.grid.point(i, self.z[i])))
            })
        })
    }
    pub fn extent(&self) -> (usize, usize, f32) {
        (self.grid.w, self.grid.h, self.grid.step)
    }
    pub fn brushes(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.layers
            .iter()
            .map(|l| (l.name.as_str(), l.weights.as_slice()))
    }
    fn triangle(&self, [x, y]: [f32; 2]) -> Option<([usize; 3], Vec3)> {
        let Grid { w, h, step } = self.grid;
        let [max_x, max_y] = self.grid.meters();
        if !(0.0..=max_x).contains(&x) || !(0.0..=max_y).contains(&y) {
            return None;
        }
        let (x, y) = (x / step, y / step);
        let (col, row) = ((x as usize).min(w - 2), (y as usize).min(h - 2));
        let (u, v) = (x - col as f32, y - row as f32);
        let a = row * w + col;
        let (b, c, d) = (a + 1, a + w, a + w + 1);
        Some(match self.diagonal[a] {
            1 if u >= v => ([a, b, d], [1. - u, u - v, v]),
            1 => ([a, d, c], [1. - v, u, v - u]),
            _ if u + v <= 1. => ([a, b, c], [1. - u - v, u, v]),
            _ => ([b, d, c], [1. - v, u + v - 1., 1. - u]),
        })
    }
    fn normal(&self, tri: [usize; 3]) -> Vec3 {
        let [a, b, c] = tri.map(|i| self.grid.point(i, self.z[i]));
        let sub = |p: Vec3| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let ([u, v, w], [x, y, z]) = (sub(b), sub(c));
        let n = [v * z - w * y, w * x - u * z, u * y - v * x];
        let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        n.map(|v| v / length)
    }
    pub fn height(&self, xy: [f32; 2]) -> Option<f32> {
        let (tri, weights) = self.triangle(xy)?;
        Some((0..3).map(|i| self.z[tri[i]] * weights[i]).sum())
    }
    fn sample(&self, q: &mut Sample) -> bool {
        let Some((tri, weights)) = self.triangle(q.xy) else {
            return false;
        };
        let z = (0..3).map(|i| self.z[tri[i]] * weights[i]).sum::<f32>();
        let normal = self.normal(tri);
        q.ground_z = Some(z);
        q.normal = Some(normal);
        q.slope_deg = Some(normal[2].clamp(0., 1.).acos().to_degrees());
        q.material = self
            .layers
            .iter()
            .max_by_key(|l| {
                (0..3)
                    .map(|i| l.weights[tri[i]] as f32 * weights[i])
                    .sum::<f32>()
                    .to_bits()
            })
            .map(|l| l.name.clone());
        q.water_z = (z < self.plane).then_some(self.plane);
        q.water_depth = Some((self.plane - z).max(0.));
        true
    }
}
