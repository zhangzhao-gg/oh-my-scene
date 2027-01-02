/*
 * [INPUT]: assets 只读资源索引、项目、场景和可选的本体目录
 * [OUTPUT]: 复用 MOD 或独立本体资源索引、支持草稿场景声明的 World、本体和水位参数、对象模型、模型采样、落点与复核
 * [POS]: 查询、预览与布置使用同一份只读坐标和 BRF 索引
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
pub(crate) mod bounds;
mod model;
mod placement;
mod review;

use crate::assets::Catalog;
use crate::{
    project::{Project, Snapshot},
    sco::Object,
    terrain::Landscape,
};
pub use model::Model;
pub use placement::Position;
pub use review::{Review, review};
use std::path::Path;

pub struct World<'a> {
    pub game: Option<std::path::PathBuf>,
    pub level: Option<f32>,
    pub project: &'a Project,
    pub src: &'a Snapshot,
    pub land: Landscape,
    pub catalog: Option<std::rc::Rc<Catalog>>,
    pub issue: Option<String>,
    surfaces: std::cell::RefCell<model::Surfaces>,
}
impl<'a> World<'a> {
    pub fn read(
        project: &'a Project,
        src: &'a Snapshot,
        game: Option<&Path>,
        level: Option<f32>,
        load: bool,
    ) -> Self {
        let land = Landscape::read(&project.sites[&src.name], src, level);
        let (catalog, issue) = match load.then(|| {
            if project.root.as_os_str().is_empty() {
                Catalog::standalone(game.ok_or_else(|| anyhow::anyhow!("独立预览未指定本体目录"))?)
            } else {
                Catalog::open(&project.root, game)
            }
        }) {
            Some(Ok(c)) => (Some(std::rc::Rc::new(c)), None),
            Some(Err(e)) => (None, Some(format!("无法读取 BRF，部分检查不可用。{e:#}"))),
            None => (None, None),
        };
        Self {
            game: game.map(Path::to_path_buf),
            level,
            project,
            src,
            land,
            catalog,
            issue,
            surfaces: Default::default(),
        }
    }
    pub fn with_source<'b>(&'b self, src: &'b Snapshot) -> World<'b> {
        self.rebind(self.project, src)
    }
    pub fn rebind<'b>(&'b self, project: &'b Project, src: &'b Snapshot) -> World<'b> {
        World {
            src,
            project,
            game: self.game.clone(),
            level: self.level,
            catalog: self.catalog.clone(),
            issue: self.issue.clone(),
            surfaces: Default::default(),
            land: Landscape::read(&project.sites[&src.name], src, self.level),
        }
    }
    pub fn model<'b>(&'b self, o: &Object) -> Option<(&'b str, bool)> {
        if o.kind == "item" {
            return Some((self.catalog.as_ref()?.item_mesh(&o.name)?, false));
        }
        let d = self.project.definition(o.kind, &o.name)?;
        let variant = if o.kind == "flora" {
            o.number as usize
        } else {
            0
        };
        Some((d.meshes.get(variant)?, d.hidden))
    }
    fn parts(&self, o: &Object) -> &[usize] {
        let Some((name, _)) = self.model(o) else {
            return &[];
        };
        self.catalog
            .as_ref()
            .map(|c| c.mesh_parts(name))
            .unwrap_or_default()
    }
}
