/*
 * [INPUT]: 包顺序、BRF 贴图标志、DDS 文件索引
 * [OUTPUT]: 模型默认贴图、地表材质帧索引和显式验收的缺帧引用
 * [POS]: 保留同名文件、缺帧与来源匹配规则
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{Entry, brf::Material, project::Textures};
use anyhow::{Context, Result};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

fn key(name: &str) -> String {
    name.to_ascii_lowercase()
        .trim_end_matches(".dds")
        .to_owned()
}

struct Image {
    name: String,
    source: Option<usize>,
    path: Option<PathBuf>,
    frames: Vec<Option<usize>>,
}
#[derive(Default)]
pub(super) struct Images {
    rows: Vec<Image>,
    sequences: HashMap<String, usize>,
}
impl Images {
    pub fn add(&mut self, files: &Textures, source: usize, dir: &Path, name: String, flags: u32) {
        let n = (((flags >> 24) & 15) * 4) as usize;
        let name = name.to_ascii_lowercase();
        let path = if n == 0 {
            files.resolve(dir, name.trim_end_matches(".dds")).cloned()
        } else {
            None
        };
        self.rows.push(Image {
            name,
            source: Some(source),
            path,
            frames: vec![None; n],
        });
    }
    pub fn link(&mut self, files: &Textures, archives: &[PathBuf]) -> Result<()> {
        let used = self
            .rows
            .iter()
            .filter_map(|i| i.path.clone())
            .collect::<HashSet<_>>();
        for file in files.all().filter(|p| !used.contains(*p)) {
            self.rows.push(Image {
                name: super::filename(file).to_ascii_lowercase(),
                source: None,
                path: Some(file.clone()),
                frames: vec![],
            });
        }
        let mut physical = HashMap::new();
        for (id, image) in self.rows.iter().enumerate() {
            if let Some(path) = &image.path {
                physical.entry(path.clone()).or_insert(id);
            }
        }
        for (id, image) in self
            .rows
            .iter_mut()
            .enumerate()
            .filter(|(_, i)| !i.frames.is_empty())
        {
            let base = &image.name;
            self.sequences.entry(key(base)).or_insert(id);
            let source = image.source.context("序列缺少来源")?;
            let dir = archives[source].parent().context("无效包路径")?;
            for (i, frame) in image.frames.iter_mut().enumerate() {
                let path = files.resolve(dir, &format!("{base}_{i}"));
                *frame = path.and_then(|p| physical.get(p)).copied();
                if i == 0 {
                    image.path = path.cloned();
                }
            }
        }
        Ok(())
    }
    pub fn path(&self, id: usize) -> Option<&Path> {
        self.rows.get(id)?.path.as_deref()
    }
    pub fn diffuse<'a>(&'a self, files: &'a Textures, dir: &Path, name: &str) -> Option<&'a Path> {
        let name = key(name);
        if let Some(&id) = self.sequences.get(&name) {
            return self.path(id);
        }
        files.resolve(dir, &name).map(PathBuf::as_path)
    }
    pub fn missing(&self, files: &Textures, dir: &Path, name: &str) -> Vec<String> {
        let key = key(name);
        if let Some(&id) = self.sequences.get(&key) {
            let image = &self.rows[id];
            return image
                .frames
                .iter()
                .enumerate()
                .filter(|(_, frame)| frame.is_none())
                .map(|(i, _)| format!("{}_{}", image.name, i))
                .collect();
        }
        if self.diffuse(files, dir, name).is_none() {
            vec![name.into()]
        } else {
            vec![]
        }
    }
    pub fn surface(&self, def: &Entry<Material>, slot: usize) -> Option<usize> {
        let name = key(def.record.maps.get(slot)?);
        if matches!(name.as_str(), "none" | "0" | "") {
            return None;
        }
        let (id, image) = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, img)| img.name.trim_end_matches(".dds") == name)
            .min_by_key(|(_, img)| {
                (
                    img.source != Some(def.source),
                    img.path.is_none() && img.frames.is_empty(),
                )
            })?;
        if image.frames.is_empty() {
            Some(id)
        } else {
            image.frames.iter().flatten().copied().next()
        }
    }
}
