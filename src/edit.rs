/*
 * [INPUT]: SCO 快照、定义表和指定版本的 JSON 操作
 * [OUTPUT]: 精确变更清单、候选字节及复读校验结果
 * [POS]: 无副作用批量编辑层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{
    project::{Project, Snapshot},
    sco::{Object, Scene, Vec3},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    revision: String,
    ops: Vec<Op>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    Place {
        kind: String,
        name: String,
        at: Vec3,
        #[serde(default)]
        yaw: f32,
        scale: Option<Vec3>,
        #[serde(default)]
        variant: u32,
    },
    Entry {
        number: u32,
        at: Vec3,
        #[serde(default)]
        yaw: f32,
    },
    Move {
        id: usize,
        at: Option<Vec3>,
        by: Option<Vec3>,
        yaw: Option<f32>,
        scale: Option<Vec3>,
    },
    Duplicate {
        id: usize,
        at: Vec3,
        yaw: Option<f32>,
        scale: Option<Vec3>,
    },
    Remove {
        id: usize,
    },
}
pub struct Plan {
    pub bytes: Vec<u8>,
    pub changes: Vec<Value>,
    pub warnings: Vec<String>,
    pub added: Vec<usize>,
    pub removed: Vec<usize>,
}
fn put(out: &mut [u8], values: &[f32]) {
    for (bytes, v) in out.chunks_exact_mut(4).zip(values) {
        bytes.copy_from_slice(&v.to_le_bytes());
    }
}
fn transform(
    raw: &mut [u8],
    at: Option<Vec3>,
    yaw: Option<f32>,
    scale: Option<Vec3>,
) -> Result<()> {
    if let Some(pos) = at {
        ensure!(
            pos.iter().all(|f| f.is_finite() && f.abs() <= 100_000.),
            "场景坐标越界"
        );
        put(&mut raw[48..60], &pos);
    }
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
    Ok(())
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
    edits: BTreeMap<usize, Option<Vec<u8>>>,
    inserts: Vec<Vec<u8>>,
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
impl Batch {
    fn replace(&mut self, id: usize, data: Option<Vec<u8>>) -> Result<()> {
        ensure!(
            self.edits.insert(id, data).is_none(),
            "同一原记录只能修改一次"
        );
        Ok(())
    }
    fn stage(&mut self, p: &Project, s: &Scene, op: Op) -> Result<()> {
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
                let mut raw = new_record(
                    if kind == "prop" { 0 } else { 4 },
                    def.index,
                    &def.name,
                    variant,
                )?;
                transform(
                    &mut raw,
                    Some(at),
                    Some(yaw),
                    Some(scale.unwrap_or([1.; 3])),
                )?;
                self.inserts.push(raw);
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
                let mut raw = new_record(1, 0, "", number)?;
                transform(&mut raw, Some(at), Some(yaw), Some([1.; 3]))?;
                self.inserts.push(raw);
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
                let dest = at.or_else(|| by.map(|d| std::array::from_fn(|j| o.position[j] + d[j])));
                let mut raw = o.raw.clone();
                transform(&mut raw, dest, yaw, scale)?;
                ensure!(raw != o.raw, "记录 {id} 没有变化");
                self.replace(id, Some(raw))?;
            }
            Op::Duplicate { id, at, yaw, scale } => {
                let o = get(s, id)?;
                ensure!(o.kind != "entry", "请用 entry 指定新入口编号");
                ensure!(!p.conflict(o), "原编号与现表冲突，请用 place 按名称创建");
                let mut raw = o.raw.clone();
                transform(&mut raw, Some(at), yaw, scale)?;
                self.inserts.push(raw);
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
    fn finish(mut self, src: &Snapshot, p: &Project) -> Result<Plan> {
        let mut bytes = src.data[..12].to_vec();
        let mut changed = vec![];
        let mut removed = vec![];
        let mut count = 0;
        for (id, o) in src.scene.objects.iter().enumerate() {
            let Some(change) = self.edits.get(&id) else {
                bytes.extend(&o.raw);
                count += 1;
                continue;
            };
            if p.conflict(o) {
                self.warnings
                    .push(format!("记录 {id} 名称和编号冲突，未自动重映射"));
            }
            if o.kind == "entry" {
                self.warnings
                    .push(format!("入口 {} 可能受任务脚本引用", o.number));
            }
            removed.push(id);
            changed.push((Some(id), change.as_ref().map(|_| count)));
            if let Some(data) = change {
                bytes.extend(data);
                count += 1;
            }
        }
        for record in self.inserts {
            changed.push((None, Some(count)));
            bytes.extend(record);
            count += 1;
        }
        bytes[8..12].copy_from_slice(&(count as u32).to_le_bytes());
        bytes.extend(&src.data[src.scene.tail..]);
        let check = Scene::parse(&bytes)?;
        ensure!(
            bytes[check.tail..] == src.data[src.scene.tail..],
            "非对象区发生变化"
        );
        let added = changed.iter().filter_map(|c| c.1).collect();
        let changes=changed.into_iter().map(|(old,new)|{
            json!({"id":old,"new_id":new,"before":old.map(|i|&src.scene.objects[i]),"after":new.map(|i|&check.objects[i])})
        }).collect();
        self.warnings
            .push("保留原始寻路与地形，不自动消除穿插或更新碰撞。写入后请在游戏内验证。".into());
        Ok(Plan {
            bytes,
            changes,
            warnings: self.warnings,
            added,
            removed,
        })
    }
}
pub fn plan(p: &Project, src: &Snapshot, request: Request) -> Result<Plan> {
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
    for (i, op) in request.ops.into_iter().enumerate() {
        batch
            .stage(p, &src.scene, op)
            .with_context(|| format!("ops[{i}]"))?;
    }
    batch.finish(src, p)
}
