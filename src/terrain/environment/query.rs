/*
 * [INPUT]: 生成参数、可选地形码或场景与标签
 * [OUTPUT]: 只读地形、估算植被、可保存请求和独立预览
 * [POS]: 连接 CLI、场景地表及离线导出
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{Code, Nature};
use crate::{
    Cli,
    layout::World,
    preview,
    project::{Project, Site, Snapshot, hash},
    sco::Scene,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Query {
    #[arg(conflicts_with = "tab")]
    scene: Option<String>,
    #[arg(long)]
    tab: Option<String>,
    #[arg(long)]
    code: Option<String>,
    /// 仅替换指定字段，例如 '{"vegetation":40,"disable_grass":false}'
    #[arg(long, default_value = "{}")]
    set: String,
    #[arg(long)]
    out: Option<PathBuf>,
}
fn blank(p: &mut Project) -> Result<Snapshot> {
    let name = "scn_terrain_preview".to_owned();
    let data = crate::store::empty_scene();
    let scene = Scene::parse(&data)?;
    p.sites.insert(
        name.clone(),
        Site {
            declared: true,
            flags: 256,
            interior: "none".into(),
            terrain_code: Some("0x000000003504d1950005014000007e1c000031fe000024a1".into()),
            ..Default::default()
        },
    );
    Ok(Snapshot {
        name,
        path: Default::default(),
        revision: hash(&[&data]),
        scene,
        data,
    })
}
pub fn run(cli: &Cli, q: &Query) -> Result<Value> {
    let (mut p, s, level, game, tab) = if let Some(id) = &q.tab {
        let book = crate::draft::read()?;
        let t = book.tab(id)?;
        let (p, s) = t.load()?;
        (
            p,
            s,
            t.level,
            t.game.clone(),
            Some((t.version, t.request(None)?)),
        )
    } else {
        let mut p = if q.scene.is_some() || cli.module.join("module.ini").try_exists()? {
            Project::open(&cli.module)?
        } else {
            ensure!(cli.module == std::path::Path::new("."), "找不到 MOD");
            Project::default()
        };
        let s = match &q.scene {
            Some(name) => p.load(name)?,
            None => blank(&mut p)?,
        };
        (p, s, cli.water_level, cli.game.clone(), None)
    };
    let site = &p.sites[&s.name];
    super::super::Source::of(site).validate()?;
    let original = Code::parse(site.terrain_code.as_deref().context("缺少地形码")?)?;
    let standalone = tab.is_none() && q.scene.is_none();
    let (version, request) = tab.unzip();
    let mut req = request
        .flatten()
        .unwrap_or_else(|| json!({"revision":s.revision,"ops":[]}));
    ensure!(
        req["revision"] == s.revision,
        "原场景或定义已改变，请重新核对草稿"
    );
    let ops = req["ops"].as_array_mut().context("草稿操作异常")?;
    let current = ops
        .iter()
        .find(|v| v["op"] == "terrain.generate")
        .map(|v| original.changed(v))
        .transpose()?
        .unwrap_or(original);
    let code = q
        .code
        .as_deref()
        .map(Code::parse)
        .transpose()?
        .unwrap_or(current)
        .patch(&serde_json::from_str(&q.set)?)?;
    let mut result = code.info();
    let mut request = None;
    if standalone {
        p.sites.get_mut(&s.name).unwrap().terrain_code = Some(code.hex());
    } else {
        result["scene"] = json!(s.name);
        result["revision"] = json!(s.revision);
        result["version"] = json!(version);
        ops.retain(|op| op["op"] != "terrain.generate");
        if original != code {
            ops.insert(0, json!({"op":"terrain.generate","code":code.hex()}));
        }
        if !ops.is_empty() {
            // ---- 从原场景重算笔刷、贴地和寻路，不能在上版草稿上二次叠加 ----
            request = Some(req);
        } else if current != code {
            result["restores_original"] = json!(true);
        }
    }
    let needs_models = q.out.is_some()
        || request.as_ref().is_some_and(|r| {
            r["ops"]
                .as_array()
                .is_some_and(|a| a.iter().any(|op| op["op"] != "terrain.generate"))
        });
    let world = World::read(
        &p,
        &s,
        game.as_deref(),
        level,
        needs_models && !p.root.as_os_str().is_empty(),
    );
    let plan = request
        .map(|req| crate::edit::plan(&world, serde_json::from_value(req)?))
        .transpose()?;
    let edited = if let Some(plan) = &plan {
        result["request"] = json!(plan.request);
        let site = plan.site.as_ref().unwrap_or(&p.sites[&s.name]);
        Some(super::super::Landscape::for_scene(
            site,
            &Scene::parse(&plan.bytes)?,
            level,
        ))
    } else {
        None
    };
    let land = edited.as_ref().unwrap_or(&world.land);
    let mesh = land
        .mesh
        .as_ref()
        .with_context(|| land.reason.clone().unwrap_or_default())?;
    result["surface"] = land.summary();
    result["height_range"] = json!([
        mesh.z.iter().copied().fold(f32::INFINITY, f32::min),
        mesh.z.iter().copied().fold(f32::NEG_INFINITY, f32::max)
    ]);
    if let Some(out) = &q.out {
        let preview = preview::render(&world, plan.as_ref(), Some(out), false, false, None, None)?;
        result["nature"] = preview["nature"].clone();
        result["preview"] = preview;
    } else {
        result["nature"] = Nature::sample(land, &p, game.as_deref()).summary;
    }
    Ok(result)
}
