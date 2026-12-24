/*
 * [INPUT]: MOD 路径、CLI 参数、JSON 请求或请求文件
 * [OUTPUT]: JSON 查询、变更计划、写入结果或只读查看器
 * [POS]: 独立场景工具入口
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod edit;
mod preview;
mod project;
mod sco;
mod store;

use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use project::{Project, Snapshot};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

#[derive(Parser)]
#[command(version, about = "Warband Scene Agent · 场景查询、只读预览与受控编辑")]
struct Cli {
    #[arg(long, global = true, default_value = ".")]
    module: PathBuf,
    #[arg(long, global = true)]
    game: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Command,
}
#[derive(Subcommand)]
enum Command {
    /// 输出 Agent 调用说明
    Skill,
    /// 查找场景，包含未注册文件及无 SCO 的条目
    List { query: Option<String> },
    /// 查询可用道具及植被变体
    Catalog { query: Option<String> },
    /// 按记录号、种类或 XY 半径查询
    Inspect(Filter),
    /// 查询指定 XY 的所有寻路面高度，非地形高度
    Probe {
        scene: String,
        #[arg(allow_negative_numbers = true)]
        x: f32,
        #[arg(allow_negative_numbers = true)]
        y: f32,
    },
    /// 解析并检查全部本地 SCO
    Check,
    /// 变更计划，--apply TOKEN 才写入
    Edit {
        scene: String,
        #[arg(long)]
        request: String,
        #[arg(long)]
        apply: Option<String>,
    },
    /// 预览撤销，--apply TOKEN 才恢复
    Undo {
        scene: String,
        #[arg(long)]
        apply: Option<String>,
    },
    /// 导出本机只读 HTML，可预览未写入请求
    View {
        scene: String,
        #[arg(long)]
        request: Option<String>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        open: bool,
        #[arg(long)]
        map_only: bool,
    },
}
#[derive(Args)]
struct Filter {
    scene: String,
    #[arg(long)]
    kind: Option<String>,
    #[arg(long)]
    query: Option<String>,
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
fn inspect(p: &Project, f: Filter) -> Result<Value> {
    let src = p.load(&f.scene)?;
    let s = &src.scene;
    if let Some(v) = &f.near {
        ensure!(
            v.iter().all(|a| a.is_finite()) && v[2] >= 0.,
            "无效半径或坐标"
        )
    }
    let mut counts = std::collections::BTreeMap::new();
    let mut conflicts = 0;
    let mut rows = vec![];
    let mut total = 0;
    for (id, o) in s.objects.iter().enumerate() {
        *counts.entry(o.kind).or_insert(0usize) += 1;
        let conflict = p.conflict(o);
        conflicts += usize::from(conflict);
        let near = f
            .near
            .as_ref()
            .is_none_or(|v| (o.position[0] - v[0]).hypot(o.position[1] - v[1]) <= v[2]);
        if !near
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
        if let Some(def) = p.definition(o.kind, &o.name) {
            value["definition"] = json!(def)
        }
        rows.push(value)
    }
    Ok(
        json!({"scene":src.name,"revision":src.revision,"version":s.version,"counts":counts,"conflicts":conflicts,
        "site":p.sites[&src.name],"terrain":s.terrain,"nav_faces":s.faces.len(),"matches":total,"objects":rows}),
    )
}
fn check(p: &Project) -> Value {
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
            }
            Err(e) => errors.push(json!({"scene":name,"error":format!("{e:#}")})),
        }
    }
    json!({"parsed":ok,"objects":objects,"errors":errors})
}
fn plan(p: &Project, s: &Snapshot, input: &str) -> Result<edit::Plan> {
    let text = if let Some(path) = input.strip_prefix('@') {
        fs::read_to_string(path)?
    } else {
        input.into()
    };
    edit::plan(p, s, serde_json::from_str(&text).context("请求 JSON 无效")?)
}
fn list(p: &Project, query: &Option<String>) -> Value {
    let mut rows = vec![];
    for (id, site) in &p.sites {
        if matches(query, id) {
            rows.push(
                json!({"scene":id,"declared":site.declared,"file":site.path.is_some(),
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
    let p = Project::open(&cli.module)?;
    match cli.cmd {
        Command::List { query } => Ok(list(&p, &query)),
        Command::Catalog { query } => Ok(catalog(&p, &query)),
        Command::Inspect(f) => inspect(&p, f),
        Command::Probe { scene, x, y } => {
            ensure!(x.is_finite() && y.is_finite(), "坐标无效");
            let s = p.load(&scene)?;
            Ok(json!({"nav_face_z":s.scene.heights(x,y),"revision":s.revision}))
        }
        Command::Check => Ok(check(&p)),
        Command::Edit {
            scene,
            request,
            apply,
        } => {
            let s = p.load(&scene)?;
            let plan = plan(&p, &s, &request)?;
            let mut result = store::transaction(&p, &s, &plan.bytes, false, apply.as_deref())?;
            result["changes"] = Value::Array(plan.changes);
            result["warnings"] = json!(plan.warnings);
            Ok(result)
        }
        Command::Undo { scene, apply } => {
            let s = p.load(&scene)?;
            store::transaction(&p, &s, &store::previous(&p, &s)?, true, apply.as_deref())
        }
        Command::View {
            scene,
            request,
            out,
            open,
            map_only,
        } => {
            let s = p.load(&scene)?;
            let pending = request.as_deref().map(|r| plan(&p, &s, r)).transpose()?;
            preview::render(
                &p,
                &s,
                pending.as_ref(),
                cli.game.as_deref(),
                &out,
                open,
                map_only,
            )
        }
        Command::Skill => unreachable!(),
    }
}
fn main() {
    let cli = Cli::parse();
    if matches!(cli.cmd, Command::Skill) {
        print!("{}", include_str!("../SKILL.md"));
        return;
    }
    match run(cli) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{}", json!({"error":format!("{e:#}")}));
            std::process::exit(1)
        }
    }
}
