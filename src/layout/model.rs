/*
 * [INPUT]: assets 只读资源索引、命令内只读 BRF 索引、SCO 对象世界变换和 XY 探针
 * [OUTPUT]: Model、固定三元顶点与索引的垂直命中高度和坡度、按参考 Z 选面
 * [POS]: 支撑物查询，服务于室内地板、桌面和桥面布景
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{
    World,
    bounds::{axes, point},
};
use crate::sco::{Vec3, height};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, str::FromStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Model {
    Object(usize),
    Room(Room),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    Interior,
}
impl FromStr for Model {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        if s == "interior" {
            return Ok(Self::Room(Room::Interior));
        }
        Ok(Self::Object(
            s.parse().context("model 请输入场景记录号或 interior")?,
        ))
    }
}
#[derive(Serialize, Clone, Copy, Debug)]
pub struct Hit {
    pub z: f32,
    pub slope_deg: f32,
}
type Triangle = [Vec3; 3];

#[derive(Default)]
pub(super) struct Surfaces {
    meshes: BTreeMap<Model, Vec<Triangle>>,
    faces: usize,
    probes: usize,
}
impl Surfaces {
    fn load(&mut self, world: &World, model: Model) -> Result<()> {
        let cat = world
            .catalog
            .as_ref()
            .context("模型取点需要有效 BRF 资源，请检查 --game")?;
        let (name, origin, basis) = match model {
            Model::Object(id) => {
                let o = world
                    .src
                    .scene
                    .objects
                    .get(id)
                    .context("不存在指定的支撑对象")?;
                let (name, _) = world.model(o).context("支撑对象没有可用模型")?;
                (name, o.position, axes(o))
            }
            Model::Room(_) => {
                let room = &world.project.sites[&world.src.name].interior;
                ensure!(
                    !room.eq_ignore_ascii_case("none") && !room.is_empty(),
                    "场景没有室内模型"
                );
                (
                    room.as_str(),
                    [0.; 3],
                    [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                )
            }
        };
        let mut tris = vec![];
        for &part in cat.mesh_parts(name) {
            let mesh = cat.geometry(part)?;
            self.faces += mesh.indices.len() / 3;
            ensure!(
                self.faces <= 1_000_000,
                "模型取点超出几何预算，请减少支撑模型数量"
            );
            let verts: Vec<Vec3> = mesh
                .positions
                .as_chunks::<3>()
                .0
                .iter()
                .map(|v| point(origin, basis, [v[0], v[1], v[2]]))
                .collect();
            for indices in mesh.indices.as_chunks::<3>().0 {
                let at = |k: usize| {
                    verts
                        .get(indices[k] as usize)
                        .copied()
                        .context("模型索引越界")
                };
                tris.push([at(0)?, at(1)?, at(2)?]);
            }
        }
        ensure!(!tris.is_empty(), "找不到支撑模型 {name} 的可用三角面");
        self.meshes.insert(model, tris);
        Ok(())
    }
}
impl World<'_> {
    pub fn model_hits(&self, model: Model, [x, y]: [f32; 2]) -> Result<Vec<Hit>> {
        let mut cache = self.surfaces.borrow_mut();
        if !cache.meshes.contains_key(&model) {
            cache.load(self, model)?;
        }
        cache.probes += cache.meshes[&model].len();
        ensure!(
            cache.probes <= 120_000_000,
            "模型取点计算量过大，请拆分请求"
        );
        let mut hits: Vec<_> = cache.meshes[&model]
            .iter()
            .filter_map(|&[a, b, c]| {
                let z = height(x, y, a, b, c)?;
                Some(Hit {
                    z,
                    slope_deg: super::bounds::slope([a, b, c]),
                })
            })
            .collect();
        hits.sort_by(|a, b| {
            a.z.total_cmp(&b.z)
                .then(a.slope_deg.total_cmp(&b.slope_deg))
        });
        hits.dedup_by(|a, b| (a.z - b.z).abs() < 0.001);
        ensure!(hits.len() <= 1024, "命中模型层数过多");
        Ok(hits)
    }
}
pub(super) fn choose(hits: &[Hit], near_z: Option<f32>) -> Result<Hit> {
    ensure!(!hits.is_empty(), "此 XY 未命中指定模型");
    ensure!(
        hits.len() == 1 || near_z.is_some(),
        "命中多层模型，请先 probe --model，指定 near_z"
    );
    let z = near_z.unwrap_or(hits[0].z);
    ensure!(z.is_finite(), "near_z 无效");
    let mut sorted = hits.to_vec();
    sorted.sort_by(|a, b| (a.z - z).abs().total_cmp(&(b.z - z).abs()));
    let first = sorted[0];
    if let Some(other) = sorted.get(1) {
        ensure!(
            ((other.z - z).abs() - (first.z - z).abs()).abs() > 0.0001,
            "两个模型面与 near_z 等距，请指定更准确的高度"
        );
    }
    Ok(first)
}
