/*
 * [INPUT]: MOD 与 module.ini，或独立预览指定的本体目录，以及环境变量
 * [OUTPUT]: 共用的本体目录发现、资源包顺序及贴图索引
 * [POS]: 场景资源库的只读定位层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
//! 解析外部目录。资源引用只在已枚举的文件名中匹配。
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

pub(crate) type Files = BTreeMap<String, PathBuf>;
pub(crate) fn files(dir: &Path, ext: &str) -> Result<Files> {
    let mut result = Files::new();
    if !dir.is_dir() {
        return Ok(result);
    }
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        if !item.file_type()?.is_file()
            || !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(ext))
        {
            continue;
        }
        let key = path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        ensure!(
            result.insert(key, path).is_none(),
            "目录内存在仅大小写不同的同名资源 {}",
            dir.display()
        );
    }
    Ok(result)
}

pub(crate) fn find_game(module: &Path) -> Option<PathBuf> {
    let mut dirs = vec![
        env::var_os("WARBAND_DIR").map(PathBuf::from),
        module.parent()?.parent().map(Path::to_owned),
    ];
    if let Some(home) = env::home_dir() {
        for path in [
            "Library/Application Support/Steam",
            ".local/share/Steam",
            ".steam/steam",
        ] {
            dirs.push(Some(
                home.join(path).join("steamapps/common/MountBlade Warband"),
            ));
        }
    }
    if let Some(p) = env::var_os("ProgramFiles(x86)") {
        dirs.push(Some(
            PathBuf::from(p).join("Steam/steamapps/common/MountBlade Warband"),
        ));
    }
    dirs.into_iter()
        .flatten()
        .find(|p| p.join("CommonRes").is_dir())
}

#[derive(Default)]
pub(crate) struct Textures {
    local: Files,
    base: Files,
    adjacent: BTreeMap<PathBuf, Files>,
    hd: Files,
}
impl Textures {
    pub fn all(&self) -> impl Iterator<Item = &PathBuf> {
        self.local
            .values()
            .chain(self.base.values())
            .chain(self.adjacent.values().flat_map(|f| f.values()))
            .chain(self.hd.values())
    }
    pub fn resolve(&self, dir: &Path, name: &str) -> Option<&PathBuf> {
        self.local
            .get(name)
            .or_else(|| self.base.get(name))
            .or_else(|| self.adjacent.get(dir)?.get(name))
            .or_else(|| self.hd.get(name))
    }
}

pub(crate) struct Project {
    pub root: PathBuf,
    pub game: Option<PathBuf>,
    pub archives: Vec<PathBuf>,
    pub textures: Textures,
}

pub(super) fn directives(ini: &str) -> impl Iterator<Item = (bool, &str)> {
    ini.trim_start_matches('\u{feff}').lines().filter_map(|s| {
        let (kind, value) = s.split('#').next()?.split_once('=')?;
        let is_mod = match kind.trim() {
            "load_resource" => false,
            "load_mod_resource" | "load_module_resource" => true,
            _ => return None,
        };
        Some((is_mod, value.split_whitespace().next()?))
    })
}

impl Project {
    pub fn standalone(game: &Path) -> Result<Self> {
        ensure!(
            game.join("CommonRes").is_dir(),
            "本体目录中未找到 CommonRes"
        );
        let game = game.canonicalize()?;
        let common = files(&game.join("CommonRes"), "brf")?;
        let textures = Textures {
            base: files(&game.join("Textures"), "dds")?,
            hd: files(&game.join("TexturesHD"), "dds")?,
            adjacent: BTreeMap::from([(
                game.join("CommonRes"),
                files(&game.join("CommonRes"), "dds")?,
            )]),
            ..Default::default()
        };
        Ok(Self {
            root: PathBuf::new(),
            game: Some(game),
            archives: common.into_values().collect(),
            textures,
        })
    }
    pub fn open(dir: &Path, game: Option<&Path>) -> Result<Self> {
        let root = dir.canonicalize().context("找不到 MOD 目录")?;
        let data =
            fs::read(root.join("module.ini")).context("请选择含 module.ini 的 MOD 根目录")?;
        let ini = String::from_utf8_lossy(&data);
        let game = match game {
            Some(p) => {
                ensure!(p.join("CommonRes").is_dir(), "本体目录中未找到 CommonRes");
                Some(p.canonicalize()?)
            }
            None => find_game(&root),
        };
        let mut common = Files::new();
        let mut textures = Textures::default();
        if let Some(g) = &game {
            common = files(&g.join("CommonRes"), "brf")?;
            textures.hd = files(&g.join("TexturesHD"), "dds")?;
            if *g != root {
                textures.base = files(&g.join("Textures"), "dds")?;
            }
        }
        // OpenBRF 预览始终检查 MOD 的 Textures，不依赖游戏的扫描开关。
        textures.local = files(&root.join("Textures"), "dds")?;
        let local = files(&root.join("Resource"), "brf")?;
        let special = files(&root.join("Data"), "brf")?;
        let mut project = Self {
            root,
            game,
            archives: vec![],
            textures,
        };
        for key in [
            "core_shaders",
            "core_textures",
            "core_materials",
            "core_pictures",
            "core_ui_meshes",
        ] {
            let path = special
                .get(key)
                .or_else(|| local.get(key))
                .or_else(|| common.get(key));
            project.add(path);
        }
        for (is_mod, name) in directives(&ini) {
            let bank = if is_mod { &local } else { &common };
            project.add(bank.get(&name.to_ascii_lowercase()));
        }
        for path in &project.archives {
            let dir = path.parent().context("BRF 缺少父目录")?;
            if !project.textures.adjacent.contains_key(dir) {
                project
                    .textures
                    .adjacent
                    .insert(dir.to_owned(), files(dir, "dds")?);
            }
        }
        Ok(project)
    }
    fn add(&mut self, file: Option<&PathBuf>) {
        if let Some(path) = file
            && !self.archives.contains(path)
        {
            self.archives.push(path.clone());
        }
    }
}

#[test]
fn reads_ini_in_order() {
    let ini = "\u{feff}load_resource = foo\r\n#load_resource=off\nload_mod_resource=bar#test\nload_module_resource = baz";
    assert_eq!(
        directives(ini).collect::<Vec<_>>(),
        [(false, "foo"), (true, "bar"), (true, "baz")]
    );
}
