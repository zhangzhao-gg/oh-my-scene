/*
 * [INPUT]: module.ini、物品表、BRF、DDS 和可选本体路径
 * [OUTPUT]: Catalog 的分件、贴图、材质、碰撞与几何查询
 * [POS]: 场景预览和定位共用的只读资源索引，源自 OpenBRF Studio 的静态读取逻辑
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod brf;
mod dds;
mod models;
mod project;
#[cfg(test)]
mod tests;
mod textures;
use anyhow::{Context, Result};
pub use brf::{Body, Geometry};
use brf::{Material, Mesh};
use std::{collections::HashMap, fs, path::Path};
use textures::Images;

pub struct Entry<T> {
    source: usize,
    pub record: T,
}

pub struct Catalog {
    project: project::Project,
    pub meshes: Vec<Entry<Mesh>>,
    materials: HashMap<String, Vec<Entry<Material>>>,
    bodies: HashMap<String, (usize, usize, usize)>,
    images: Images,
    items: HashMap<String, String>,
    groups: HashMap<String, Vec<usize>>,
}

fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

// ---- 模型先选同包材质，找不到时回退到最后一个大小写完全相同的定义 ----
fn preferred<'a>(items: &'a [Entry<Material>], source: usize, name: &str) -> Option<&'a Material> {
    items
        .iter()
        .find(|e| e.source == source)
        .or_else(|| items.iter().rfind(|e| e.record.name == name))
        .or_else(|| items.first())
        .map(|e| &e.record)
}

impl Catalog {
    pub fn open(dir: &Path, game: Option<&Path>) -> Result<Self> {
        let project = project::Project::open(dir, game)?;
        let items = models::items(&project.root);
        let mut catalog = Self {
            project,
            items,
            meshes: vec![],
            materials: HashMap::new(),
            bodies: HashMap::new(),
            images: Images::default(),
            groups: HashMap::new(),
        };
        for source in 0..catalog.project.archives.len() {
            catalog.index(source)?;
        }
        catalog.groups = models::group(&catalog.meshes);
        catalog
            .images
            .link(&catalog.project.textures, &catalog.project.archives)?;
        Ok(catalog)
    }

    fn index(&mut self, source: usize) -> Result<()> {
        let path = &self.project.archives[source];
        let dir = path.parent().context("BRF 缺少父目录")?;
        let bytes = fs::read(path).with_context(|| path.display().to_string())?;
        let bank =
            brf::parse(&bytes).with_context(|| format!("BRF 解析失败 {}", path.display()))?;
        for (name, offset, len) in bank.bodies {
            self.bodies
                .insert(name.to_ascii_lowercase(), (source, offset, len));
        }
        self.meshes.extend(
            bank.meshes
                .into_iter()
                .map(|record| Entry { source, record }),
        );
        for record in bank.materials {
            self.materials
                .entry(record.name.to_ascii_lowercase())
                .or_default()
                .push(Entry { source, record });
        }
        for (name, flags) in bank.textures {
            self.images
                .add(&self.project.textures, source, dir, name, flags);
        }
        Ok(())
    }

    pub fn directories(&self) -> (&Path, Option<&Path>) {
        (&self.project.root, self.project.game.as_deref())
    }
    pub fn item_mesh(&self, id: &str) -> Option<&str> {
        self.items.get(&id.to_ascii_lowercase()).map(String::as_str)
    }
    pub fn mesh_parts(&self, name: &str) -> &[usize] {
        self.groups
            .get(&name.to_ascii_lowercase())
            .map_or(&[], Vec::as_slice)
    }
    pub fn collision(&self, name: &str) -> Result<Option<Body>> {
        let Some(&(source, start, len)) = self.bodies.get(&name.to_ascii_lowercase()) else {
            return Ok(None);
        };
        Body::read(&self.project.archives[source], start, len).map(Some)
    }
    pub fn geometry(&self, id: usize) -> Result<Geometry> {
        let e = self.meshes.get(id).context("无此网格")?;
        e.record.geometry(&self.project.archives[e.source])
    }
    pub fn appearance(&self, id: usize) -> Result<(String, Option<&Material>)> {
        let entry = self.meshes.get(id).context("无此网格")?;
        let name = &entry.record.material;
        let material = self
            .materials
            .get(&name.to_ascii_lowercase())
            .and_then(|defs| preferred(defs, entry.source, name));
        Ok((filename(&self.project.archives[entry.source]), material))
    }
    pub fn map_pixels(&self, id: usize, name: &str) -> Result<Vec<u8>> {
        let source = self.meshes.get(id).context("无此网格")?.source;
        let dir = self.project.archives[source]
            .parent()
            .context("无效包路径")?;
        let path = self
            .images
            .diffuse(&self.project.textures, dir, name)
            .context("找不到贴图")?;
        dds::rgba(path, true)
    }
    pub fn surface_map(&self, material: &str, slot: usize) -> Option<usize> {
        let def = self
            .materials
            .get(&material.to_ascii_lowercase())?
            .iter()
            .min_by_key(|m| (m.source, &m.record.name))?;
        self.images.surface(def, slot)
    }
    pub fn image_pixels(&self, id: usize) -> Result<Vec<u8>> {
        let path = self.images.path(id).context("未匹配 DDS 文件")?;
        dds::rgba(path, true)
    }
}

#[test]
fn same_archive_beats_last_global_definition() {
    let entry = |source, name: &str| Entry {
        source,
        record: Material {
            name: name.into(),
            maps: Default::default(),
            flags: source as u32,
        },
    };
    let defs = [entry(0, "a"), entry(1, "A"), entry(2, "a"), entry(3, "A")];
    assert_eq!(preferred(&defs, 1, "a").unwrap().flags, 1);
    assert_eq!(preferred(&defs, 4, "a").unwrap().flags, 2);
}
