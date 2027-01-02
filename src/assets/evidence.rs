/*
 * [INPUT]: assets 共用的资源加载顺序、DDS 枚举和 MOD 定义表
 * [OUTPUT]: 原始文件字节指纹、与加载器一致的容错文本解析和缺失项，不输出本机绝对路径
 * [POS]: 显式验证命令的资源证据；普通预览不扫描全部资源字节
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::project::{Project, directives};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fingerprint {
    pub sha256: String,
    pub files: usize,
    pub unresolved: Vec<String>,
}

pub fn fingerprint(root: &Path, game: Option<&Path>) -> Result<Fingerprint> {
    let p = Project::open(root, game)?;
    let label = |path: &Path| -> Result<String> {
        if let Ok(tail) = path.strip_prefix(&p.root) {
            return Ok(format!(
                "module/{}",
                tail.to_string_lossy().replace('\\', "/")
            ));
        }
        let tail = path.strip_prefix(p.game.as_deref().context("资源不在指定目录")?)?;
        Ok(format!(
            "game/{}",
            tail.to_string_lossy().replace('\\', "/")
        ))
    };
    let mut paths = BTreeMap::new();
    for (i, path) in p.archives.iter().enumerate() {
        paths.insert(format!("archive/{i}/{}", label(path)?), Some(path.clone()));
    }
    for path in p.textures.all() {
        paths.insert(label(path)?, Some(path.clone()));
    }
    for (prefix, root) in
        std::iter::once(("module", p.root.as_path())).chain(p.game.as_deref().map(|g| ("game", g)))
    {
        for name in [
            "module.ini",
            "scene_props.txt",
            "item_kinds1.txt",
            "flora_kinds.txt",
            "Data/flora_kinds.txt",
            "Data/ground_specs.txt",
            "scripts.txt",
            "mission_templates.txt",
            "variables.txt",
        ] {
            let path = root.join(name);
            let exists = path.try_exists()?;
            paths.insert(format!("{prefix}/{name}"), exists.then_some(path));
        }
    }
    ensure!(paths.len() <= 100_000, "资源指纹文件过多");
    let mut unresolved = vec![];
    let ini = fs::read(p.root.join("module.ini"))?;
    let ini = String::from_utf8_lossy(&ini);
    for (is_mod, name) in directives(&ini) {
        let base = if is_mod { "Resource" } else { "CommonRes" };
        let found = p.archives.iter().any(|path| {
            path.parent()
                .and_then(Path::file_name)
                .is_some_and(|s| s.eq_ignore_ascii_case(base))
                && path
                    .file_stem()
                    .is_some_and(|s| s.eq_ignore_ascii_case(name))
                && if is_mod {
                    path.parent() == Some(p.root.join("Resource").as_path())
                } else {
                    p.game
                        .as_ref()
                        .is_some_and(|g| path.parent() == Some(g.join("CommonRes").as_path()))
                }
        });
        if !found {
            unresolved.push(format!("{base}/{name}.brf"));
        }
    }
    let mut digest = Sha256::new();
    let mut total = 0u64;
    let mut files = 0;
    let mut buf = [0; 65536];
    for (key, path) in paths {
        digest.update((key.len() as u64).to_le_bytes());
        digest.update(key.as_bytes());
        let Some(path) = path else {
            digest.update([0]);
            continue;
        };
        digest.update([1]);
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= 2 * 1024 * 1024 * 1024,
            "资源文件异常 {key}"
        );
        total += meta.len();
        ensure!(total <= 32 * 1024 * 1024 * 1024, "资源指纹总量过大");
        digest.update(meta.len().to_le_bytes());
        let mut f = fs::File::open(&path)?;
        let mut bytes = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            ensure!(bytes <= meta.len(), "生成资源指纹时文件变化 {key}");
            digest.update(&buf[..n]);
        }
        let after = path.metadata()?;
        ensure!(
            bytes == meta.len()
                && after.len() == meta.len()
                && after.modified()? == meta.modified()?,
            "生成资源指纹时文件变化 {key}"
        );
        files += 1;
    }
    unresolved.sort();
    unresolved.dedup();
    Ok(Fingerprint {
        sha256: hex::encode(digest.finalize()),
        files,
        unresolved,
    })
}
