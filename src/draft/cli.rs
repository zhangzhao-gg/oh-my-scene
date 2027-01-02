/*
 * [INPUT]: 命令行子命令和本体目录、稳定标签和版本
 * [OUTPUT]: 隔离草稿、内容身份、只读静态验收与失效报告、查询和显式应用
 * [POS]: 外部 Agent 的草稿入口，保存不抢焦点
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use crate::{Cli, layout::World, project::Project};
#[derive(clap::Subcommand)]
pub enum Action {
    /// 创建独立标签，默认不抢焦点
    New {
        scene: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        open: bool,
    },
    /// 只读检查完整路线和建筑约束，可复核旧报告是否失效
    Verify {
        id: String,
        #[arg(long)]
        checks: String,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        against: Option<PathBuf>,
    },
    /// 按草稿 ID 读取最终对象，参数与 inspect 相同
    Inspect(crate::Filter),
    /// 在草稿中取点，--model 使用草稿中显示的编号
    Probe {
        id: String,
        #[arg(allow_negative_numbers = true)]
        x: Option<f32>,
        #[arg(allow_negative_numbers = true)]
        y: Option<f32>,
        #[arg(long,conflicts_with_all=["x","y"])]
        points: Option<String>,
        #[arg(long)]
        model: Option<crate::layout::Model>,
    },
    /// 查询原文件版本、草稿请求、历史和冲突
    Show {
        id: String,
        #[arg(long)]
        at: Option<u64>,
    },
    /// 保存完整请求，--append 按原场景编号追加操作
    Save {
        id: String,
        #[arg(long)]
        version: u64,
        #[arg(long)]
        request: String,
        #[arg(long)]
        append: bool,
    },
    /// 切到此标签
    Open { id: String },
    /// 关闭标签但保留草稿
    Close { id: String },
    /// 复制为独立草稿
    Fork {
        id: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// 恢复指定历史为新版本
    Restore {
        id: String,
        #[arg(long)]
        version: u64,
        #[arg(long)]
        at: u64,
    },
    /// 放弃当前草稿并保留历史
    Discard {
        id: String,
        #[arg(long)]
        version: u64,
    },
    /// 生成应用计划，确认后追加 --apply TOKEN
    Apply {
        id: String,
        #[arg(long)]
        version: u64,
        #[arg(long)]
        apply: Option<String>,
    },
    /// 不激活标签，导出当前方案
    Render {
        id: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        focus: Option<usize>,
    },
}
pub fn run(cli: &Cli, action: &Action) -> Result<Value> {
    use Action::*;
    let book = read()?;
    match action {
        New { scene, name, open } => {
            let p = Project::open(&cli.module, cli.game.as_deref())?;
            let s = p.load(scene)?;
            let tab = Source {
                project: &p,
                scene: &s,
                game: cli.game.as_deref(),
                level: cli.water_level,
            }
            .create(name.as_deref(), None, None, false, *open)?;
            if *open {
                super::wake()?
            }
            Ok(tab)
        }
        Verify {
            id,
            checks,
            out,
            against,
        } => crate::verification::run(book.tab(id)?, checks, against.as_deref(), out.as_deref()),
        Inspect(f) => {
            let t = book.tab(&f.scene)?;
            let (p, s, ids) = t.resolved()?;
            let mut info = crate::inspect_source(&p, &s, f, t.level)?;
            info["draft_version"] = json!(t.version);
            info["content_identity"] = json!(crate::verification::content(
                &p,
                &s,
                &s.data,
                &p.sites[&s.name],
                t.level
            )?);
            info["draft_identity"] = json!(crate::verification::draft(t)?);
            for o in info["objects"].as_array_mut().unwrap() {
                let i = o["id"].as_u64().unwrap() as usize;
                o["original_id"] = json!(ids[i]);
            }
            Ok(info)
        }
        Probe {
            id,
            x,
            y,
            points,
            model,
        } => {
            let t = book.tab(id)?;
            let (p, s, _) = t.resolved()?;
            let world = World::read(&p, &s, t.game.as_deref(), t.level, model.is_some());
            let mut info = crate::probe(&world, x.zip(*y), points.clone(), *model)?;
            info["draft_version"] = json!(t.version);
            info["content_identity"] = json!(crate::verification::content(
                &p,
                &s,
                &s.data,
                &p.sites[&s.name],
                t.level
            )?);
            info["draft_identity"] = json!(crate::verification::draft(t)?);
            Ok(info)
        }
        Show { id, at } => book.tab(id)?.show(*at),
        Save {
            id,
            version,
            request,
            append,
        } => book.tab(id)?.save(
            *version,
            serde_json::from_str(&crate::request_text(request)?)?,
            *append,
        ),
        Open { id } => {
            activate(Some(id))?;
            super::wake()?;
            Ok(read()?.index())
        }
        Close { id } => {
            close(id)?;
            Ok(read()?.index())
        }
        Fork { id, name } => {
            let tab = book.tab(id)?;
            tab.action(tab.version, "fork_background", name.as_deref(), None, None)
        }
        Restore { id, version, at } => {
            book.tab(id)?
                .action(*version, "restore", None, Some(*at), None)
        }
        Discard { id, version } => book.tab(id)?.action(*version, "discard", None, None, None),
        Apply { id, version, apply } => {
            book.tab(id)?
                .action(*version, "apply", None, None, apply.as_deref())
        }
        Render { id, out, focus } => {
            let t = book.tab(id)?;
            let (p, s) = t.load()?;
            let world = World::read(&p, &s, t.game.as_deref(), t.level, true);
            let plan = t.plan(&world, None)?;
            crate::preview::render(
                &world,
                plan.as_ref(),
                Some(out),
                false,
                t.map_only,
                *focus,
                Some(t),
            )
        }
    }
}
