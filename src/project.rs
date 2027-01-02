/*
 * [INPUT]: 用户指定 MOD、本体目录、编译表及 SceneObj
 * [OUTPUT]: 道具、物品与含变体碰撞的植被定义、独立物品表身份、场景地名、地形声明、模型匹配和内容版本
 * [POS]: 受限文件读取及名称解析
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::sco::{Object, Scene};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Clone)]
pub struct Def {
    #[serde(skip)]
    pub flags: u64,
    pub kind: &'static str,
    pub name: String,
    pub index: u32,
    pub meshes: Vec<String>,
    collision: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    variant_collisions: Vec<Option<String>>,
    pub hidden: bool,
}
impl Def {
    pub fn collision(&self, object: &Object) -> Option<&str> {
        if self.kind == "flora" {
            self.variant_collisions
                .get(object.number as usize)?
                .as_deref()
        } else {
            Some(&self.collision)
        }
    }
}
#[derive(Serialize, Default, Clone)]
pub struct Site {
    pub declared: bool,
    pub interior: String,
    pub flags: u32,
    pub water_level: Option<f32>,
    pub terrain_code: Option<String>,
    #[serde(skip)]
    pub path: Option<PathBuf>,
}
#[derive(Clone, Default)]
pub struct Project {
    pub root: PathBuf,
    pub sites: BTreeMap<String, Site>,
    pub defs: Vec<Def>,
    pub digest: String,
    pub item_digest: String,
    pub flora_source: Option<&'static str>,
    pub flora_issue: Option<String>,
    game: Option<PathBuf>,
    labels: BTreeMap<String, String>,
}
pub struct Snapshot {
    pub name: String,
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub revision: String,
    pub scene: Scene,
}
pub fn hash(fields: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    for field in fields {
        h.update((field.len() as u64).to_le_bytes());
        h.update(field);
    }
    h.finalize().iter().map(|x| format!("{x:02x}")).collect()
}
pub fn regular(path: &Path) -> Result<()> {
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_file() && m.len() <= 64 * 1024 * 1024,
        "文件越界、过大或为链接 {}",
        path.display()
    );
    Ok(())
}
fn table(root: &Path, name: &str) -> Result<String> {
    let path = root.join(name);
    if !path.try_exists()? {
        return Ok(String::new());
    }
    regular(&path)?;
    Ok(String::from_utf8_lossy(&fs::read(path)?)
        .trim_start_matches('\u{feff}')
        .to_owned())
}
fn prop_definitions(props: &str) -> Result<Vec<Def>> {
    let mut defs = vec![];
    for line in props.lines().filter(|s| s.trim_start().starts_with("spr_")) {
        let f: Vec<_> = line.split_whitespace().collect();
        ensure!(f.len() >= 5, "道具表截断");
        defs.push(Def {
            kind: "prop",
            flags: 0,
            name: f[0].into(),
            index: defs.len() as u32,
            meshes: vec![f[3].into()],
            collision: f[4].into(),
            variant_collisions: vec![],
            hidden: f[1].parse::<u64>()? & 0x4000 != 0,
        })
    }
    if !props.is_empty() {
        ensure!(
            props
                .lines()
                .nth(1)
                .context("无道具数量")?
                .trim()
                .parse::<usize>()?
                == defs.len(),
            "场景道具数量不符"
        );
    }
    Ok(defs)
}
fn flora_definitions(flora: &str) -> Result<Vec<Def>> {
    let mut defs = vec![];
    if flora.trim().is_empty() {
        return Ok(defs);
    }
    let lines: Vec<Vec<_>> = flora
        .lines()
        .map(|l| l.split_whitespace().collect())
        .filter(|l: &Vec<_>| !l.is_empty())
        .collect();
    let heads: Vec<_> = lines
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.len() == 3 && f[1].parse::<u64>().is_ok() && f[2].parse::<usize>().is_ok()
        })
        .collect();
    ensure!(
        lines[0][0].parse::<usize>()? == heads.len(),
        "植被表数量不符"
    );
    for (i, &(start, f)) in heads.iter().enumerate() {
        let end = heads.get(i + 1).map_or(lines.len(), |next| next.0);
        let rows = &lines[start + 1..end];
        let count = f[2].parse::<usize>()?;
        ensure!(
            count > 0 && (rows.len() == count || rows.len() == count.saturating_mul(2)),
            "植被变体数量不符 {}",
            f[0]
        );
        let meshes = rows
            .iter()
            .step_by(rows.len() / count)
            .map(|m| m[0].to_owned())
            .collect();
        let variant_collisions = rows
            .iter()
            .step_by(rows.len() / count)
            .map(|row| row.get(1).map(|name| (*name).to_owned()))
            .collect();
        defs.push(Def {
            kind: "flora",
            flags: f[1].parse()?,
            name: f[0].into(),
            index: i as u32,
            meshes,
            collision: String::new(),
            variant_collisions,
            hidden: false,
        })
    }
    Ok(defs)
}
fn sites(root: &Path, txt: &str) -> Result<BTreeMap<String, Site>> {
    let dir = root.join("SceneObj");
    ensure!(dir.symlink_metadata()?.is_dir(), "SceneObj 必须为真实目录");
    let mut sites = BTreeMap::new();
    for s in txt.lines().map(str::trim).filter(|l| l.starts_with("scn_")) {
        let f: Vec<_> = s.split_whitespace().collect();
        ensure!(f.len() >= 4, "场景表截断");
        let site = Site {
            declared: true,
            flags: f[2].parse()?,
            interior: f[3].into(),
            water_level: f
                .get(9)
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|z| z.is_finite()),
            terrain_code: f.get(10).filter(|s| **s != "0").map(|s| s.to_string()),
            path: None,
        };
        ensure!(
            sites.insert(f[0].to_ascii_lowercase(), site).is_none(),
            "场景重名"
        );
    }
    for item in fs::read_dir(dir)? {
        let entry = item?;
        let path = entry.path();
        if !entry.file_type()?.is_file()
            || !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("sco"))
        {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .context("文件名编码")?
            .to_ascii_lowercase();
        ensure!(
            sites.entry(name).or_default().path.replace(path).is_none(),
            "场景文件重名"
        );
    }
    Ok(sites)
}
// ---- 只读显示名不参与场景版本，改翻译不使放置计划失效 ----
fn labels(root: &Path) -> BTreeMap<String, String> {
    let lang = root.join("languages");
    let dir = lang.join("cns");
    if ![&lang, &dir]
        .iter()
        .all(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
    {
        return BTreeMap::new();
    }
    table(&dir, "parties.csv")
        .unwrap_or_default()
        .lines()
        .filter_map(|row| {
            let (id, label) = row.split_once('|')?;
            let label = label.trim();
            let label = if label.contains(|c: char| ('\u{3400}'..='\u{9fff}').contains(&c)) {
                label.replace(' ', "")
            } else {
                label.to_owned()
            };
            Some((id.strip_prefix("p_")?.to_ascii_lowercase(), label))
        })
        .collect()
}
impl Project {
    pub fn title(&self, name: &str) -> String {
        let id = name.strip_prefix("scn_").unwrap_or(name);
        if let Some(title) = self.labels.get(id) {
            return title.clone();
        }
        for (suffix, desc) in [
            ("_center", "街道"),
            ("_walls", "城墙"),
            ("_castle", "领主大厅"),
            ("_tavern", "酒馆"),
            ("_prison", "监狱"),
            ("_arena", "竞技场"),
            ("_exterior", "城外"),
            ("_interior", "大厅"),
        ] {
            if let Some(place) = id.strip_suffix(suffix).and_then(|key| self.labels.get(key)) {
                return format!("{place} · {desc}");
            }
        }
        id.replace('_', " ")
    }
    // ---- 手工摆放和自然层共用同一张表，不能跨表拼接种类编号 ----
    fn flora_table(&self) -> Result<(String, Option<&'static str>)> {
        let root = (!self.root.as_os_str().is_empty()).then_some(&self.root);
        for (dir, label) in [
            (root.map(|p| p.join("Data")), "mod/Data"),
            (root.cloned(), "mod"),
            (self.game.as_ref().map(|g| g.join("Data")), "game/Data"),
        ] {
            let Some(dir) = dir else { continue };
            if !dir.try_exists()? {
                continue;
            }
            ensure!(dir.symlink_metadata()?.is_dir(), "Data 目录无效");
            let text = table(&dir, "flora_kinds.txt")?;
            if !text.trim().is_empty() {
                return Ok((text, Some(label)));
            }
        }
        Ok((String::new(), None))
    }
    fn load_flora(&mut self) -> Result<String> {
        let (text, source) = self.flora_table()?;
        self.flora_source = source;
        match flora_definitions(&text) {
            Ok(defs) => self.defs.extend(defs),
            Err(e) => self.flora_issue = Some(format!("flora_kinds.txt 解析失败 · {e}")),
        }
        Ok(text)
    }
    pub fn standalone(game: Option<&Path>) -> Result<Self> {
        let mut p = Self {
            game: game.map(Path::to_owned),
            ..Self::default()
        };
        p.load_flora()?;
        Ok(p)
    }
    pub fn open(root: &Path, game: Option<&Path>) -> Result<Self> {
        let root = root.canonicalize()?;
        regular(&root.join("module.ini")).context("请指定含 module.ini 的 MOD 根目录")?;
        let txt = table(&root, "scenes.txt")?;
        let props = table(&root, "scene_props.txt")?;
        let mut p = Self {
            labels: labels(&root),
            sites: sites(&root, &txt)?,
            defs: prop_definitions(&props)?,
            game: game
                .map(Path::to_owned)
                .or_else(|| crate::assets::find_game(&root)),
            root,
            ..Self::default()
        };
        let item_table = p.root.join("item_kinds1.txt");
        if item_table.try_exists()? {
            regular(&item_table)?;
        }
        p.defs.extend(
            crate::assets::item_definitions(&p.root)
                .into_iter()
                .map(|item| Def {
                    kind: "item",
                    flags: 0,
                    name: item.name,
                    index: item.index,
                    meshes: vec![item.mesh],
                    collision: "0".into(),
                    variant_collisions: vec![],
                    hidden: false,
                }),
        );
        p.item_digest = hash(&[&serde_json::to_vec(
            &p.defs
                .iter()
                .filter(|d| d.kind == "item")
                .collect::<Vec<_>>(),
        )?]);
        let flora = p.load_flora()?;
        p.digest = hash(&[txt.as_bytes(), props.as_bytes(), flora.as_bytes()]);
        Ok(p)
    }
    pub fn reopen(&self) -> Result<Self> {
        Self::open(&self.root, self.game.as_deref())
    }
    pub fn load(&self, name: &str) -> Result<Snapshot> {
        let name = name.to_ascii_lowercase();
        let path = self
            .sites
            .get(&name)
            .context("找不到场景")?
            .path
            .clone()
            .context("场景无本地 SCO，可能由游戏生成")?;
        regular(&path)?;
        let data = fs::read(&path)?;
        let scene = Scene::parse(&data).with_context(|| name.clone())?;
        let revision = hash(&[self.digest.as_bytes(), name.as_bytes(), &data]);
        Ok(Snapshot {
            name,
            path,
            data,
            scene,
            revision,
        })
    }
    pub fn definition(&self, kind: &str, name: &str) -> Option<&Def> {
        let mut hits = self
            .defs
            .iter()
            .filter(|d| d.kind == kind && d.name.eq_ignore_ascii_case(name));
        let row = hits.next()?;
        hits.next().is_none().then_some(row)
    }
    pub fn binding(&self, o: &Object) -> &'static str {
        if !matches!(o.kind, "prop" | "flora") {
            return "other";
        }
        match self.definition(o.kind, &o.name) {
            Some(def) if def.index == o.index => "exact",
            Some(_) => "by_name",
            None if self
                .defs
                .iter()
                .any(|d| d.kind == o.kind && d.name.eq_ignore_ascii_case(&o.name)) =>
            {
                "ambiguous"
            }
            None => "missing",
        }
    }
    pub fn conflict(&self, o: &Object) -> bool {
        !matches!(self.binding(o), "exact" | "other")
    }
}
