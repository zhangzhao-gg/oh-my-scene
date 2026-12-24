/*
 * [INPUT]: 窗口显示的场景记录、所属 MOD、系统文件锁
 * [OUTPUT]: 可隔离的只读 current 查询，按窗口最近激活时间排序
 * [POS]: 桌面与 CLI 共用的本机状态，不打开网络端口或写入 MOD
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(any(feature = "desktop", test))]
use tempfile::NamedTempFile;

fn directory() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("OH_MY_SCENE_HOME") {
        return Ok(PathBuf::from(path).join("windows"));
    }
    Ok(std::env::home_dir()
        .context("无法获取用户目录")?
        .join(".cache/oh-my-scene/windows"))
}

#[cfg(any(feature = "desktop", test))]
fn publish(dir: &Path, data: &Value) -> Result<NamedTempFile> {
    fs::create_dir_all(dir)?;
    ensure!(dir.symlink_metadata()?.is_dir(), "窗口缓存路径无效");
    let mut file = tempfile::Builder::new().prefix("scene-").tempfile_in(dir)?;
    serde_json::to_writer(&mut file, data)?;
    file.as_file().lock_shared()?;
    Ok(file)
}

#[cfg(feature = "desktop")]
#[derive(Default)]
pub struct Window(std::sync::Mutex<Option<NamedTempFile>>);

#[cfg(feature = "desktop")]
impl Window {
    pub fn update(&self, data: Option<Value>) -> Result<()> {
        let mut window = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("窗口状态不可用"))?;
        *window = data.map(|v| publish(&directory()?, &v)).transpose()?;
        Ok(())
    }

    pub fn focus(&self) {
        if let Ok(guard) = self.0.lock()
            && let Some(file) = guard.as_ref()
        {
            let _ = file.as_file().set_modified(std::time::SystemTime::now());
        }
    }
}

// ---- 存活的窗口持有共享锁。能取得独占锁的文件尚未就绪或已过期。 ----
fn read_window(path: &Path, objects: bool) -> Result<Option<(std::time::SystemTime, Value)>> {
    if !path.symlink_metadata()?.is_file() {
        return Ok(None);
    }
    let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    match file.try_lock() {
        Ok(()) => return Ok(None),
        Err(fs::TryLockError::WouldBlock) => (),
        Err(e) => return Err(e.into()),
    }
    let meta = file.metadata()?;
    ensure!(meta.len() <= 64 * 1024 * 1024, "场景摘要过大");
    let mut data: Value = serde_json::from_reader(std::io::BufReader::new(&file))?;
    if !objects && let Some(fields) = data.as_object_mut() {
        fields.remove("objects");
    }
    Ok(Some((meta.modified()?, data)))
}

fn list(dir: &Path, objects: bool) -> Result<Vec<Value>> {
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }
    ensure!(dir.symlink_metadata()?.is_dir(), "窗口缓存路径无效");
    let mut active = vec![];
    for entry in fs::read_dir(dir)? {
        let item = entry?;
        if !item.file_name().to_string_lossy().starts_with("scene-") {
            continue;
        }
        // 切换场景会移除被替换的文件，允许目录快照落后一帧。
        let path = item.path();
        match read_window(&path, objects) {
            Ok(Some(row)) => active.push(row),
            Ok(None) => (),
            Err(_) if !path.try_exists()? => (),
            Err(e) => return Err(e),
        }
    }
    active.sort_by_key(|v| std::cmp::Reverse(v.0));
    Ok(active.into_iter().map(|(_, data)| data).collect())
}

pub fn current(objects: bool, all: bool) -> Result<Value> {
    let windows = list(&directory()?, objects)?;
    if all {
        return Ok(Value::Array(windows));
    }
    Ok(json!({"current":windows.first(),"windows":windows.len()}))
}

#[cfg(test)]
#[test]
fn follows_windows_and_ignores_stale_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let a = publish(dir.path(), &json!({"scene":"a","objects":[{"id":0}]}))?;
    a.as_file()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1))?;
    let b = publish(dir.path(), &json!({"scene":"b","pending":true}))?;
    fs::write(dir.path().join("scene-stale"), "broken")?;
    assert_eq!(
        list(dir.path(), false)?,
        vec![json!({"scene":"b","pending":true}), json!({"scene":"a"})]
    );
    drop(b);
    assert_eq!(list(dir.path(), true)?[0]["objects"][0]["id"], 0);
    drop(a);
    assert!(list(dir.path(), false)?.is_empty());
    Ok(())
}
