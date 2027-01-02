/*
 * [INPUT]: assets 只读资源索引、World 资源目录、可显示的地形含仅预览网格、原场景与可选变更计划
 * [OUTPUT]: 最终内容身份、手工植被来源及变体碰撞、桌面和离线三维数据、RGBA 缩略图、布置请求、原始编号、地表与寻路双版本及缺失清单
 * [POS]: 查看器数据打包、持久化标签、无本机路径的离线提示词、启动与定位截图读写
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::assets::Catalog;
use crate::{edit::Plan, layout::World, sco::Scene, store};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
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
        for color in row.as_chunks::<4>().0.iter().step_by(step as usize) {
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
    bodies: BTreeMap<String, Option<crate::assets::Body>>,
    models: BTreeMap<String, Vec<Value>>,
    textures: BTreeMap<String, String>,
    missing: BTreeSet<String>,
    vertices: usize,
}
impl Library {
    fn part(&mut self, c: &Catalog, id: usize) -> Result<Value> {
        let (source, mat) = c.appearance(id)?;
        self.vertices += c.meshes[id].record.vertices as usize;
        ensure!(self.vertices <= 2_000_000, "几何数据超出预览预算");
        let g = c.geometry(id)?;
        let cutoff = mat.map_or(0, |m| (m.flags >> 12) & 3);
        let mut texture = None;
        if let Some(name) = mat
            .map(|m| m.maps[0].as_str())
            .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("none"))
        {
            let key = format!("{}:{}", source, name);
            if !self.textures.contains_key(&key) && self.textures.len() < 256 {
                match c.map_pixels(id, name).and_then(png) {
                    Ok(data) => {
                        self.textures.insert(key.clone(), data);
                    }
                    Err(_) => {
                        self.missing.insert(format!("DDS {name}"));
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
        for &id in c.mesh_parts(name) {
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
        let body=world.project.definition(o.kind,&o.name).and_then(|d|d.collision(o)).unwrap_or("");
        if let Some(c)=c{
            if !matches!(body,""|"none"|"0")&&!lib.bodies.contains_key(body){
                let geometry=c.collision(body).ok().flatten();
                if geometry.is_none(){lib.missing.insert(format!("未解析碰撞体 {body}"));}
                lib.bodies.insert(body.into(),geometry);
            }
            lib.load(c,mesh);
            if mesh.is_empty() && matches!(o.kind, "item" | "prop" | "flora"){
                lib.missing.insert(format!("找不到对象定义或模型 {}",o.name));
            }
        }
        let placeholder=c.is_some() && matches!(o.kind, "item" | "prop" | "flora")
            && lib.models.get(mesh).is_none_or(Vec::is_empty);
        json!({"id":id,"kind":o.kind,"position":o.position,"rotation":o.rotation,"scale":o.scale,
          "number":o.number,"menu":o.menu,"name":o.name,"mesh":mesh,"body":body,"hidden":hidden,"placeholder":placeholder,
          "binding":world.project.binding(o),"conflict":world.project.conflict(o)})
    }).collect()
}
fn nature(
    world: &World,
    land: &crate::terrain::Landscape,
    c: Option<&Catalog>,
    lib: &mut Library,
) -> Value {
    let mut n = crate::terrain::environment::Nature::sample(land, world.project);
    let mut missing = vec![];
    let mut budget = 2_500_000usize;
    let main_issues = std::mem::take(&mut lib.missing);
    let mut simplified = vec![];
    for (name, batch) in &mut n.batches {
        if let Some(cat) = c {
            let triangles = cat
                .mesh_parts(name)
                .iter()
                .map(|&i| cat.meshes[i].record.triangles as usize)
                .sum::<usize>();
            let cost = triangles.saturating_mul(batch.items.len());
            if cost > budget {
                batch.proxy = true;
                simplified.push(name);
                continue;
            }
            budget -= cost;
            lib.load(cat, name)
        }
        if lib.models.get(name).is_none_or(Vec::is_empty) {
            missing.push(name)
        }
    }
    lib.missing = main_issues;
    if n.summary.get("total").is_some() {
        n.summary["simplified_models"] = json!(simplified);
        n.summary["missing_models"] = json!(missing);
    }
    json!(n)
}
pub fn snapshot(
    world: &World,
    plan: Option<&Plan>,
    map_only: bool,
    focus: Option<usize>,
) -> Result<Value> {
    let (p, s) = (world.project, world.src);
    let c = if map_only {
        None
    } else {
        world.catalog.as_deref()
    };
    let mut lib = Library::default();
    let interior = &p.sites[&s.name].interior;
    if let Some(cat) = c
        && !interior.eq_ignore_ascii_case("none")
    {
        lib.load(cat, interior)
    }
    let ground = pack_ground(&world.land, &s.scene, c, &mut lib);
    let original = objects(world, &s.scene, c, &mut lib);
    let next = plan.map(|plan| Scene::parse(&plan.bytes)).transpose()?;
    let mut alternate = json!({});
    let proposed = next
        .as_ref()
        .map(|scene| objects(world, scene, c, &mut lib));
    if let (Some(plan), Some(scene)) = (plan, &next) {
        let changed = |kind: &str| {
            plan.spatial
                .iter()
                .any(|v| v["op"].as_str().is_some_and(|op| op.starts_with(kind)))
        };
        if changed("terrain.") {
            let land = crate::terrain::Landscape::for_scene(
                plan.site.as_ref().unwrap_or(&p.sites[&s.name]),
                scene,
                world.level,
            );
            alternate["ground"] = json!(pack_ground(&land, scene, c, &mut lib));
            alternate["surface"] = land.summary();
            if !map_only {
                alternate["nature"] = nature(world, &land, c, &mut lib);
            }
        }
        if changed("navmesh.") {
            alternate["vertices"] = json!(scene.vertices);
            alternate["faces"] = json!(scene.faces);
        }
    }
    let natural = if map_only {
        Value::Null
    } else {
        nature(world, &world.land, c, &mut lib)
    };
    lib.missing.extend(world.issue.iter().cloned());
    ensure!(
        focus.is_none_or(|i| i < proposed.as_ref().unwrap_or(&original).len()),
        "指定的聚焦对象不存在"
    );
    let surface = world.land.summary();
    let content_identity = crate::verification::content(
        p,
        s,
        plan.map_or(s.data.as_slice(), |v| &v.bytes),
        plan.and_then(|v| v.site.as_ref())
            .unwrap_or(&p.sites[&s.name]),
        world.level,
    )?;
    let data = json!({"content_identity":content_identity,"name":s.name,"title":p.title(&s.name),"revision":s.revision,"original":original,"proposed":proposed,"floraSource":p.flora_source,"floraIssue":p.flora_issue,
        "request":plan.map(|x|&x.request),"insertedBy":plan.map(|x|&x.inserted_by),
        "removed":plan.map(|x|&x.removed),"added":plan.map(|x|&x.added),"originalIds":plan.map(|x|&x.original_ids),
        "alternate":alternate,"nature":natural,"spatial":plan.map(|p|&p.spatial),"ground":ground,"focus":focus,"vertices":s.scene.vertices,"faces":s.scene.faces,"bodies":lib.bodies,"models":lib.models,"textures":lib.textures,
        "interior":interior,"indoors":p.sites[&s.name].flags&1!=0,
        "missing":lib.missing,"mapOnly":c.is_none(),"surface":surface,"review":plan.map(|p|&p.review)});
    Ok(data)
}

// ---- 定位信息写入 PNG 标准 iTXt，保留原图像素与压缩数据 ----
const TAG: &str = "oh-my-scene";
const POINT_LIMIT: usize = 128 * 1024;

#[cfg(feature = "desktop")]
pub fn annotate(bytes: &[u8], point: &Value) -> Result<Vec<u8>> {
    use png::text_metadata::{EncodableTextChunk, ITXtChunk};
    let text = serde_json::to_string(point)?;
    ensure!(
        text.len() <= POINT_LIMIT && point.get("request").is_none(),
        "截图定位数据无效"
    );
    // PNG 签名 8 字节，固定长度的 IHDR 块 25 字节。
    ensure!(
        bytes.len() >= 33 && bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
        "截图无效"
    );
    let mut out = Vec::with_capacity(bytes.len() + text.len() + 64);
    out.extend_from_slice(&bytes[..33]);
    ITXtChunk::new(TAG, text).encode(&mut out)?;
    out.extend_from_slice(&bytes[33..]);
    Ok(out)
}

pub fn locate(path: &Path) -> Result<Value> {
    let file = fs::File::open(path)?;
    ensure!(file.metadata()?.len() <= 96 * 1024 * 1024, "截图过大");
    let reader = png::Decoder::new(std::io::BufReader::new(file)).read_info()?;
    let chunk = reader
        .info()
        .utf8_text
        .iter()
        .find(|c| c.keyword == TAG && !c.compressed)
        .context("未找到定位信息，请使用原始 PNG 或核对图中的场景编号和坐标")?;
    let text = chunk.get_text()?;
    ensure!(text.len() <= POINT_LIMIT, "定位信息过大");
    let point: Value = serde_json::from_str(&text)?;
    ensure!(
        point["scene"].is_string() && point["revision"].is_string() && point["camera"].is_object(),
        "截图缺少场景信息"
    );
    Ok(point)
}

fn export_html(data: &Value, out: &Path) -> Result<()> {
    let html = include_str!("../viewer/index.html")
        .replace("/*STYLE*/", include_str!("../viewer/style.css"))
        .replace("/*LICENSE*/", include_str!("../node_modules/three/LICENSE"))
        .replace(
            "/*SCRIPT*/",
            include_str!(concat!(env!("OUT_DIR"), "/viewer.js")),
        )
        .replace(
            "/*PROMPT*/",
            &serde_json::to_string(&crate::prompt())?.replace('<', "\\u003c"),
        )
        .replace(
            "/*DATA*/",
            &serde_json::to_string(data)?.replace('<', "\\u003c"),
        );
    let path = std::env::current_dir()?.join(out);
    store::temp(&path, html.as_bytes())?.persist_noclobber(&path)?;
    Ok(())
}
pub fn render(
    world: &World,
    plan: Option<&Plan>,
    out: Option<&Path>,
    open: bool,
    map_only: bool,
    focus: Option<usize>,
    draft: Option<&crate::draft::Tab>,
) -> Result<Value> {
    let png = out.is_some_and(|p| p.extension().is_some_and(|v| v.eq_ignore_ascii_case("png")));
    if let Some(path) = out {
        ensure!(
            !path.try_exists()?
                && (png
                    || path
                        .extension()
                        .is_some_and(|v| v.eq_ignore_ascii_case("html"))),
            "请指定新的 .png 或 .html 文件"
        );
    }
    #[cfg(not(feature = "desktop"))]
    ensure!(
        !open && !png,
        "当前为无界面构建，请使用桌面版或 --out 新文件.html"
    );
    let mut data = snapshot(world, plan, map_only, focus)?;
    if let Some(t) = draft {
        data["tab"] = json!({"id":t.id,"version":t.version,"name":t.name});
        data["draft_identity"] = json!(crate::verification::draft(t)?);
    }
    if let Some(path) = out {
        if png {
            #[cfg(feature = "desktop")]
            crate::desktop::present(&world.project.root, &data, Some(path))?;
        } else {
            export_html(&data, path)?;
        }
    }
    let mut tab = Value::Null;
    if open {
        let source = crate::draft::Source {
            project: world.project,
            scene: world.src,
            game: world.game.as_deref(),
            level: world.level,
        };
        tab = source.create(None, plan.map(|_| &data["request"]), focus, map_only, true)?;
        crate::draft::wake()?;
    }
    let file = out.map(fs::canonicalize).transpose()?;
    let rows = if plan.is_some() {
        "proposed"
    } else {
        "original"
    };
    Ok(
        json!({"content_identity":data["content_identity"],"draft_identity":data["draft_identity"],"file":file,"desktop":open,"tab":tab,"surface":if data["alternate"]["surface"].is_null(){&data["surface"]}else{&data["alternate"]["surface"]},"pending":plan.is_some(),
        "nature":if data["alternate"]["nature"].is_null(){&data["nature"]["summary"]}else{&data["alternate"]["nature"]["summary"]},
        "models":data["models"].as_object().map_or(0, |m| m.len()),
        "textures":data["textures"].as_object().map_or(0, |m| m.len()),
        "missing":data["missing"],"objects":data[rows].as_array().map_or(0,Vec::len),"revision":world.src.revision}),
    )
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
fn surface_map(lib: &mut Library, c: &Catalog, mat: &str, slot: usize) -> Option<String> {
    let Some(index) = c.surface_map(mat, slot) else {
        lib.missing
            .insert(format!("地表材质 {mat} · 贴图通道 {slot}"));
        return None;
    };
    let key = format!("surface/{index}");
    if lib.textures.contains_key(&key) {
        return Some(key);
    }
    match c.image_pixels(index).and_then(png) {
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
fn pack_ground(
    land: &crate::terrain::Landscape,
    scene: &Scene,
    c: Option<&Catalog>,
    lib: &mut Library,
) -> Option<Value> {
    let preview = land.preview_mesh(scene);
    let t = land.mesh.as_ref().or(preview.as_ref())?;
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

#[cfg(all(test, feature = "desktop"))]
#[test]
fn screenshot_round_trip() -> Result<()> {
    let mut raw = vec![];
    {
        let mut encoder = png::Encoder::new(&mut raw, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&[1, 2, 3, 255])?;
    }
    let file = tempfile::NamedTempFile::new()?;
    fs::write(file.path(), &raw)?;
    assert!(locate(file.path()).is_err());
    let mut point = json!({"scene":"scn_street","title":"江户","revision":"v1","camera":{},"selection":{"hit":[1,2,3.25]}});
    let png = annotate(&raw, &point)?;
    fs::write(file.path(), &png)?;
    assert_eq!(locate(file.path())?, point);
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info()?;
    let mut pixel = [0; 4];
    reader.next_frame(&mut pixel)?;
    assert_eq!(pixel, [1, 2, 3, 255]);
    point["request"] = json!({"ops":[]});
    assert!(annotate(&raw, &point).is_err());
    Ok(())
}
