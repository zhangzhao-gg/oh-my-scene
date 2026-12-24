/*
 * [INPUT]: World 资源目录、地表、原场景与可选变更计划
 * [OUTPUT]: 离线三维快照、布置请求与来源、原始编号、地表和室内标志、布局检查和缺失清单
 * [POS]: 查看器数据打包与启动
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{edit::Plan, layout::World, sco::Scene, store};
use anyhow::{Result, ensure};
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
    ensure!(data.len() >= 8, "图像头截断");
    let w = u32::from_le_bytes(data[0..4].try_into()?);
    let h = u32::from_le_bytes(data[4..8].try_into()?);
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) == ((data.len() - 8) / 4) as u64,
        "图像尺寸有误"
    );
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
fn objects(world: &World, s: &Scene, c: Option<&Catalog>, lib: &mut Library) -> Vec<Value> {
    s.objects.iter().enumerate().map(|(id,o)|{
        let (mesh,hidden)=world.model(o).unwrap_or_default();
        if let Some(c)=c{
            lib.load(c,mesh);
            if mesh.is_empty() && matches!(o.kind, "item" | "prop" | "flora"){
                lib.missing.insert(format!("找不到对象定义或模型 {}",o.name));
            }
        }
        let placeholder=c.is_some() && matches!(o.kind, "item" | "prop" | "flora")
            && lib.models.get(mesh).is_none_or(Vec::is_empty);
        json!({"id":id,"kind":o.kind,"position":o.position,"rotation":o.rotation,"scale":o.scale,
          "number":o.number,"menu":o.menu,"name":o.name,"mesh":mesh,"hidden":hidden,"placeholder":placeholder,
          "binding":world.project.binding(o),"conflict":world.project.conflict(o)})
    }).collect()
}
pub fn render(
    world: &World,
    plan: Option<&Plan>,
    out: &Path,
    open: bool,
    map_only: bool,
    focus: Option<usize>,
) -> Result<Value> {
    ensure!(
        out.extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("html"))
            && !out.try_exists()?,
        "请指定新 .html 文件"
    );
    let (p, s) = (world.project, world.src);
    let c = if map_only {
        None
    } else {
        world.catalog.as_ref()
    };
    let mut lib = Library::default();
    let interior = &p.sites[&s.name].interior;
    if let Some(cat) = c
        && !interior.eq_ignore_ascii_case("none")
    {
        lib.load(cat, interior)
    }
    let ground = ground(world, c, &mut lib);
    let original = objects(world, &s.scene, c, &mut lib);
    let next = plan.map(|plan| Scene::parse(&plan.bytes)).transpose()?;
    let proposed = next
        .as_ref()
        .map(|scene| objects(world, scene, c, &mut lib));
    lib.missing.extend(world.issue.iter().cloned());
    ensure!(
        focus.is_none_or(|i| i < proposed.as_ref().unwrap_or(&original).len()),
        "指定的聚焦对象不存在"
    );
    let surface = world.land.summary();
    let data = json!({"name":s.name,"title":p.title(&s.name),"revision":s.revision,"original":original,"proposed":proposed,
        "request":plan.map(|x|&x.request),"insertedBy":plan.map(|x|&x.inserted_by),
        "removed":plan.map(|x|&x.removed),"added":plan.map(|x|&x.added),"originalIds":plan.map(|x|&x.original_ids),
        "ground":ground,"focus":focus,"vertices":s.scene.vertices,"faces":s.scene.faces,"models":lib.models,"textures":lib.textures,
        "interior":interior,"indoors":p.sites[&s.name].flags&1!=0,
        "missing":lib.missing,"mapOnly":c.is_none(),"surface":surface,"review":plan.map(|p|&p.review)});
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
        json!({"file":path,"surface":surface,"pending":plan.is_some(),"models":lib.models.len(),"textures":lib.textures.len(),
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

// ---- 从 MOD 或本体加载同一套地表定义，不依赖机器上的固定编号 ----
fn specs(c: &Catalog) -> BTreeMap<String, (String, f32)> {
    let (module, base) = c.directories();
    let text = Some(module)
        .into_iter()
        .chain(base)
        .find_map(|root| {
            let parent = root.join("Data");
            if !parent.symlink_metadata().ok()?.is_dir() {
                return None;
            }
            let path = parent.join("ground_specs.txt");
            crate::project::regular(&path).ok()?;
            fs::read_to_string(path).ok()
        })
        .unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?.to_ascii_lowercase();
            let mat = words.nth(1)?.to_string();
            let size = words.next()?.parse::<f32>().ok()?;
            (size.is_finite() && size > 0.01 && size < 100_000.).then_some((name, (mat, size)))
        })
        .collect()
}
fn map_index(cat: &Catalog, material: &str, slot: usize) -> Option<usize> {
    let def = cat
        .materials()
        .find(|m| m.record.name.eq_ignore_ascii_case(material))?;
    let name = def.record.maps[slot].to_ascii_lowercase();
    if matches!(name.as_str(), "none" | "0" | "") {
        return None;
    }
    let (id, img) = cat
        .images
        .iter()
        .enumerate()
        .filter(|(_, im)| {
            im.name
                .to_ascii_lowercase()
                .trim_end_matches(".dds")
                .eq_ignore_ascii_case(name.trim_end_matches(".dds"))
        })
        .min_by_key(|(_, im)| {
            (
                im.source != Some(def.source),
                im.file.is_none() && im.frames.is_empty(),
            )
        })?;
    if img.frames.is_empty() {
        Some(id)
    } else {
        img.frames.iter().flatten().copied().next()
    }
}
fn surface_map(lib: &mut Library, c: &Catalog, mat: &str, slot: usize) -> Option<String> {
    let Some(index) = map_index(c, mat, slot) else {
        lib.missing
            .insert(format!("地表材质 {mat} · 贴图通道 {slot}"));
        return None;
    };
    let key = format!("surface/{index}");
    if lib.textures.contains_key(&key) {
        return Some(key);
    }
    match c.image_pixels(index, true).and_then(png) {
        Ok(img) => {
            lib.textures.insert(key.clone(), img);
            Some(key)
        }
        Err(e) => {
            lib.missing.insert(format!("地表贴图 {mat} · {e}"));
            None
        }
    }
}
fn ground(world: &World, c: Option<&Catalog>, lib: &mut Library) -> Option<Value> {
    let t = world.land.mesh.as_ref()?;
    let (w, h, step) = t.extent();
    let types = c.map(specs).unwrap_or_default();
    let layers = t
        .brushes()
        .map(|(name, mask)| {
            let (mat, scale) = types
                .get(name)
                .map_or((name, 4.), |(m, s)| (m.as_str(), *s));
            let map = c.and_then(|c| surface_map(lib, c, mat, 0));
            json!({"name":name,"scale":scale,"map":map,"weights":STANDARD.encode(mask)})
        })
        .collect::<Vec<_>>();
    let river = t.z.iter().any(|&z| z < t.plane).then(|| {
        let mat = if t.muddy { "river_mud" } else { "river" };
        let diffuse = c.and_then(|c| surface_map(lib, c, mat, 0));
        let bump = c.and_then(|c| surface_map(lib, c, mat, 2));
        json!({"plane":t.plane,"diffuse":diffuse,"bump":bump,"muddy":t.muddy})
    });
    Some(
        json!({"w":w,"h":h,"step":step,"layers":layers,"z":t.z,"split":STANDARD.encode(&t.diagonal),"river":river}),
    )
}
