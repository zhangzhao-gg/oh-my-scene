/*
 * [INPUT]: BRF 网格顺序、物品表与原始名称
 * [OUTPUT]: 分件索引、物品表编号与默认模型名
 * [POS]: 仅供场景对象与支撑面查找，不加载兵种装备与动画
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{Entry, brf::Mesh};
use std::{collections::HashMap, path::Path};

fn group_key(name: &str) -> &str {
    name.rsplit_once('.')
        .filter(|(base, suffix)| {
            !base.is_empty()
                && suffix.bytes().all(|n| n.is_ascii_digit())
                && suffix.parse::<u32>().is_ok()
        })
        .map_or(name, |(base, _)| base)
}

// ---- 数字分件只与同一个包内的主体合看，保留按全名直接取分件的入口 ----
pub(super) fn group(meshes: &[Entry<Mesh>]) -> HashMap<String, Vec<usize>> {
    let mut groups = HashMap::<String, Vec<usize>>::new();
    for (id, m) in meshes.iter().enumerate() {
        let lower = m.record.name.to_ascii_lowercase();
        let name = group_key(&lower);
        if name != lower {
            groups.entry(lower.clone()).or_insert_with(|| vec![id]);
        }
        let group = groups.entry(name.to_owned()).or_default();
        if group.first().is_some_and(|&i| meshes[i].source != m.source) {
            continue;
        }
        if !group
            .iter()
            .any(|&i| meshes[i].record.name.eq_ignore_ascii_case(&lower))
        {
            group.push(id);
        }
    }
    groups
}

pub(crate) struct ItemDefinition {
    pub name: String,
    pub index: u32,
    pub mesh: String,
}

pub(crate) fn item_definitions(root: &Path) -> Vec<ItemDefinition> {
    let mut definitions = vec![];
    let Ok(bytes) = std::fs::read(root.join("item_kinds1.txt")) else {
        return definitions;
    };
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => std::borrow::Cow::Borrowed(text),
        Err(_) => encoding_rs::WINDOWS_1252.decode(&bytes).0,
    };
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim) != Some("itemsfile version 3") {
        return definitions;
    }
    for (index, row) in lines
        .skip(1)
        .map(str::trim_start)
        .filter(|r| r.starts_with("itm_"))
        .enumerate()
    {
        let mut words = row.split_whitespace();
        let Some(id) = words.next() else { continue };
        let Some(count) = words.nth(2).and_then(|v| v.parse::<usize>().ok()) else {
            continue;
        };
        if count > 0
            && let Some(name) = words.next()
        {
            definitions.push(ItemDefinition {
                name: id.to_owned(),
                index: index as u32,
                mesh: name.to_owned(),
            });
        }
    }
    definitions
}

pub(super) fn items(root: &Path) -> HashMap<String, String> {
    let mut models = HashMap::new();
    for item in item_definitions(root) {
        models
            .entry(item.name.to_ascii_lowercase())
            .or_insert(item.mesh);
    }
    models
}

#[test]
fn preserves_lod_and_names() {
    assert_eq!(group_key("gate.2"), "gate");
    assert_eq!(group_key("gate.lod1.3"), "gate.lod1");
    assert_eq!(group_key("gate.lod1"), "gate.lod1");
    assert_eq!(group_key("gate.-2"), "gate.-2");
    assert_eq!(group_key(".2"), ".2");
}
