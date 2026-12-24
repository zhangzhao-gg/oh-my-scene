/*
 * [INPUT]: 用户工作目录、带版本号的同场景多份请求
 * [OUTPUT]: 原子工作簿、稳定标签 ID、按内容保存的历史请求
 * [POS]: 所有 Agent 和桌面之间唯一的草稿状态
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
mod actions;
pub mod cli;
use crate::{
    project::{hash, regular},
    store,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: String,
    pub name: String,
    pub scene: String,
    pub title: String,
    pub module: PathBuf,
    pub game: Option<PathBuf>,
    pub level: Option<f32>,
    pub version: u64,
    pub open: bool,
    pub dirty: bool,
    pub updated: u64,
    pub focus: Option<usize>,
    pub map_only: bool,
    pub history: Vec<Version>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Version {
    pub version: u64,
    pub time: u64,
    pub key: Option<String>,
    pub note: String,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Book {
    pub sequence: u64,
    pub active: Option<String>,
    pub tabs: Vec<Tab>,
}
pub fn base() -> Result<PathBuf> {
    let dir = match env::var_os("OH_MY_SCENE_HOME") {
        Some(path) => PathBuf::from(path),
        None => env::home_dir()
            .context("无法找到用户目录")?
            .join(".local/share/oh-my-scene/workbench"),
    };
    fs::create_dir_all(&dir)?;
    ensure!(dir.symlink_metadata()?.is_dir(), "工作目录不能是链接");
    Ok(dir)
}
pub fn lock(name: &str) -> Result<fs::File> {
    let path = base()?.join(name);
    let file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    Ok(file)
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn load(path: &Path) -> Result<Book> {
    if !path.try_exists()? {
        return Ok(Book::default());
    }
    regular(path)?;
    serde_json::from_slice(&fs::read(path)?).context("工作簿异常，保留原文件")
}
pub fn read() -> Result<Book> {
    load(&base()?.join("tabs.json"))
}
fn update<T>(f: impl FnOnce(&mut Book) -> Result<T>) -> Result<T> {
    let guard = lock("tabs.lock")?;
    guard.lock()?;
    let path = base()?.join("tabs.json");
    let mut book = load(&path)?;
    let result = f(&mut book)?;
    book.sequence += 1;
    let bytes = serde_json::to_vec(&book)?;
    ensure!(bytes.len() <= 64 * 1024 * 1024, "工作簿过大");
    store::temp(&path, &bytes)?.persist(path)?;
    Ok(result)
}
impl Book {
    pub fn tab(&self, id: &str) -> Result<&Tab> {
        self.tabs
            .iter()
            .find(|t| t.id == id)
            .context("标签不存在，请重新查询 tabs")
    }
    pub fn index(&self) -> Value {
        let rows: Vec<_> = self.tabs.iter().map(Tab::info).collect();
        json!({"sequence":self.sequence,"active":self.active,"tabs":rows})
    }
    pub fn select(&mut self, id: Option<&str>) -> Result<()> {
        if let Some(id) = id {
            self.tabs
                .iter_mut()
                .find(|t| t.id == id)
                .context("标签不存在")?
                .open = true;
        }
        self.active = id.map(String::from);
        Ok(())
    }
}
fn snapshot(input: &Value) -> Result<String> {
    let bytes = serde_json::to_vec(input)?;
    ensure!(bytes.len() <= 16 * 1024 * 1024, "草稿请求过大");
    let key = hash(&[&bytes]);
    let path = base()?.join(format!("{key}.json"));
    if !path.try_exists()? {
        store::temp(&path, &bytes)?.persist_noclobber(path)?;
    }
    Ok(key)
}
impl Tab {
    pub fn info(&self) -> Value {
        json!({"id":self.id,"name":self.name,"scene":self.scene,"title":self.title,
          "module":self.module,"game":self.game,"level":self.level,"updated":self.updated,
          "last_apply":self.history.iter().rev().find(|v|v.note=="已应用").map(|v|v.version),"version":self.version,"dirty":self.dirty,"open":self.open})
    }
    fn push(&mut self, key: Option<String>, note: &str) {
        self.version += 1;
        self.updated = now();
        self.dirty = key.is_some();
        self.history.push(Version {
            version: self.version,
            time: self.updated,
            key,
            note: note.into(),
        });
    }
    pub fn request(&self, version: Option<u64>) -> Result<Option<Value>> {
        let item = self
            .history
            .iter()
            .find(|v| v.version == version.unwrap_or(self.version))
            .context("版本不存在")?;
        let Some(key) = &item.key else {
            return Ok(None);
        };
        ensure!(
            key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
            "草稿索引异常"
        );
        let path = base()?.join(format!("{key}.json"));
        regular(&path)?;
        let bytes = fs::read(path)?;
        ensure!(hash(&[&bytes]) == *key, "草稿内容异常");
        Ok(Some(serde_json::from_slice(&bytes)?))
    }
}

pub use actions::{Source, activate, close};
pub fn wake() -> Result<()> {
    #[cfg(feature = "desktop")]
    {
        crate::desktop::wake()
    }
    #[cfg(not(feature = "desktop"))]
    {
        anyhow::bail!("请使用桌面构建打开标签")
    }
}
