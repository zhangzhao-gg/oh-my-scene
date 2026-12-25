/*
 * [INPUT]: 用户指定 MOD、编译表及 SceneObj
 * [OUTPUT]: 自然植被表与标记、场景地名、地形码与声明水位、模型匹配状态和内容版本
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
    pub collision: String,
    pub hidden: bool,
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
fn definitions(props: &str, flora: &str) -> Result<Vec<Def>> {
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
        defs.push(Def {
            kind: "flora",
            flags: f[1].parse()?,
            name: f[0].into(),
            index: i as u32,
            meshes,
            collision: String::new(),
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
    pub fn natural_defs(&self, game: Option<&Path>) -> Result<(Vec<Def>, &'static str)> {
        for (dir, label) in [
            (
                (!self.root.as_os_str().is_empty()).then(|| self.root.join("Data")),
                "mod/Data",
            ),
            (Some(self.root.clone()), "mod"),
            (game.map(|g| g.join("Data")), "game/Data"),
        ] {
            let Some(dir) = dir else { continue };
            if dir.as_os_str().is_empty() || !dir.try_exists()? {
                continue;
            }
            ensure!(dir.symlink_metadata()?.is_dir(), "Data 目录无效");
            let text = table(&dir, "flora_kinds.txt")?;
            if !text.trim().is_empty() {
                return Ok((definitions("", &text)?, label));
            }
        }
        anyhow::bail!("未找到 flora_kinds.txt")
    }
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        regular(&root.join("module.ini")).context("请指定含 module.ini 的 MOD 根目录")?;
        let txt = table(&root, "scenes.txt")?;
        let props = table(&root, "scene_props.txt")?;
        let flora = table(&root, "flora_kinds.txt")?;
        let digest = hash(&[txt.as_bytes(), props.as_bytes(), flora.as_bytes()]);
        Ok(Self {
            labels: labels(&root),
            sites: sites(&root, &txt)?,
            defs: definitions(&props, &flora)?,
            root,
            digest,
        })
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
