/*
 * [INPUT]: 快照、可选计划及只读 Catalog
 * [OUTPUT]: 无网络依赖的 HTML、网格和贴图缺失列表
 * [POS]: 查看器数据打包与启动
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{
    edit::Plan,
    project::{Project, Snapshot},
    sco::{Object, Scene},
    store,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use openbrf_studio::Catalog;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

fn png(data: Vec<u8>) -> Result<String> {
    let w = u32::from_le_bytes(data[0..4].try_into()?);
    let h = u32::from_le_bytes(data[4..8].try_into()?);
    let step = w.max(h).div_ceil(256).max(1);
    let mut pixels = vec![];
    for row in data[8..]
        .chunks_exact(4 * w as usize)
        .step_by(step as usize)
    {
        for color in row.chunks_exact(4).step_by(step as usize) {
            pixels.extend_from_slice(color)
        }
    }
    let mut buf = vec![];
    let mut encoder = png::Encoder::new(&mut buf, w.div_ceil(step), h.div_ceil(step));
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(STANDARD.encode(buf))
}
#[derive(Default)]
struct Library {
    models: BTreeMap<String, Vec<Value>>,
    textures: BTreeMap<String, String>,
    missing: BTreeSet<String>,
    vertices: usize,
}
impl Library {
    fn part(&mut self, c: &Catalog, id: usize) -> Result<Value> {
        let trace = c.trace(id)?;
        self.vertices += trace.mesh.vertices as usize;
        ensure!(self.vertices <= 2_000_000, "几何数据超出预览预算");
        let g = c.geometry(id)?;
        let mat = trace.materials.first();
        let cutoff = mat.map_or(0, |m| (m.flags >> 12) & 3);
        let mut texture = None;
        if let Some(map) = mat.and_then(|m| m.maps.iter().find(|t| t.slot == "diffuse")) {
            let key = format!("{}:{}", trace.source.file, map.name);
            if !self.textures.contains_key(&key) && self.textures.len() < 256 {
                match c.map_pixels(id, map.name, true).and_then(png) {
                    Ok(data) => {
                        self.textures.insert(key.clone(), data);
                    }
                    Err(_) => {
                        self.missing.insert(format!("DDS {}", map.name));
                    }
                }
            }
            if self.textures.contains_key(&key) {
                texture = Some(key)
            }
        }
        Ok(
            json!({"p":g.positions,"n":g.normals,"uv":g.uv,"i":g.indices,"map":texture,"cut":cutoff}),
        )
    }
    fn load(&mut self, c: &Catalog, name: &str) {
        if name.is_empty() || name == "0" || self.models.contains_key(name) {
            return;
        }
        let mut parts = vec![];
        for &id in c.roster.mesh_parts(name) {
            match self.part(c, id) {
                Ok(part) => parts.push(part),
                Err(e) => {
                    self.missing.insert(format!("{name} {e}"));
                }
            }
        }
        if parts.is_empty() {
            self.missing.insert(format!("BRF {name}"));
        }
        self.models.insert(name.into(), parts);
    }
}
fn resolve(p: &Project, o: &Object, c: Option<&Catalog>) -> (String, bool) {
    if let Some(d) = p.definition(o.kind, &o.name) {
        let variant = if o.kind == "flora" {
            o.number as usize
        } else {
            0
        };
        return (d.meshes.get(variant).cloned().unwrap_or_default(), d.hidden);
    }
    if o.kind == "item"
        && let Some(i) = c.and_then(|c| {
            c.roster
                .items
                .iter()
                .find(|i| i.id.eq_ignore_ascii_case(&o.name))
        })
        && let Some(model) = i.models.first()
    {
        return (model.name.clone(), false);
    }
    (String::new(), false)
}
fn objects(p: &Project, s: &Scene, c: Option<&Catalog>, lib: &mut Library) -> Vec<Value> {
    s.objects.iter().enumerate().map(|(id,o)|{
        let (mesh,hidden)=resolve(p,o,c);
        if let Some(c)=c{lib.load(c,&mesh)}
        json!({"id":id,"kind":o.kind,"position":o.position,"rotation":o.rotation,"scale":o.scale,
          "number":o.number,"menu":o.menu,"name":o.name,"mesh":mesh,"hidden":hidden,"conflict":p.conflict(o)})
    }).collect()
}
pub fn render(
    p: &Project,
    s: &Snapshot,
    plan: Option<&Plan>,
    game: Option<&Path>,
    out: &Path,
    open: bool,
    map_only: bool,
) -> Result<Value> {
    ensure!(
        out.extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("html"))
            && !out.try_exists()?,
        "请指定新 .html 文件"
    );
    let c = if map_only {
        None
    } else {
        Some(Catalog::open(&p.root, game).context("读取模型失败，可使用 --map-only")?)
    };
    let mut lib = Library::default();
    let interior = &p.sites[&s.name].interior;
    if let Some(cat) = &c
        && interior != "none"
    {
        lib.load(cat, interior)
    }
    let original = objects(p, &s.scene, c.as_ref(), &mut lib);
    let next = plan.map(|plan| Scene::parse(&plan.bytes)).transpose()?;
    let proposed = next
        .as_ref()
        .map(|scene| objects(p, scene, c.as_ref(), &mut lib));
    let data = json!({"name":s.name,"revision":s.revision,"original":original,"proposed":proposed,
        "removed":plan.map(|x|&x.removed),"added":plan.map(|x|&x.added),
        "vertices":s.scene.vertices,"faces":s.scene.faces,"models":lib.models,"textures":lib.textures,
        "interior":interior,"missing":lib.missing,"mapOnly":map_only});
    let html = include_str!("../viewer/index.html")
        .replace("/*STYLE*/", include_str!("../viewer/style.css"))
        .replace(
            "/*LICENSE*/",
            include_str!("../../node_modules/three/LICENSE"),
        )
        .replace(
            "/*SCRIPT*/",
            include_str!(concat!(env!("OUT_DIR"), "/viewer.js")),
        )
        .replace(
            "/*DATA*/",
            &serde_json::to_string(&data)?.replace('<', "\\u003c"),
        );
    let path = std::env::current_dir()?.join(out);
    store::temp(&path, html.as_bytes())?.persist_noclobber(&path)?;
    let path = fs::canonicalize(path)?;
    if open {
        launch(&path)?
    }
    Ok(
        json!({"file":path,"pending":plan.is_some(),"models":lib.models.len(),"textures":lib.textures.len(),
        "missing":lib.missing,"objects":proposed.as_ref().unwrap_or(&original).len(),"revision":s.revision}),
    )
}
fn launch(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command.arg(path).spawn()?;
    Ok(())
}
