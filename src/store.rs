/*
 * [INPUT]: 新旧备份目录、只读快照、目标字节、可选的计划令牌
 * [OUTPUT]: 跨平台锁文件句柄、创建与克隆、差异摘要或原子替换后的状态与备份路径
 * [POS]: 唯一 SCO 写入口，撤销也需预览和确认
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::project::{Project, Snapshot, hash, regular};
use crate::sco::Scene;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

fn history(p: &Project) -> PathBuf {
    let current = p.root.join(".oh-my-scene");
    let legacy = p.root.join(".scene-agent");
    if !current.exists() && legacy.exists() {
        legacy
    } else {
        current
    }
}
fn backup_name(p: &Project, s: &Snapshot, data: &[u8]) -> PathBuf {
    history(p).join(format!("{}.backup", hash(&[s.name.as_bytes(), data])))
}
fn existing(dir: &Path) -> Result<()> {
    ensure!(dir.symlink_metadata()?.is_dir(), "备份目录不能是符号链接");
    Ok(())
}
pub fn previous(p: &Project, s: &Snapshot) -> Result<Vec<u8>> {
    existing(&history(p)).context("没有可用备份")?;
    let file = backup_name(p, s, &s.data);
    regular(&file).context("当前场景没有对应备份")?;
    let raw = fs::read(&file)?;
    let (header, data) = raw.split_at_checked(64).context("备份损坏")?;
    ensure!(
        header == hash(&[s.name.as_bytes(), &s.data, data]).as_bytes(),
        "备份校验失败"
    );
    Scene::parse(data)?;
    Ok(data.to_vec())
}

pub fn temp(path: &Path, data: &[u8]) -> Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(path.parent().context("缺少父目录")?)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    Ok(file)
}
// ---- Windows 无法锁定仅追加的句柄。打开时保留内容，锁随句柄释放。 ----
pub fn open_lock(path: &Path) -> Result<fs::File> {
    fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .with_context(|| format!("无法打开锁文件 {}", path.display()))
}

fn lock(p: &Project) -> Result<fs::File> {
    let dir = history(p);
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    existing(&dir)?;
    let file = dir.join("write.lock");
    if file.try_exists()? {
        regular(&file)?;
    }
    let f = open_lock(&file)?;
    match f.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => anyhow::bail!("另一个场景写入尚未完成"),
        Err(fs::TryLockError::Error(e)) => return Err(e).context("场景写入加锁失败"),
    }
    Ok(f)
}
fn commit(p: &Project, s: &Snapshot, data: &[u8], undo: bool) -> Result<PathBuf> {
    let _guard = lock(p)?;
    let current = Project::open(&p.root)?.load(&s.name)?;
    ensure!(
        current.path == s.path && current.revision == s.revision,
        "写入前场景或定义已改变"
    );
    let staging = temp(&s.path, data)?;
    staging
        .as_file()
        .set_permissions(s.path.metadata()?.permissions())?;
    let backup = backup_name(p, s, data);
    let mut saved = hash(&[s.name.as_bytes(), data, &s.data]).into_bytes();
    saved.extend(&s.data);
    let file = if undo {
        ensure!(previous(p, s)? == data, "撤销目标已变化");
        let copy = tempfile::Builder::new()
            .prefix("before-undo-")
            .suffix(".sco.bak")
            .tempfile_in(history(p))?;
        let (mut f, path) = copy.keep()?;
        f.write_all(&s.data)?;
        f.sync_all()?;
        path
    } else {
        if backup.try_exists()? {
            regular(&backup)?;
        }
        temp(&backup, &saved)?.persist(&backup)?;
        backup
    };
    let fresh = Project::open(&p.root)?.load(&s.name)?;
    ensure!(
        fresh.path == s.path && fresh.revision == s.revision,
        "写入前文件或定义已改变，取消"
    );
    staging.persist(&s.path)?;
    Ok(file)
}
// ---- 新场景绝不覆盖既有路径，场景注册仍由 MOD 作者控制 ----
pub fn create(p: &Project, name: &str, from: Option<&str>, apply: Option<&str>) -> Result<Value> {
    ensure!(
        name.starts_with("scn_")
            && (5..=160).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
        "请输入 scn_ 开头的小写字母、数字或下划线场景 ID"
    );
    let site = p.sites.get(name);
    ensure!(site.is_none_or(|s| s.path.is_none()), "目标场景文件已存在");
    let path = p.root.join("SceneObj").join(format!("{name}.sco"));
    ensure!(path.symlink_metadata().is_err(), "目标路径已占用");
    let bytes = if let Some(src) = from {
        let s = p.load(src)?;
        ensure!(
            s.scene.version == 4 && s.scene.tail < s.data.len(),
            "只克隆带完整寻路段的 v4 SCO"
        );
        s.data
    } else {
        [-717_i32, 4, 0, 12, 0, 0, 0]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect()
    };
    let scene = Scene::parse(&bytes)?;
    let token = hash(&[
        b"create",
        path.as_os_str().as_encoded_bytes(),
        p.digest.as_bytes(),
        from.unwrap_or("").as_bytes(),
        &bytes,
    ]);
    let mut info = json!({"action":"create","token":token,"applied":false,"scene":name,"from":from,"declared":site.is_some(),"objects":scene.objects.len(),"nav_faces":scene.faces.len(),"warning":"仅创建 SCO，不改场景表和脚本。克隆时核对地形码、入口和任务引用。"});
    if let Some(key) = apply {
        ensure!(key == token, "创建令牌不匹配");
        let _guard = lock(p)?;
        let fresh = Project::open(&p.root)?;
        ensure!(
            fresh.digest == p.digest && fresh.sites.get(name).is_none_or(|s| s.path.is_none()),
            "场景表或目标已改变"
        );
        if let Some(src) = from {
            ensure!(fresh.load(src)?.data == bytes, "源场景已变化");
        }
        temp(&path, &bytes)?.persist_noclobber(&path)?;
        info["applied"] = json!(true);
        info["path"] = json!(path);
    }
    Ok(info)
}
pub fn transaction(
    p: &Project,
    s: &Snapshot,
    data: &[u8],
    undo: bool,
    apply: Option<&str>,
) -> Result<Value> {
    ensure!(data != s.data, "无变更");
    ensure!(
        data.len() <= 64 * 1024 * 1024 - 64 && s.data.len() <= 64 * 1024 * 1024 - 64,
        "文件过大"
    );
    let action = if undo { "undo" } else { "edit" };
    let token = hash(&[
        action.as_bytes(),
        s.path.as_os_str().as_encoded_bytes(),
        s.revision.as_bytes(),
        data,
    ]);
    let mut result = json!({"scene":s.name,"action":action,"revision":s.revision,"applied":false,
        "token":token,"before":s.scene.objects.len(),"after":Scene::parse(data)?.objects.len()});
    if let Some(confirmation) = apply {
        ensure!(confirmation == token, "令牌不匹配，请重新生成计划");
        let backup = commit(p, s, data, undo)?;
        result["backup"] = json!(backup);
        result["applied"] = json!(true);
        result["revision"] = json!(hash(&[p.digest.as_bytes(), s.name.as_bytes(), data]));
    }
    Ok(result)
}
