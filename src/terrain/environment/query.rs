/*
 * [INPUT]: 单句地形描述、生成参数、本体目录、可选地形码或场景与标签
 * [OUTPUT]: 只读地形、估算植被、可保存请求，以及无需 MOD 的本体资源预览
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
    /// 本地关键词生成，例如：小型雪山与河流
    #[arg(long, conflicts_with_all = ["scene", "tab", "code", "set"])]
    prompt: Option<String>,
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
    let description = q.prompt.as_deref().map(super::prompt::parse).transpose()?;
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
        let mut p = if q.prompt.is_some() {
            Project::standalone(cli.game.as_deref())?
        } else if q.scene.is_some() || cli.module.join("module.ini").try_exists()? {
            Project::open(&cli.module, cli.game.as_deref())?
        } else {
            ensure!(cli.module == std::path::Path::new("."), "找不到 MOD");
            Project::standalone(cli.game.as_deref())?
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
        .patch(
            &description
                .as_ref()
                .map(|v| v.settings.clone())
                .unwrap_or(serde_json::from_str(&q.set)?),
        )?;
    let mut result = code.info();
    if let (Some(text), Some(description)) = (&q.prompt, &description) {
        result["generation"] = json!({"prompt":text.trim(),"summary":description.summary,"settings":result["settings"],"code":code.hex()});
    }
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
        needs_models && (!p.root.as_os_str().is_empty() || game.is_some()),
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
        result["nature"] = Nature::sample(land, &p).summary;
    }
    Ok(result)
}

#[cfg(feature = "desktop")]
pub fn from_prompt(text: &str, game: Option<&std::path::Path>) -> Result<Value> {
    let description = super::prompt::parse(text)?;
    let mut project = Project::standalone(game)?;
    let snapshot = blank(&mut project)?;
    let code = Code::parse(
        project.sites[&snapshot.name]
            .terrain_code
            .as_deref()
            .unwrap(),
    )?
    .patch(&description.settings)?;
    project.sites.get_mut(&snapshot.name).unwrap().terrain_code = Some(code.hex());
    let world = World::read(&project, &snapshot, game, None, game.is_some());
    let mut data = preview::snapshot(&world, None, false, None)?;
    data["generation"] = json!({"prompt":text.trim(),"summary":description.summary,"settings":code.info()["settings"],"code":code.hex()});
    Ok(data)
}

#[cfg(all(test, feature = "desktop"))]
#[test]
fn sentence_preview_and_cli_share_code_and_surface() -> Result<()> {
    use clap::Parser;
    let text = "小型雪山与河流";
    let cli = crate::Cli::try_parse_from(["oh-my-scene", "terrain", "--prompt", text])?;
    let crate::Command::Terrain(query) = &cli.cmd else {
        unreachable!()
    };
    let result = run(&cli, query)?;
    let data = from_prompt(text, None)?;
    assert_eq!(data["generation"]["code"], result["code"]);
    assert_eq!(data["generation"]["settings"], result["settings"]);
    assert_eq!(data["surface"]["extent"], result["surface"]["extent"]);
    assert!(data.get("confirmation").is_none());
    assert!(data.get("tab").is_none_or(Value::is_null));
    Ok(())
}

#[cfg(all(test, feature = "desktop"))]
#[test]
fn sentence_preview_loads_game_resources_without_a_module() -> Result<()> {
    use std::fs;
    let game = tempfile::tempdir()?;
    fs::create_dir(game.path().join("CommonRes"))?;
    fs::create_dir(game.path().join("Data"))?;
    let flags = (1000u64 << 32) | 0x400000 | 4;
    fs::write(
        game.path().join("Data/flora_kinds.txt"),
        format!("1\npine {flags} 1\n pine_a 0\n"),
    )?;
    let mut brf = vec![];
    let text = |bytes: &mut Vec<u8>, value: &str| {
        bytes.extend((value.len() as u32).to_le_bytes());
        bytes.extend(value.as_bytes());
    };
    text(&mut brf, "mesh");
    brf.extend(1u32.to_le_bytes());
    text(&mut brf, "pine_a");
    brf.extend(0u32.to_le_bytes());
    text(&mut brf, "none");
    brf.extend([0; 20]);
    text(&mut brf, "end");
    fs::write(game.path().join("CommonRes/trees.brf"), brf)?;
    let data = from_prompt("小型平原茂密植被", Some(game.path()))?;
    assert_eq!(data["mapOnly"], false);
    assert!(data["nature"]["summary"]["total"].as_u64().unwrap() > 0);
    assert!(!data["models"]["pine_a"].as_array().unwrap().is_empty());
    assert_eq!(data["nature"]["summary"]["missing_models"], json!([]));
    assert!(
        data["missing"]
            .as_array()
            .unwrap()
            .iter()
            .all(|issue| !issue.as_str().unwrap().contains("无法读取 BRF"))
    );
    assert!(!game.path().join("module.ini").exists());
    Ok(())
}
