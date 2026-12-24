/*
 * [INPUT]: 场景快照、地形与模型支撑面、带版本号的批量请求
 * [OUTPUT]: 布置请求与来源、变更清单、原始编号映射、模型支撑关系和复读校验
 * [POS]: 无副作用批量编辑层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{
    layout::{self, Model, Position, World},
    project::Project,
    sco::{Object, Scene, Vec3},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    revision: String,
    ops: Vec<Op>,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    Place {
        #[serde(default = "prop")]
        kind: String,
        name: String,
        at: Position,
        #[serde(default)]
        yaw: f32,
        scale: Option<Vec3>,
        #[serde(default)]
        variant: u32,
    },
    Line {
        #[serde(default = "prop")]
        kind: String,
        name: String,
        from: [f32; 2],
        to: [f32; 2],
        count: usize,
        #[serde(default)]
        yaw: f32,
        scale: Option<Vec3>,
        #[serde(default)]
        variant: u32,
    },
    Reindex {
        id: usize,
    },
    Entry {
        number: u32,
        at: Position,
        #[serde(default)]
        yaw: f32,
    },
    Move {
        id: usize,
        at: Option<Position>,
        by: Option<Vec3>,
        yaw: Option<f32>,
        scale: Option<Vec3>,
    },
    Duplicate {
        id: usize,
        at: Position,
        yaw: Option<f32>,
        scale: Option<Vec3>,
    },
    Remove {
        id: usize,
    },
}
fn prop() -> String {
    "prop".into()
}

pub struct Plan {
    pub request: Request,
    pub inserted_by: Vec<(usize, usize)>,
    pub review: layout::Review,
    pub bytes: Vec<u8>,
    pub changes: Vec<Value>,
    pub warnings: Vec<String>,
    pub original_ids: Vec<Option<usize>>,
    pub added: Vec<usize>,
    pub removed: Vec<usize>,
}
fn put(out: &mut [u8], values: &[f32]) {
    for (bytes, v) in out.chunks_exact_mut(4).zip(values) {
        bytes.copy_from_slice(&v.to_le_bytes());
    }
}
struct Record {
    bytes: Vec<u8>,
    support: Option<Model>,
}
fn transform(
    world: &World,
    mut bytes: Vec<u8>,
    at: Option<Position>,
    yaw: Option<f32>,
    scale: Option<Vec3>,
) -> Result<Record> {
    let raw = &mut bytes[..];
    if let Some(deg) = yaw {
        ensure!(deg.is_finite(), "无效角度");
        let (s, c) = deg.to_radians().sin_cos();
        put(&mut raw[12..48], &[c, s, 0., -s, c, 0., 0., 0., 1.]);
    }
    if let Some(v) = scale {
        ensure!(v.iter().all(|f| (0.001..=1000.).contains(f)), "缩放越界");
        let i = raw.len() - 12;
        put(&mut raw[i..], &v);
    }
    if let Some(dest) = at {
        let pos = dest.resolve(world, raw)?;
        ensure!(
            pos.iter().all(|f| f.is_finite() && f.abs() <= 100_000.),
            "场景坐标越界"
        );
        put(&mut raw[48..60], &pos);
    }
    Ok(Record {
        bytes,
        support: at.and_then(Position::support),
    })
}
fn new_record(kind: u32, index: u32, name: &str, number: u32) -> Result<Vec<u8>> {
    ensure!(name.len() <= 4096 && name.is_ascii(), "无效场景资源名");
    let mut raw = vec![0; 84 + name.len()];
    raw[..4].copy_from_slice(&kind.to_le_bytes());
    raw[4..8].copy_from_slice(&index.to_le_bytes());
    raw[60..64].copy_from_slice(&(name.len() as u32).to_le_bytes());
    raw[64..64 + name.len()].copy_from_slice(name.as_bytes());
    raw[64 + name.len()..68 + name.len()].copy_from_slice(&number.to_le_bytes());
    Ok(raw)
}

#[derive(Default)]
struct Batch {
    edits: BTreeMap<usize, Option<Record>>,
    inserts: Vec<Record>,
    entries: HashSet<u32>,
    warnings: Vec<String>,
}
fn get(scene: &Scene, id: usize) -> Result<&Object> {
    let o = scene.objects.get(id).context("不存在此记录号")?;
    ensure!(
        matches!(o.kind, "entry" | "prop" | "flora"),
        "仅支持编辑入口、道具和植被"
    );
    Ok(o)
}
fn reindex(p: &Project, o: &Object, raw: &mut [u8]) -> Result<()> {
    let def = p
        .definition(o.kind, &o.name)
        .context("名称缺失或不唯一，不能重映射")?;
    ensure!(
        o.kind != "flora" || (o.number as usize) < def.meshes.len(),
        "缺少对应的植被变体"
    );
    raw[4..8].copy_from_slice(&def.index.to_le_bytes());
    Ok(())
}
impl Batch {
    fn replace(&mut self, id: usize, data: Option<Record>) -> Result<()> {
        ensure!(
            self.edits.insert(id, data).is_none(),
            "同一原记录只能修改一次"
        );
        Ok(())
    }
    fn stage(&mut self, world: &World, op: Op) -> Result<()> {
        let p = world.project;
        let s = &world.src.scene;
        match op {
            Op::Place {
                kind,
                name,
                at,
                yaw,
                scale,
                variant,
            } => {
                let def = p
                    .definition(&kind, &name)
                    .context("资源名称缺失或同名，请先查 catalog")?;
                ensure!((variant as usize) < def.meshes.len(), "无此变体");
                let raw = new_record(
                    if kind == "prop" { 0 } else { 4 },
                    def.index,
                    &def.name,
                    variant,
                )?;
                self.inserts.push(transform(
                    world,
                    raw,
                    Some(at),
                    Some(yaw),
                    Some(scale.unwrap_or([1.; 3])),
                )?);
            }
            Op::Line {
                kind,
                name,
                from,
                to,
                count,
                yaw,
                scale,
                variant,
            } => {
                ensure!(
                    (2..=1000).contains(&count) && count + self.inserts.len() <= 1000 && from != to,
                    "line 需要不同端点和 2 至 1000 个落点"
                );
                for i in 0..count {
                    let t = i as f32 / (count - 1) as f32;
                    let xy = std::array::from_fn(|k| from[k] + t * (to[k] - from[k]));
                    let place = Op::Place {
                        kind: kind.clone(),
                        name: name.clone(),
                        at: Position::Ground(xy),
                        yaw,
                        scale,
                        variant,
                    };
                    self.stage(world, place)
                        .with_context(|| format!("line[{i}]"))?;
                }
            }
            Op::Reindex { id } => {
                let o = get(s, id)?;
                ensure!(
                    p.binding(o) == "by_name",
                    "仅支持按唯一同名定义更新过期编号"
                );
                let mut raw = o.raw.clone();
                reindex(p, o, &mut raw)?;
                self.replace(
                    id,
                    Some(Record {
                        bytes: raw,
                        support: None,
                    }),
                )?;
            }
            Op::Entry { number, at, yaw } => {
                ensure!(
                    number <= 255
                        && self.entries.insert(number)
                        && !s
                            .objects
                            .iter()
                            .any(|o| o.kind == "entry" && o.number == number as i32),
                    "入口编号越界或重复"
                );
                let raw = new_record(1, 0, "", number)?;
                self.inserts
                    .push(transform(world, raw, Some(at), Some(yaw), Some([1.; 3]))?);
            }
            Op::Move {
                id,
                at,
                by,
                yaw,
                scale,
            } => {
                let o = get(s, id)?;
                ensure!(at.is_none() || by.is_none(), "at 与 by 互斥");
                ensure!(o.kind != "entry" || scale.is_none(), "入口不支持缩放");
                let dest = at.or_else(|| {
                    by.map(|d| Position::Exact(std::array::from_fn(|j| o.position[j] + d[j])))
                });
                let change = transform(world, o.raw.clone(), dest, yaw, scale)?;
                ensure!(change.bytes != o.raw, "记录 {id} 没有变化");
                self.replace(id, Some(change))?;
            }
            Op::Duplicate { id, at, yaw, scale } => {
                let o = get(s, id)?;
                ensure!(o.kind != "entry", "请用 entry 指定新入口编号");
                let mut raw = o.raw.clone();
                if p.conflict(o) {
                    reindex(p, o, &mut raw)?;
                    self.warnings
                        .push(format!("记录 {id} 的副本使用当前表中的同名编号，原件未变"));
                }
                self.inserts
                    .push(transform(world, raw, Some(at), yaw, scale)?);
            }
            Op::Remove { id } => {
                let o = get(s, id)?;
                if o.kind == "entry" {
                    bail!("入口可能被脚本引用，暂不允许删除")
                }
                self.replace(id, None)?;
            }
        }
        Ok(())
    }
    fn finish(
        mut self,
        world: &World,
        request: Request,
        inserted_by: Vec<(usize, usize)>,
    ) -> Result<Plan> {
        let (src, p) = (world.src, world.project);
        let mut bytes = src.data[..12].to_vec();
        let mut supports = BTreeMap::new();
        let mut changed = vec![];
        let mut removed = vec![];
        let mut original_ids = Vec::new();
        for (id, o) in src.scene.objects.iter().enumerate() {
            let Some(change) = self.edits.get(&id) else {
                bytes.extend(&o.raw);
                original_ids.push(Some(id));
                continue;
            };
            if p.conflict(o)
                && change
                    .as_ref()
                    .is_some_and(|r| r.bytes[4..8] == o.raw[4..8])
            {
                self.warnings
                    .push(format!("记录 {id} 名称和编号冲突，未自动重映射"));
            }
            if o.kind == "entry" {
                self.warnings
                    .push(format!("入口 {} 可能受任务脚本引用", o.number));
            }
            removed.push(id);
            changed.push((Some(id), change.as_ref().map(|_| original_ids.len())));
            if let Some(record) = change {
                if let Some(model) = record.support {
                    supports.insert(original_ids.len(), model);
                }
                bytes.extend(&record.bytes);
                original_ids.push(Some(id));
            }
        }
        for record in self.inserts {
            let id = original_ids.len();
            if let Some(model) = record.support {
                supports.insert(id, model);
            }
            changed.push((None, Some(id)));
            bytes.extend(record.bytes);
            original_ids.push(None);
        }
        for model in supports.values() {
            if let Model::Object(id) = model {
                ensure!(
                    !self.edits.contains_key(id),
                    "支撑对象 #{id} 不能在同一批中被修改或删除"
                );
            }
        }
        let count = original_ids.len();
        bytes[8..12].copy_from_slice(&(count as u32).to_le_bytes());
        bytes.extend(&src.data[src.scene.tail..]);
        let check = Scene::parse(&bytes)?;
        ensure!(
            bytes[check.tail..] == src.data[src.scene.tail..],
            "非对象区发生变化"
        );
        let added: Vec<_> = changed.iter().filter_map(|c| c.1).collect();
        let review = layout::review(world, &check, &added, &supports, &original_ids);
        self.warnings.extend(world.issue.iter().cloned());
        let changes=changed.into_iter().map(|(old,new)|{
            json!({"id":old,"new_id":new,"support":new.and_then(|id| supports.get(&id)),
                    "before":old.map(|i|&src.scene.objects[i]),"after":new.map(|i|&check.objects[i])})
        }).collect();
        self.warnings
            .push("保留原始寻路与地形，不自动消除穿插或更新碰撞。写入后请在游戏内验证。".into());
        Ok(Plan {
            request,
            inserted_by,
            bytes,
            review,
            changes,
            warnings: self.warnings,
            original_ids,
            added,
            removed,
        })
    }
}
pub fn plan(world: &World, request: Request) -> Result<Plan> {
    let src = world.src;
    ensure!(
        src.scene.version == 4 && src.scene.tail < src.data.len(),
        "仅支持写入带完整寻路段的 v4 SCO"
    );
    ensure!(
        request.revision == src.revision,
        "场景或定义已更新，重新 inspect"
    );
    ensure!(
        (1..=1000).contains(&request.ops.len()),
        "一次允许 1 至 1000 条操作"
    );
    let mut batch = Batch::default();
    // ---- 记录实际展开结果，查看器无需重复解释 line 或猜测新对象编号 ----
    let mut inserted_by = vec![];
    for (i, op) in request.ops.iter().cloned().enumerate() {
        let start = batch.inserts.len();
        batch
            .stage(world, op)
            .with_context(|| format!("ops[{i}]"))?;
        inserted_by.extend((0..batch.inserts.len() - start).map(|k| (i, k)));
        ensure!(
            batch.inserts.len() + batch.edits.len() <= 1000,
            "展开后超过 1000 条操作"
        );
    }
    batch.finish(world, request, inserted_by)
}
