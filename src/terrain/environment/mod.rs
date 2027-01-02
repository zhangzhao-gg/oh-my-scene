/*
 * [INPUT]: 六字地形码、单句描述与局部参数
 * [OUTPUT]: 无损编解码、只读单句地形快照、固定场景的地形生成计划
 * [POS]: 地形生成器、草稿和预览共享的参数边界
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod flora;
mod prompt;
mod query;
use crate::{layout::World, project::Project};
use anyhow::{Context, Result, ensure};
pub use flora::Nature;
#[cfg(feature = "desktop")]
pub use query::from_prompt;
pub use query::{Query, run};
use serde_json::{Value, json};

const FIELDS: &[(&str, usize, u32, u32)] = &[
    ("terrain_seed", 0, 0, 31),
    ("river_seed", 1, 0, 31),
    ("deep_water", 1, 31, 1),
    ("flora_seed", 2, 0, 31),
    ("size_x", 3, 0, 10),
    ("size_y", 3, 10, 10),
    ("shade_occluded", 3, 30, 1),
    ("place_river", 3, 31, 1),
    ("valley_size", 4, 0, 7),
    ("hill_height", 4, 7, 7),
    ("ruggedness", 4, 14, 7),
    ("vegetation", 4, 21, 7),
    ("region_type", 4, 28, 4),
    ("region_detail", 5, 0, 2),
    ("disable_grass", 5, 2, 1),
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Code(pub(super) [u32; 6]);
impl Code {
    pub fn parse(text: &str) -> Result<Self> {
        let s = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text);
        ensure!(
            (40..=48).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()),
            "地形码无效"
        );
        let mut words = [0; 6];
        for (word, bytes) in words.iter_mut().zip(s.as_bytes().rchunks(8)) {
            *word = u32::from_str_radix(std::str::from_utf8(bytes)?, 16)?;
        }
        Ok(Self(words))
    }
    fn hex(self) -> String {
        let [a, b, c, d, e, f] = self.0;
        format!("0x{f:08x}{e:08x}{d:08x}{c:08x}{b:08x}{a:08x}")
    }
    fn changed(self, change: &Value) -> Result<Self> {
        let base = match change.get("code") {
            Some(v) => Self::parse(v.as_str().context("code 需要地形码字符串")?)?,
            None => self,
        };
        base.patch(change.get("set").unwrap_or(&json!({})))
    }
    fn patch(mut self, set: &Value) -> Result<Self> {
        for (key, val) in set.as_object().context("set 需要 JSON 对象")? {
            let &(_, i, offset, width) = FIELDS
                .iter()
                .find(|f| f.0 == key)
                .with_context(|| format!("未知地形参数 {key}"))?;
            let max = (1u32 << width) - 1;
            let n = if width == 1 {
                val.as_bool().with_context(|| format!("{key} 需要布尔值"))? as u32
            } else {
                val.as_u64()
                    .filter(|&v| v <= max as u64)
                    .with_context(|| format!("{key} 范围 0..{max}"))? as u32
            };
            if key == "region_type" {
                ensure!(matches!(n,2..=5|10..=13), "不支持的地貌 {n}")
            }
            if matches!(key.as_str(), "size_x" | "size_y") {
                ensure!(n > 0, "尺寸必须大于零")
            }
            self.0[i] = self.0[i] & !(max << offset) | n << offset;
        }
        Ok(self)
    }
    pub(super) fn info(self) -> Value {
        let mut settings = json!({});
        for &(name, i, offset, width) in FIELDS {
            let n = (self.0[i] >> offset) & ((1 << width) - 1);
            settings[name] = if width == 1 { json!(n != 0) } else { json!(n) };
        }
        json!({"code":self.hex(),"settings":settings})
    }
}

pub fn prepare(world: &World, ops: &[Value], report: &mut Vec<Value>) -> Result<Option<Project>> {
    let mut changes = ops.iter().filter(|v| v["op"] == "terrain.generate");
    let Some(change) = changes.next() else {
        return Ok(None);
    };
    ensure!(
        changes.next().is_none(),
        "同一方案只能有一条 terrain.generate"
    );
    ensure!(
        change
            .as_object()
            .context("需要操作对象")?
            .keys()
            .all(|k| matches!(k.as_str(), "op" | "set" | "code")),
        "未知 terrain.generate 字段"
    );
    let mut p = world.project.clone();
    let site = p.sites.get_mut(&world.src.name).context("找不到场景")?;
    super::Source::of(site).validate()?;
    let raw = site.terrain_code.as_deref().context("缺少地形码")?;
    let before = Code::parse(raw)?;
    let after = before.changed(change)?;
    ensure!(
        before != after,
        "地形码未改变，请移除重复的 terrain.generate"
    );
    ensure!(matches!(after.0[4]>>28,2..=5|10..=13), "不支持的地貌");
    let grid = super::Key::from_code(after).grid;
    if let Some(layer) = &world.src.scene.terrain {
        let old = super::Key::from_code(before).grid;
        ensure!(
            grid.step == old.step && [grid.w, grid.h] == layer.size,
            "已有 SCO 地表与新网格不兼容，请保留网格尺寸和步长，或用 terrain 单独预览"
        );
    }
    report.push(json!({"op":"terrain.generate","before":before.info(),"after":after.info(),"extent":grid.meters()}));
    site.terrain_code = Some(after.hex());
    Ok(Some(p))
}
