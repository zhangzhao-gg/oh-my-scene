/*
 * [INPUT]: 新旧备份目录、含有效植被表版本的只读快照、目标地形码及字节、可选的计划令牌
 * [OUTPUT]: 跨平台锁、创建与克隆、含物品定义复核的原子替换状态与备份路径
 * [POS]: 唯一 SCO 和 scenes.txt 地形码写入口，撤销也需预览和确认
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
fn previous(p: &Project, s: &Snapshot) -> Result<Vec<u8>> {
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
// ---- 只替换目标行第十一列，保留原编码、BOM、换行和其余场景 ----
fn replace_code(raw: &[u8], name: &str, old: &str, new: &str) -> Result<Vec<u8>> {
    let lines = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    for line in lines.split(|b| *b == b'\n') {
        let mut fields = line
            .split(u8::is_ascii_whitespace)
            .filter(|v| !v.is_empty());
        if !fields
            .next()
            .is_some_and(|id| id.eq_ignore_ascii_case(name.as_bytes()))
        {
            continue;
        }
        let field = fields.nth(9).context("场景声明缺少地形码")?;
        ensure!(field == old.as_bytes(), "场景地形码已改变");
        let i = field.as_ptr() as usize - raw.as_ptr() as usize;
        let changed = [&raw[..i], new.as_bytes(), &raw[i + field.len()..]].concat();
        ensure!(changed.len() <= 64 * 1024 * 1024, "场景表过大");
        return Ok(changed);
    }
    anyhow::bail!("未找到对应的场景声明")
}
fn code<'a>(p: &'a Project, s: &Snapshot) -> &'a str {
    p.sites[&s.name].terrain_code.as_deref().unwrap_or("")
}
fn checkpoint(p: &Project, s: &Snapshot, data: &[u8], key: &str) -> PathBuf {
    history(p).join(format!(
        "{}.state",
        hash(&[s.name.as_bytes(), data, key.as_bytes()])
    ))
}
fn restore(p: &Project, s: &Snapshot) -> Result<(Vec<u8>, String)> {
    existing(&history(p)).context("没有可用备份")?;
    let current = code(p, s);
    let path = checkpoint(p, s, &s.data, current);
    if !path.try_exists()? {
        return Ok((previous(p, s)?, current.to_owned()));
    }
    regular(&path)?;
    let raw = fs::read(path)?;
    let (digest, body) = raw.split_at_checked(64).context("备份损坏")?;
    ensure!(
        digest == hash(&[s.name.as_bytes(), &s.data, current.as_bytes(), body]).as_bytes(),
        "备份校验失败"
    );
    let (&size, rest) = body.split_first().context("备份截断")?;
    let (key, data) = rest.split_at_checked(size as usize).context("备份截断")?;
    let old = std::str::from_utf8(key)?;
    if old != current {
        crate::terrain::environment::Code::parse(old)?;
        crate::terrain::environment::Code::parse(current)?;
    }
    Scene::parse(data)?;
    Ok((data.to_vec(), old.to_owned()))
}
fn stage(path: &Path, data: &[u8]) -> Result<NamedTempFile> {
    regular(path)?;
    let file = temp(path, data)?;
    file.as_file()
        .set_permissions(path.metadata()?.permissions())?;
    Ok(file)
}
fn fresh(p: &Project, s: &Snapshot) -> Result<()> {
    let fresh = p.reopen()?;
    let now = fresh.load(&s.name)?;
    ensure!(
        now.path == s.path && now.revision == s.revision && fresh.item_digest == p.item_digest,
        "写入前文件或定义已改变，取消"
    );
    Ok(())
}
fn save_backup(p: &Project, s: &Snapshot, data: &[u8], key: &str, undo: bool) -> Result<PathBuf> {
    let old = code(p, s).as_bytes();
    let mut body = vec![u8::try_from(old.len())?];
    body.extend(old);
    body.extend(&s.data);
    let mut saved = hash(&[s.name.as_bytes(), data, key.as_bytes(), &body]).into_bytes();
    saved.extend(body);
    if undo {
        let (target, original) = restore(p, s)?;
        ensure!(target == data && original == key, "撤销目标已变化");
        return Ok(temp(&history(p).join("before-undo"), &saved)?.keep()?.1);
    }
    let path = checkpoint(p, s, data, key);
    if path.try_exists()? {
        regular(&path)?
    }
    temp(&path, &saved)?.persist(&path)?;
    Ok(path)
}
fn commit(p: &Project, s: &Snapshot, data: &[u8], key: &str, undo: bool) -> Result<PathBuf> {
    let _guard = lock(p)?;
    fresh(p, s)?;
    let txt = p.root.join("scenes.txt");
    let table = if code(p, s) != key {
        regular(&txt)?;
        let original = fs::read(&txt)?;
        let changed = replace_code(&original, &s.name, code(p, s), key)?;
        Some((stage(&txt, &changed)?, original))
    } else {
        None
    };
    let sco = (data != s.data).then(|| stage(&s.path, data)).transpose()?;
    let backup = save_backup(p, s, data, key, undo)?;
    fresh(p, s)?;
    if let Some((file, original)) = table {
        ensure!(fs::read(&txt)? == original, "场景表已改变");
        file.persist(&txt)?;
        if let Some(file) = sco
            && let Err(e) = file.persist(&s.path)
        {
            stage(&txt, &original)?
                .persist(&txt)
                .with_context(|| format!("写入和回滚失败，备份 {}", backup.display()))?;
            anyhow::bail!("SCO 写入失败，已还原场景表。{e}");
        }
    } else if let Some(file) = sco {
        file.persist(&s.path)?;
    }
    Ok(backup)
}
// ---- 新场景绝不覆盖既有路径，场景注册仍由 MOD 作者控制 ----
pub fn empty_scene() -> Vec<u8> {
    [-717_i32, 4, 0, 12, 0, 0, 0]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect()
}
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
        empty_scene()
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
        let fresh = p.reopen()?;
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
pub fn save(
    p: &Project,
    s: &Snapshot,
    plan: &crate::edit::Plan,
    apply: Option<&str>,
) -> Result<Value> {
    let key = plan
        .site
        .as_ref()
        .and_then(|site| site.terrain_code.as_deref())
        .unwrap_or(code(p, s));
    transaction(p, s, &plan.bytes, key, false, apply)
}
pub fn undo(p: &Project, s: &Snapshot, apply: Option<&str>) -> Result<Value> {
    let (data, key) = restore(p, s)?;
    transaction(p, s, &data, &key, true, apply)
}
fn transaction(
    p: &Project,
    s: &Snapshot,
    data: &[u8],
    key: &str,
    undo: bool,
    apply: Option<&str>,
) -> Result<Value> {
    let old = code(p, s);
    ensure!(data != s.data || key != old, "无变更");
    ensure!(
        data.len() <= 64 * 1024 * 1024 - 320 && s.data.len() <= 64 * 1024 * 1024 - 320,
        "文件过大"
    );
    let action = if undo { "undo" } else { "edit" };
    let token = hash(&[
        action.as_bytes(),
        s.path.as_os_str().as_encoded_bytes(),
        s.revision.as_bytes(),
        key.as_bytes(),
        data,
    ]);
    let mut result = json!({"scene":s.name,"action":action,"revision":s.revision,"applied":false,
        "token":token,"before":s.scene.objects.len(),"after":Scene::parse(data)?.objects.len()});
    result["sco_changed"] = json!(data != s.data);
    if old != key {
        result["terrain_change"] = json!({"file":"scenes.txt","before":old,"after":key,
            "source":{"file":"Module_system/module_scenes.py","scene":s.name.trim_start_matches("scn_"),"written":false,"replace_with":key}});
    }
    if let Some(confirmation) = apply {
        ensure!(confirmation == token, "令牌不匹配，请重新生成计划");
        let backup = commit(p, s, data, key, undo)?;
        result["backup"] = json!(backup);
        result["applied"] = json!(true);
        result["revision"] = json!(p.reopen()?.load(&s.name)?.revision);
    }
    Ok(result)
}

#[test]
fn stale_item_table_is_rejected_at_commit_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("SceneObj")).unwrap();
    fs::write(root.join("module.ini"), "").unwrap();
    let scene = root.join("SceneObj/scn_test.sco");
    let original = empty_scene();
    fs::write(&scene, &original).unwrap();
    let items = root.join("item_kinds1.txt");
    let first = "itm_first First First 1 first_mesh 0";
    let second = "itm_second Second Second 1 second_mesh 0";
    fs::write(
        &items,
        format!("itemsfile version 3\n2\n{first}\n{second}\n"),
    )
    .unwrap();
    let p = Project::open(root, None).unwrap();
    let s = p.load("scn_test").unwrap();
    let request = json!({"revision":s.revision,"ops":[{"op":"place","kind":"item","name":"itm_first","at":[1,2,3]}]});
    let world = crate::layout::World::read(&p, &s, None, None, false);
    let plan = crate::edit::plan(&world, serde_json::from_value(request.clone()).unwrap()).unwrap();
    let preview = save(&p, &s, &plan, None).unwrap();
    fs::write(
        &items,
        format!("itemsfile version 3\n2\n{second}\n{first}\n"),
    )
    .unwrap();
    let error = save(&p, &s, &plan, preview["token"].as_str()).unwrap_err();
    assert!(error.to_string().contains("定义已改变"), "{error:#}");
    assert_eq!(fs::read(&scene).unwrap(), original);
    let fresh = p.reopen().unwrap();
    let now = fresh.load("scn_test").unwrap();
    assert_eq!(now.revision, s.revision);
    let world = crate::layout::World::read(&fresh, &now, None, None, false);
    let plan = crate::edit::plan(&world, serde_json::from_value(request).unwrap()).unwrap();
    let preview = save(&fresh, &now, &plan, None).unwrap();
    save(&fresh, &now, &plan, preview["token"].as_str()).unwrap();
    assert_eq!(fresh.load("scn_test").unwrap().scene.objects[0].index, 1);
}
