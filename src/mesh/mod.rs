/*
 * [INPUT]: 版本化工作簿、原场景和本体目录、空间操作列表
 * [OUTPUT]: 排除生成操作后的高差笔刷、拓扑与入口验证结果和只读查询
 * [POS]: 分阶段执行空间编辑，复用同一资源索引
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod nav;
mod obstacles;
mod rebuild;
mod route;
mod terrain;
pub(crate) mod walk;
use crate::{
    layout::World,
    project::Snapshot,
    sco::{Scene, Vec3},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
fn word(b: &mut Vec<u8>, n: usize) {
    b.extend((n as u32).to_le_bytes())
}
fn prefix(v: &Value, p: &str) -> bool {
    v["op"].as_str().is_some_and(|s| s.starts_with(p))
}
fn brush(v: &Value) -> bool {
    prefix(v, "terrain.") && v["op"] != "terrain.generate"
}
pub fn spatial(v: &Value) -> bool {
    ["terrain.", "navmesh.", "navigation."]
        .iter()
        .any(|p| prefix(v, p))
}
fn snapshot(s: &Snapshot, data: Vec<u8>) -> Result<Snapshot> {
    Ok(Snapshot {
        scene: Scene::parse(&data)?,
        name: s.name.clone(),
        path: s.path.clone(),
        revision: s.revision.clone(),
        data,
    })
}
pub fn prepare(world: &World, ops: &[Value], report: &mut Vec<Value>) -> Result<Option<Snapshot>> {
    if !ops.iter().any(brush) {
        return Ok(None);
    }
    let bytes = terrain::apply(world, ops, report)?;
    Ok(Some(snapshot(world.src, bytes)?))
}
pub fn finish(world: &World, plan: &mut crate::edit::Plan) -> Result<()> {
    let ops = &plan.request.ops;
    if ops.iter().any(|v| prefix(v, "navmesh.")) {
        let s = snapshot(world.src, plan.bytes.clone())?;
        nav::apply(
            &world.with_source(&s),
            &mut plan.bytes,
            ops,
            &mut plan.spatial,
        )?;
    }
    if ops.iter().any(|v| prefix(v, "navigation.")) {
        let s = Scene::parse(&plan.bytes)?;
        for v in ops.iter().filter(|v| prefix(v, "navigation.")) {
            plan.spatial.push(route::validate(&s, v, Some(world))?);
        }
    }
    Ok(())
}
#[derive(clap::Args)]
pub struct Query {
    #[arg(required_unless_present = "tab", conflicts_with = "tab")]
    scene: Option<String>,
    #[arg(long)]
    tab: Option<String>,
    #[arg(long)]
    full: bool,
    #[arg(long)]
    collision: bool,
    #[arg(long)]
    terrain: bool,
    #[arg(long)]
    from_entry: Option<i32>,
    #[arg(long, value_delimiter = ',')]
    to_entries: Option<Vec<i32>>,
    #[arg(long, default_value = "infantry")]
    agent: String,
}
pub fn query(cli: &crate::Cli, q: &Query) -> Result<Value> {
    let (p, s, level, version, game) = if let Some(id) = &q.tab {
        let book = crate::draft::read()?;
        let t = book.tab(id)?;
        let (p, s, _) = t.resolved()?;
        (p, s, t.level, Some(t.version), t.game.clone())
    } else {
        let p = crate::Project::open(&cli.module, cli.game.as_deref())?;
        let s = p.load(q.scene.as_deref().context("需要场景名")?)?;
        (p, s, cli.water_level, None, cli.game.clone())
    };
    let scene = &s.scene;
    let land = crate::terrain::Landscape::read(&p.sites[&s.name], &s, level);
    let model = q
        .collision
        .then(|| World::read(&p, &s, game.as_deref(), level, true));
    let routes = route::validate(
        scene,
        &json!({"op":"navigation.validate","collision":q.collision,"agent":q.agent,"from_entry":q.from_entry,"to_entries":q.to_entries}),
        model.as_ref(),
    )?;
    let mut out = json!({"scene":s.name,"revision":s.revision,"version":version,"surface":land.summary(),"navigation":routes,
 "vertex_count":scene.vertices.len(),"face_count":scene.faces.len(),"edge_count":scene.edges.len(),"materials":crate::terrain::KINDS});
    if q.full {
        out["mesh"] = json!({"vertices":scene.vertices,"edges":scene.edges,"faces":scene.faces,"face_edges":scene.face_edges,"tags":scene.tags});
    }
    if q.terrain {
        let t = land.mesh.context("地形不可用")?;
        out["heights"] = json!(t.z);
    }
    Ok(out)
}
