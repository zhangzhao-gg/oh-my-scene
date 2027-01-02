/*
 * [INPUT]: agent/SKILL.md、只读资源索引、MOD 路径、CLI 参数、JSON 请求或请求文件
 * [OUTPUT]: 地形生成、版本检查与确认更新、创建克隆、网格读写、含植被表来源和仅预览标志的场景检查、地表与模型多层查询、变更计划、确认写入、桌面窗口、PNG 截图、截图位置、标签、草稿与通用 Agent 说明
 * [POS]: 独立场景工具入口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod assets;
#[cfg(feature = "desktop")]
mod desktop;
mod draft;
mod edit;
mod layout;
mod mesh;
mod preview;
mod project;
mod sco;
mod session;
mod store;
mod terrain;
mod update;
mod verification;

use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use project::Project;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const SKILL: &str = include_str!("../agent/SKILL.md");

fn prompt() -> String {
    let skill = SKILL.replace("\r\n", "\n");
    skill
        .split_once("\n---\n")
        .map_or(skill.as_str(), |(_, body)| body)
        .trim()
        .to_owned()
}

#[derive(Parser)]
#[command(version, about = "oh-my-scene · 场景查询、只读预览与受控编辑")]
struct Cli {
    #[arg(long, global = true, default_value = ".")]
    module: PathBuf,
    #[arg(long, global = true)]
    game: Option<PathBuf>,
    /// 覆盖生成河面的估算水位 Z，单位米，不修改场景表
    #[arg(long, global = true, allow_negative_numbers = true, value_parser = water_level)]
    water_level: Option<f32>,
    #[command(subcommand)]
    cmd: Command,
}
#[derive(Subcommand)]
enum Command {
    /// 只读生成、解码或预览地形，省略场景时使用空白地图
    Terrain(terrain::environment::Query),
    /// 不打开 MOD，检查版本或安装用户确认过的更新
    #[command(subcommand)]
    Update(crate::update::Update),
    /// 创建空 v4 SCO 或克隆已有场景，不覆盖，不修改场景声明
    Create {
        scene: String,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        apply: Option<String>,
    },
    /// 读取原场景或草稿的寻路网格、地形与入口连通性
    Mesh(mesh::Query),
    /// 读取所有标签和草稿，包括已关闭的草稿
    Tabs,
    /// 按固定 ID 操作独立草稿
    Draft {
        #[command(subcommand)]
        action: draft::cli::Action,
    },
    /// 打开桌面应用并选择场景
    Browse,
    /// 读取最近激活的桌面窗口，不需要指定 MOD
    Current {
        /// 包含窗口内实际显示的全部记录
        #[arg(long)]
        objects: bool,
        /// 列出全部活动窗口
        #[arg(long)]
        all: bool,
    },
    /// 读取原始定位截图中的场景、选点和镜头，不需要 MOD
    Locate { image: PathBuf },
    /// 输出 Agent 调用说明
    Skill,
    /// 查找场景，包含未注册文件及无 SCO 的条目
    List { query: Option<String> },
    /// 查询可用道具及植被变体
    Catalog { query: Option<String> },
    /// 按记录号、种类或 XY 半径查询
    Inspect(Filter),
    /// 查询地面高度、坡度、估算水深及所有寻路面，支持 --points 批量采样
    Probe {
        scene: String,
        #[arg(allow_negative_numbers = true)]
        x: Option<f32>,
        #[arg(allow_negative_numbers = true)]
        y: Option<f32>,
        #[arg(long,conflicts_with_all=["x","y"])]
        points: Option<String>,
        /// 额外采样指定模型的每层三角面，传对象记录号或 interior
        #[arg(long)]
        model: Option<layout::Model>,
    },
    /// 解析并检查全部本地 SCO
    Check {
        /// 统计地形码适用性，实际重建所有固定室外地形
        #[arg(long)]
        terrain: bool,
    },
    /// 变更计划，--apply TOKEN 才写入
    Edit {
        scene: String,
        #[arg(long)]
        request: String,
        #[arg(long)]
        apply: Option<String>,
        /// 规划时同时生成只读验收快照
        #[arg(long, conflicts_with = "apply")]
        out: Option<PathBuf>,
        /// 保存新标签并打开桌面查看，不写入场景
        #[arg(long, conflicts_with = "apply")]
        open: bool,
    },
    /// 预览撤销，--apply TOKEN 才恢复
    Undo {
        scene: String,
        #[arg(long)]
        apply: Option<String>,
    },
    /// 打开桌面场景。--out 可单独导出 PNG 或离线 HTML
    View {
        scene: String,
        #[arg(long)]
        request: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        open: bool,
        #[arg(long)]
        map_only: bool,
        /// 初始镜头对准当前快照中的记录号
        #[arg(long)]
        focus: Option<usize>,
    },
}
#[derive(Args, Clone)]
pub(crate) struct Filter {
    scene: String,
    #[arg(long)]
    kind: Option<String>,
    #[arg(long)]
    query: Option<String>,
    /// 只列出编号过期、重名或找不到定义的对象
    #[arg(long)]
    conflicts: bool,
    #[arg(long)]
    id: Option<usize>,
    #[arg(long)]
    number: Option<i32>,
    #[arg(long,num_args=3,allow_negative_numbers=true,value_names=["X","Y","RADIUS"])]
    near: Option<Vec<f32>>,
    #[arg(long, default_value_t = 0)]
    offset: usize,
    #[arg(long, default_value_t = 100)]
    limit: usize,
}
fn matches(q: &Option<String>, text: &str) -> bool {
    q.as_ref()
        .is_none_or(|s| text.to_lowercase().contains(&s.to_lowercase()))
}
fn water_level(s: &str) -> std::result::Result<f32, String> {
    s.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= 100000.)
        .ok_or("水位越界".into())
}
fn inspect(p: &Project, f: Filter, level: Option<f32>) -> Result<Value> {
    let src = p.load(&f.scene)?;
    inspect_source(p, &src, &f, level)
}
fn inspect_source(
    p: &Project,
    src: &project::Snapshot,
    f: &Filter,
    level: Option<f32>,
) -> Result<Value> {
    let s = &src.scene;
    if let Some(v) = &f.near {
        ensure!(
            v.iter().all(|a| a.is_finite()) && v[2] >= 0.,
            "无效半径或坐标"
        )
    }
    let mut counts = std::collections::BTreeMap::new();
    let mut conflicts = 0;
    let mut bindings = std::collections::BTreeMap::new();
    let mut rows = vec![];
    let mut total = 0;
    for (id, o) in s.objects.iter().enumerate() {
        *counts.entry(o.kind).or_insert(0usize) += 1;
        let status = p.binding(o);
        *bindings.entry(status).or_insert(0usize) += 1;
        let conflict = !matches!(status, "exact" | "other");
        conflicts += usize::from(conflict);
        let near = f
            .near
            .as_ref()
            .is_none_or(|v| (o.position[0] - v[0]).hypot(o.position[1] - v[1]) <= v[2]);
        if !near
            || (f.conflicts && !conflict)
            || !matches(&f.query, &o.name)
            || f.kind.as_ref().is_some_and(|k| k != o.kind)
            || f.id.is_some_and(|i| i != id)
            || f.number.is_some_and(|i| i != o.number)
        {
            continue;
        }
        total += 1;
        if total <= f.offset || rows.len() >= f.limit {
            continue;
        }
        let mut value = json!(o);
        value["id"] = json!(id);
        value["conflict"] = json!(conflict);
        value["binding"] = json!(status);
        if let Some(def) = p.definition(o.kind, &o.name) {
            value["definition"] = json!(def)
        }
        rows.push(value)
    }
    Ok(
        json!({"scene":src.name,"title":p.title(&src.name),"revision":src.revision,"version":s.version,"counts":counts,"conflicts":conflicts,
        "site":p.sites[&src.name],"flora_source":p.flora_source,"flora_issue":p.flora_issue,"bindings":bindings,"terrain":s.terrain.as_ref().map(|g|g.size),
        "surface":terrain::Landscape::read(&p.sites[&src.name],src,level).summary(),
        "nav_faces":s.faces.len(),"matches":total,"objects":rows}),
    )
}
fn check(p: &Project, full: bool, level: Option<f32>) -> Value {
    let mut kinds = std::collections::BTreeMap::new();
    let (mut ready, mut wet, mut preview_only) = (0, 0, 0);
    let mut issues = vec![];
    let mut objects = 0;
    let mut ok = 0;
    let mut errors = vec![];
    for (name, site) in &p.sites {
        if site.path.is_none() {
            continue;
        }
        match p.load(name) {
            Ok(src) => {
                ok += 1;
                objects += src.scene.objects.len();
                if full {
                    let kind = terrain::Source::of(site);
                    *kinds.entry(kind).or_insert(0) += 1;
                    if kind != terrain::Source::Fixed {
                        continue;
                    }
                    let land = terrain::Landscape::read(site, &src, level);
                    if let Some(t) = land.mesh {
                        ready += 1;
                        wet += usize::from(t.z.iter().any(|&v| v < t.plane));
                    } else {
                        let visible = land.preview_only();
                        preview_only += usize::from(visible);
                        issues.push(
                            json!({"scene":name,"reason":land.reason,"preview_only":visible}),
                        );
                    }
                }
            }
            Err(e) => errors.push(json!({"scene":name,"error":format!("{e:#}")})),
        }
    }
    let mut out = json!({"parsed":ok,"objects":objects,"errors":errors});
    if full {
        out["surface"] = json!({"sources":kinds,"available":ready,"preview_only":preview_only,"with_water":wet,"issues":issues});
    }
    out
}
fn request_text(input: &str) -> Result<String> {
    if let Some(path) = input.strip_prefix('@') {
        project::regular(std::path::Path::new(path))?;
        return Ok(fs::read_to_string(path)?);
    }
    Ok(input.into())
}
fn probe(
    world: &layout::World,
    xy: Option<(f32, f32)>,
    points: Option<String>,
    model: Option<layout::Model>,
) -> Result<Value> {
    let (land, s) = (&world.land, world.src);
    let positions: Vec<[f32; 2]> = match (&points, xy) {
        (Some(text), _) => {
            serde_json::from_str(&request_text(text)?).context("需要 [[x,y],...]")?
        }
        (None, Some((x, y))) => vec![[x, y]],
        _ => anyhow::bail!("请提供 X Y 或 --points"),
    };
    ensure!(
        (1..=4096).contains(&positions.len()) && positions.iter().flatten().all(|v| v.is_finite()),
        "需要 1 至 4096 个有限坐标"
    );
    let mut results = positions.into_iter().map(|xy| -> Result<Value> {
        let mut point = json!(land.sample(&s.scene, xy));
        if let Some(model) = model {
            point["model_hits"] = json!(world.model_hits(model, xy)?);
        }
        Ok(point)
    });
    let mut out = if points.is_some() {
        json!({"points":results.collect::<Result<Vec<_>>>()?})
    } else {
        results.next().context("缺少 XY")??
    };
    if let Some(model) = model {
        out["model"] = json!(model);
    }
    out["surface"] = land.summary();
    out["scene"] = json!(s.name);
    out["revision"] = json!(s.revision);
    Ok(out)
}
fn plan(world: &layout::World, input: &str) -> Result<edit::Plan> {
    let text = request_text(input)?;
    edit::plan(
        world,
        serde_json::from_str(&text).context("请求 JSON 无效")?,
    )
}
fn list(p: &Project, query: &Option<String>) -> Value {
    let mut rows = vec![];
    for (id, site) in &p.sites {
        let title = p.title(id);
        if matches(query, id) || matches(query, &title) {
            rows.push(
                json!({"scene":id,"title":title,"declared":site.declared,"file":site.path.is_some(),
                "flags":site.flags,"interior":site.interior}),
            );
        }
    }
    Value::Array(rows)
}
fn catalog(p: &Project, query: &Option<String>) -> Value {
    let items = p
        .defs
        .iter()
        .filter(|d| matches(query, &d.name) || d.meshes.iter().any(|m| matches(query, m)));
    json!(items.collect::<Vec<_>>())
}
fn run(cli: Cli) -> Result<Value> {
    if let Command::Update(command) = &cli.cmd {
        return update::run(command);
    }
    if let Command::Terrain(ref q) = cli.cmd {
        return terrain::environment::run(&cli, q);
    }
    if let Command::Mesh(ref q) = cli.cmd {
        return mesh::query(&cli, q);
    }
    if let Command::Draft { action } = &cli.cmd {
        return draft::cli::run(&cli, action);
    }
    if matches!(cli.cmd, Command::Tabs) {
        return Ok(draft::read()?.index());
    }
    if let Command::Current { objects, all } = cli.cmd {
        return session::current(objects, all);
    }
    if let Command::Locate { image } = &cli.cmd {
        return preview::locate(image);
    }
    let p = Project::open(&cli.module, cli.game.as_deref())?;
    match cli.cmd {
        Command::Create { scene, from, apply } => {
            store::create(&p, &scene, from.as_deref(), apply.as_deref())
        }
        Command::List { query } => Ok(list(&p, &query)),
        Command::Catalog { query } => Ok(catalog(&p, &query)),
        Command::Inspect(f) => inspect(&p, f, cli.water_level),
        Command::Probe {
            scene,
            x,
            y,
            points,
            model,
        } => {
            let s = p.load(&scene)?;
            let world = layout::World::read(
                &p,
                &s,
                cli.game.as_deref(),
                cli.water_level,
                model.is_some(),
            );
            probe(&world, x.zip(y), points, model)
        }
        Command::Check { terrain } => Ok(check(&p, terrain, cli.water_level)),
        Command::Edit {
            scene,
            request,
            apply,
            out,
            open,
        } => {
            let s = p.load(&scene)?;
            let world = layout::World::read(&p, &s, cli.game.as_deref(), cli.water_level, true);
            let plan = plan(&world, &request)?;
            let mut result = store::save(&p, &s, &plan, apply.as_deref())?;
            if open || out.is_some() {
                result["preview"] =
                    preview::render(&world, Some(&plan), out.as_deref(), open, false, None, None)?;
            }
            result["changes"] = Value::Array(plan.changes);
            result["warnings"] = json!(plan.warnings);
            result["review"] = json!(plan.review);
            result["spatial"] = json!(plan.spatial);
            result["surface"] = if plan.spatial.iter().any(|v| {
                v["op"]
                    .as_str()
                    .is_some_and(|op| op.starts_with("terrain."))
            }) {
                terrain::Landscape::for_scene(
                    plan.site.as_ref().unwrap_or(&p.sites[&s.name]),
                    &sco::Scene::parse(&plan.bytes)?,
                    cli.water_level,
                )
                .summary()
            } else {
                world.land.summary()
            };
            Ok(result)
        }
        Command::Undo { scene, apply } => {
            let s = p.load(&scene)?;
            store::undo(&p, &s, apply.as_deref())
        }
        Command::View {
            scene,
            request,
            out,
            open,
            map_only,
            focus,
        } => {
            let s = p.load(&scene)?;
            let world = layout::World::read(
                &p,
                &s,
                cli.game.as_deref(),
                cli.water_level,
                !map_only || request.is_some(),
            );
            let pending = request.as_deref().map(|r| plan(&world, r)).transpose()?;
            preview::render(
                &world,
                pending.as_ref(),
                out.as_deref(),
                open || out.is_none(),
                map_only,
                focus,
                None,
            )
        }
        Command::Terrain(_)
        | Command::Mesh(_)
        | Command::Tabs
        | Command::Draft { .. }
        | Command::Update(_)
        | Command::Skill
        | Command::Browse
        | Command::Current { .. }
        | Command::Locate { .. } => {
            unreachable!()
        }
    }
}
fn main() {
    #[cfg(feature = "desktop")]
    if let Some(start) = desktop::startup() {
        if let Err(e) = start {
            fail(e)
        }
        return;
    }
    let cli = Cli::parse();
    if matches!(cli.cmd, Command::Browse) {
        #[cfg(feature = "desktop")]
        if let Err(e) = desktop::browse(cli.module, cli.game, cli.water_level) {
            fail(e)
        }
        #[cfg(not(feature = "desktop"))]
        fail(anyhow::anyhow!("当前构建未包含桌面窗口"));
        #[cfg(feature = "desktop")]
        return;
    }
    if matches!(cli.cmd, Command::Skill) {
        print!("{SKILL}");
        return;
    }
    match run(cli) {
        Ok(v) => println!("{v}"),
        Err(e) => fail(e),
    }
}
fn fail(e: anyhow::Error) -> ! {
    eprintln!("{}", json!({"error":format!("{e:#}")}));
    std::process::exit(1)
}
