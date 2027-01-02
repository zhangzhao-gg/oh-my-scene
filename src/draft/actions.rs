/*
 * [INPUT]: 标签 ID、期望版本、目标 MOD 与标签记录的本体目录、布置请求
 * [OUTPUT]: 绑定所选历史请求的内容和草稿身份、最终快照、地形码及应用校验
 * [POS]: 只在用户确认指定预览后走 store 事务
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use crate::{
    edit,
    layout::World,
    project::{Project, Snapshot},
};
use anyhow::bail;

pub struct Source<'a> {
    pub project: &'a Project,
    pub scene: &'a Snapshot,
    pub game: Option<&'a Path>,
    pub level: Option<f32>,
}
fn label(name: &str) -> Result<String> {
    let n = name.trim();
    ensure!(
        !n.is_empty() && n.chars().count() <= 80 && !n.contains(char::is_control),
        "名称须为 1 至 80 个字符"
    );
    Ok(n.into())
}
impl Source<'_> {
    pub fn create(
        &self,
        name: Option<&str>,
        request: Option<&Value>,
        focus: Option<usize>,
        map_only: bool,
        active: bool,
    ) -> Result<Value> {
        let title = self.project.title(&self.scene.name);
        let game = self.game.map(fs::canonicalize).transpose()?;
        update(|book| {
            let id = format!("{:x}-{:x}", now(), book.sequence);
            let n = book
                .tabs
                .iter()
                .filter(|t| t.module == self.project.root && t.scene == self.scene.name)
                .count();
            let default = if n == 0 {
                title.clone()
            } else {
                format!("{title} · {}", n + 1)
            };
            let mut tab = Tab {
                id: id.clone(),
                name: label(name.unwrap_or(&default))?,
                scene: self.scene.name.clone(),
                title,
                module: self.project.root.clone(),
                game,
                level: self.level,
                updated: 0,
                version: 0,
                dirty: false,
                open: true,
                history: vec![],
                focus,
                map_only,
            };
            tab.push(request.map(snapshot).transpose()?, "新建");
            let info = tab.info();
            book.tabs.push(tab);
            if active || book.active.is_none() {
                book.select(Some(&id))?;
            }
            Ok(info)
        })
    }
}
pub fn activate(id: Option<&str>) -> Result<()> {
    update(|book| book.select(id))
}
pub fn close(id: &str) -> Result<()> {
    update(|book| {
        book.tabs
            .iter_mut()
            .find(|t| t.id == id)
            .context("标签不存在")?
            .open = false;
        if book.active.as_deref() == Some(id) {
            book.active = book
                .tabs
                .iter()
                .rev()
                .find(|t| t.open)
                .map(|t| t.id.clone());
        }
        Ok(())
    })
}
impl Tab {
    pub fn guard(&self, version: u64) -> Result<()> {
        ensure!(
            version == self.version,
            "草稿已经更新，当前版本 {}，请先读取最新草稿",
            self.version
        );
        Ok(())
    }
    pub fn load(&self) -> Result<(Project, Snapshot)> {
        let p = Project::open(&self.module, self.game.as_deref())?;
        let s = p.load(&self.scene)?;
        Ok((p, s))
    }
    pub fn plan(&self, world: &World, version: Option<u64>) -> Result<Option<edit::Plan>> {
        self.request(version)?
            .map(|req| edit::plan(world, serde_json::from_value(req)?))
            .transpose()
    }
    pub fn resolved(&self) -> Result<(Project, Snapshot, Vec<Option<usize>>)> {
        let (mut p, mut s) = self.load()?;
        let world = World::read(&p, &s, self.game.as_deref(), self.level, self.dirty);
        let ids = if let Some(plan) = self.plan(&world, None)? {
            if let Some(site) = plan.site {
                p.sites.insert(s.name.clone(), site);
            }
            s.scene = crate::sco::Scene::parse(&plan.bytes)?;
            s.data = plan.bytes;
            plan.original_ids
        } else {
            (0..s.scene.objects.len()).map(Some).collect()
        };
        Ok((p, s, ids))
    }
    pub fn show(&self, version: Option<u64>) -> Result<Value> {
        let mut info = self.info();
        info["history"] = json!(self.history);
        info["request"] = json!(self.request(version)?);
        let (_, s) = self.load()?;
        info["revision"] = json!(s.revision);
        info["conflict"] =
            json!(!info["request"].is_null() && info["request"]["revision"] != s.revision);
        if !info["conflict"].as_bool().unwrap_or(true)
            && (version.is_none() || !info["request"].is_null())
        {
            let mut selected = self.clone();
            selected.version = version.unwrap_or(self.version);
            selected.dirty = !info["request"].is_null();
            let (p, s, _) = selected.resolved()?;
            info["content_identity"] = json!(crate::verification::content(
                &p,
                &s,
                &s.data,
                &p.sites[&s.name],
                self.level
            )?);
            info["draft_identity"] = json!(crate::verification::draft(&selected)?);
        }
        Ok(info)
    }
    pub fn save(&self, version: u64, mut request: Value, append: bool) -> Result<Value> {
        self.guard(version)?;
        let (p, s) = self.load()?;
        serde_json::from_value::<edit::Request>(request.clone())?;
        if append && let Some(mut prev) = self.request(None)? {
            ensure!(
                prev["revision"] == request["revision"],
                "追加操作的原场景版本不一致"
            );
            let ops = request
                .get_mut("ops")
                .and_then(Value::as_array_mut)
                .context("缺少 ops")?;
            prev["ops"]
                .as_array_mut()
                .context("草稿 ops 异常")?
                .append(ops);
            request = prev;
        }
        let world = World::read(&p, &s, self.game.as_deref(), self.level, true);
        let plan = edit::plan(&world, serde_json::from_value(request)?)?;
        let mut result = store::save(&p, &s, &plan, None)?;
        result.as_object_mut().unwrap().remove("token");
        let req = json!(plan.request);
        result["review"] = json!(plan.review);
        result["spatial"] = json!(plan.spatial);
        result["warnings"] = json!(plan.warnings);
        result["changes"] = json!(plan.changes);
        result["tab"] = update(|book| {
            let tab = book
                .tabs
                .iter_mut()
                .find(|t| t.id == self.id)
                .context("找不到标签")?;
            tab.guard(version)?;
            ensure!(p.load(&s.name)?.revision == s.revision, "原场景已改变");
            tab.push(Some(snapshot(&req)?), if append { "追加" } else { "保存" });
            tab.focus = None;
            Ok(tab.info())
        })?;
        Ok(result)
    }
    pub fn action(
        &self,
        version: u64,
        op: &str,
        name: Option<&str>,
        target: Option<u64>,
        token: Option<&str>,
    ) -> Result<Value> {
        self.guard(version)?;
        if matches!(op, "fork" | "fork_background") {
            let (p, s) = self.load()?;
            return Source {
                project: &p,
                scene: &s,
                game: self.game.as_deref(),
                level: self.level,
            }
            .create(
                name,
                self.request(target)?.as_ref(),
                None,
                self.map_only,
                op == "fork",
            );
        }
        if op == "apply" {
            return self.apply(version, token);
        }
        update(|book| {
            let tab = book
                .tabs
                .iter_mut()
                .find(|t| t.id == self.id)
                .context("找不到标签")?;
            tab.guard(version)?;
            match op {
                "rename" => tab.name = label(name.context("缺少名称")?)?,
                "discard" => tab.push(None, "已放弃"),
                "restore" => {
                    let key = tab
                        .history
                        .iter()
                        .find(|v| Some(v.version) == target)
                        .context("版本不存在")?
                        .key
                        .clone();
                    tab.push(key, "恢复历史");
                }
                _ => bail!("不支持的操作"),
            }
            tab.focus = None;
            Ok(tab.info())
        })
    }
    fn apply(&self, version: u64, confirmation: Option<&str>) -> Result<Value> {
        let (p, s) = self.load()?;
        let world = World::read(&p, &s, self.game.as_deref(), self.level, true);
        let plan = self.plan(&world, None)?.context("没有待应用的草稿")?;
        let mut dry = store::save(&p, &s, &plan, None)?;
        let token = hash(&[
            self.id.as_bytes(),
            &version.to_le_bytes(),
            dry["token"].as_str().context("缺少计划令牌")?.as_bytes(),
        ]);
        if let Some(confirmation) = confirmation {
            ensure!(confirmation == token, "方案不同于已预览的版本，请重新查看");
            return update(|book| {
                let tab = book
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == self.id)
                    .context("标签不存在")?;
                tab.guard(version)?;
                let result = store::save(&p, &s, &plan, dry["token"].as_str())?;
                tab.push(None, "已应用");
                tab.focus = None;
                Ok(result)
            });
        }
        dry["token"] = json!(token);
        dry["warnings"] = json!(plan.warnings);
        dry["review"] = json!(plan.review);
        dry["spatial"] = json!(plan.spatial);
        Ok(dry)
    }
    #[cfg(feature = "desktop")]
    pub fn preview(&self) -> Result<Value> {
        let (p, s) = self.load()?;
        let world = World::read(
            &p,
            &s,
            self.game.as_deref(),
            self.level,
            !self.map_only || self.dirty,
        );
        let conflict = self
            .request(None)?
            .is_some_and(|r| r["revision"] != s.revision);
        let plan = if conflict {
            None
        } else {
            self.plan(&world, None)?
        };
        let focus = self.focus.filter(|i| {
            *i < plan
                .as_ref()
                .map_or(s.scene.objects.len(), |v| v.original_ids.len())
        });
        let mut data = crate::preview::snapshot(&world, plan.as_ref(), self.map_only, focus)?;
        if let Some(plan) = plan {
            let dry = store::save(&p, &s, &plan, None)?;
            data["confirmation"] = json!(hash(&[
                self.id.as_bytes(),
                &self.version.to_le_bytes(),
                dry["token"].as_str().context("缺少计划令牌")?.as_bytes()
            ]));
            data["warnings"] = json!(plan.warnings);
        }
        data["conflict"] = json!(conflict);
        data["tab"] = self.info();
        data["draft_identity"] = json!(crate::verification::draft(self)?);
        Ok(data)
    }
}
