/*
 * [INPUT]: 临时本体与 MOD，合成的 BRF、物品表和贴图文件名
 * [OUTPUT]: 资源优先级、分件、物品模型和序列贴图回归测试
 * [POS]: 场景资源层的独立性验证，不要求本机安装游戏
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use std::path::PathBuf;
use tempfile::TempDir;

// ---- 最小本体与 MOD，只使用当前测试创建的目录 ----
struct Module {
    game: TempDir,
    root: PathBuf,
}

impl Module {
    fn new() -> Result<Self> {
        let game = tempfile::tempdir()?;
        let root = game.path().join("Modules/scene");
        for dir in ["CommonRes", "Textures", "TexturesHD"] {
            fs::create_dir_all(game.path().join(dir))?;
        }
        for dir in ["Resource", "Textures", "Data"] {
            fs::create_dir_all(root.join(dir))?;
        }
        fs::write(root.join("module.ini"), "load_mod_resource = room")?;
        Ok(Self { game, root })
    }

    fn project(&self) -> Result<project::Project> {
        project::Project::open(&self.root, Some(self.game.path()))
    }
}

fn text(buf: &mut Vec<u8>, name: &str) {
    buf.extend((name.len() as u32).to_le_bytes());
    buf.extend(name.as_bytes());
}

fn meshes(names: &[&str]) -> Vec<u8> {
    let mut bytes = vec![];
    text(&mut bytes, "mesh");
    bytes.extend((names.len() as u32).to_le_bytes());
    for name in names {
        text(&mut bytes, name);
        bytes.extend(0u32.to_le_bytes());
        text(&mut bytes, "stone");
        bytes.extend([0; 20]); // 位置、骨骼、形变、顶点和面五个空表
    }
    text(&mut bytes, "end");
    bytes
}

#[test]
fn core_and_ini_preserve_order_across_banks_and_lod() -> Result<()> {
    let m = Module::new()?;
    let game = m.game.path();
    fs::write(
        game.join("CommonRes/core_materials.brf"),
        meshes(&["unused"]),
    )?;
    fs::write(m.root.join("Data/Core_Materials.BRF"), meshes(&["core"]))?;
    fs::write(game.join("CommonRes/base.brf"), meshes(&["gate.2", "gate"]))?;
    fs::write(
        m.root.join("Resource/room.BRF"),
        meshes(&["Gate", "gate.1", "gate.lod1", "GATE.1"]),
    )?;
    fs::write(
        m.root.join("module.ini"),
        "load_mod_resource=room\nload_resource=base\nload_module_resource=ROOM",
    )?;
    fs::write(
        m.root.join("item_kinds1.txt"),
        "\u{feff}itemsfile version 3\n2\n itm_gate Gate Gates 2 gate 0 alt 1\n itm_empty Box Boxes 0 42\n",
    )?;
    let c = Catalog::open(&m.root, Some(game))?;
    assert_eq!(c.meshes.len(), 7);
    assert_eq!(c.mesh_parts("core"), [0]);
    assert_eq!(c.mesh_parts("GATE"), [1, 2]);
    assert_eq!(c.mesh_parts("gate.1"), [2]);
    assert_eq!(c.mesh_parts("gate.lod1"), [3]);
    assert_eq!(c.mesh_parts("gate.2"), [5]);
    assert_eq!(c.item_mesh("ITM_GATE"), Some("gate"));
    assert_eq!(c.item_mesh("itm_empty"), None);
    Ok(())
}

#[test]
fn textures_prefer_mod_then_game_then_adjacent_then_hd() -> Result<()> {
    let m = Module::new()?;
    let game = m.game.path();
    let dir = m.root.join("Resource");
    fs::write(dir.join("room.brf"), meshes(&[]))?;
    let files = [
        m.root.join("Textures/Door.DDS"),
        game.join("Textures/door.dds"),
        dir.join("Door.dds"),
        game.join("TexturesHD/door.dds"),
    ];
    for path in &files {
        fs::write(path, [])?;
    }
    for expected in files {
        let p = m.project()?;
        let bank = p.archives[0].parent().unwrap();
        assert_eq!(
            p.textures.resolve(bank, "door"),
            Some(&expected.canonicalize()?)
        );
        fs::remove_file(expected)?;
    }
    Ok(())
}

#[test]
fn missing_first_frame_does_not_renumber_animated_diffuse() -> Result<()> {
    let m = Module::new()?;
    fs::write(m.root.join("Resource/room.brf"), meshes(&[]))?;
    let second = m.root.join("Textures/water_1.dds");
    fs::write(&second, [])?;
    let p = m.project()?;
    let mut images = Images::default();
    let dir = p.archives[0].parent().unwrap();
    images.add(&p.textures, 0, dir, "Water".to_owned(), 1 << 24);
    images.link(&p.textures, &p.archives)?;
    assert!(images.diffuse(&p.textures, dir, "WATER.DDS").is_none());
    let mut maps: [String; 5] = Default::default();
    maps[0] = "WATER".into();
    let mat = Entry {
        source: 0,
        record: Material {
            name: "river".into(),
            maps,
            flags: 0,
        },
    };
    let id = images.surface(&mat, 0).unwrap();
    assert_eq!(images.path(id), Some(second.canonicalize()?.as_path()));
    assert!(images.surface(&mat, 1).is_none());
    Ok(())
}
