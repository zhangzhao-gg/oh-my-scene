/*
 * [INPUT]: 临时 MOD 和独立工作目录
 * [OUTPUT]: 重复启动唤醒、工作簿、物品双参数回读、地形生成与高度图、植被表、跨文件撤销、空间编辑及版本冲突回归
 * [POS]: CLI 跨进程测试
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
// ---- 模拟已打开的窗口，双击入口应通知它，并保留原锁文件。 ----
#[cfg(feature = "desktop")]
#[test]
fn second_launch_wakes_existing_window() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.lock");
    fs::write(&path, b"existing").unwrap();
    let owner = fs::File::options()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    owner.try_lock().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_oh-my-scene"))
        .env("OH_MY_SCENE_HOME", dir.path())
        .env("OPENBRF_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read(dir.path().join("raise")).unwrap(), b"open");
    drop(owner);
    assert_eq!(fs::read(path).unwrap(), b"existing");
}

fn new_tab(f: &Fixture, name: &str) -> String {
    f.invoke(&["draft", "new", "scn_test", "--name", name], true)["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn item_launcher_parameters_survive_draft_apply_and_table_reindex() {
    let f = Fixture::new();
    let original = f.bytes();
    let revision = f.query()["revision"].clone();
    let items = f.0.path().join("item_kinds1.txt");
    let empty = "itm_empty Empty Empty 0 42";
    let other = "itm_other Other Other 2 rock 0 tree 1";
    let launcher = "itm_sniper_crossbow Crossbow Crossbows 1 crossbow 0";
    fs::write(
        &items,
        format!("itemsfile version 3\n3\n{empty}\n{other}\n{launcher}\n"),
    )
    .unwrap();
    assert_eq!(f.query()["revision"], revision);
    let catalog = f.invoke(&["catalog", "sniper_crossbow"], true);
    assert_eq!(catalog[0]["kind"], "item");
    assert_eq!(catalog[0]["index"], 2);
    assert_eq!(catalog[0]["meshes"], json!(["crossbow"]));
    for op in [
        json!({"op":"place","kind":"item","name":"itm_sniper_crossbow","at":[6,4,5],"prop_vars":[6,128]}),
        json!({"op":"place","kind":"flora","name":"pine","at":[6,4,5],"prop_vars":[6,120]}),
    ] {
        f.invoke(
            &["edit", "scn_test", "--request", &f.request(json!([op]))],
            false,
        );
        assert_eq!(f.bytes(), original);
    }
    let id = new_tab(&f, "标枪连射器");
    let request = f.request(json!([
        {"op":"place","kind":"item","name":"itm_sniper_crossbow","at":[6,4,5],"prop_vars":[6,120]},
        {"op":"place","name":"spr_tree","at":[6,4,5],"prop_vars":[6,120]}
    ]));
    f.invoke(
        &[
            "draft",
            "save",
            &id,
            "--version",
            "1",
            "--request",
            &request,
        ],
        true,
    );
    let item = f.invoke(&["draft", "inspect", &id, "--kind", "item"], true);
    assert_eq!(item["objects"][0]["name"], "itm_sniper_crossbow");
    assert_eq!(item["objects"][0]["number"], 6);
    assert_eq!(item["objects"][0]["menu"], 120);
    let stale = f.invoke(&["draft", "apply", &id, "--version", "2"], true);
    fs::write(
        &items,
        format!("itemsfile version 3\n3\n{empty}\n{launcher}\n{other}\n"),
    )
    .unwrap();
    f.invoke(
        &[
            "draft",
            "apply",
            &id,
            "--version",
            "2",
            "--apply",
            stale["token"].as_str().unwrap(),
        ],
        false,
    );
    assert_eq!(f.bytes(), original);
    let fresh = f.invoke(&["draft", "apply", &id, "--version", "2"], true);
    f.invoke(
        &[
            "draft",
            "apply",
            &id,
            "--version",
            "2",
            "--apply",
            fresh["token"].as_str().unwrap(),
        ],
        true,
    );
    let actual = f.query();
    assert_eq!(actual["objects"][3]["kind"], "item");
    assert_eq!(actual["objects"][3]["index"], 1);
    for i in [3, 4] {
        assert_eq!(actual["objects"][i]["number"], 6);
        assert_eq!(actual["objects"][i]["menu"], 120);
    }
}
#[test]
fn independent_versions_apply_and_undo() {
    let f = Fixture::new();
    let base = f.bytes();
    let a = new_tab(&f, "桥");
    let b = new_tab(&f, "城");
    assert_ne!(a, b);
    let req = f.request(json!([{"op":"navmesh.split","face":0}]));
    let save = |id: &str, ok| {
        f.invoke(
            &["draft", "save", id, "--version", "1", "--request", &req],
            ok,
        )
    };
    assert_eq!(save(&a, true)["tab"]["version"], 2);
    save(&a, false);
    save(&b, true);
    assert_eq!(f.invoke(&["tabs"], true)["active"], a);
    f.invoke(&["draft", "close", &b], true);
    let mesh = f.invoke(&["mesh", "--tab", &b, "--full"], true);
    assert_eq!(mesh["face_count"], 3);
    assert_eq!(mesh["edge_count"], 6);
    assert_eq!(mesh["mesh"]["tags"][2][0], 0);
    assert_eq!(base, f.bytes());
    let dry = |id: &str| f.invoke(&["draft", "apply", id, "--version", "2"], true);
    let token = dry(&a)["token"].as_str().unwrap().to_owned();
    assert_ne!(dry(&b)["token"], token);
    let apply = |id: &str, ok| {
        f.invoke(
            &["draft", "apply", id, "--version", "2", "--apply", &token],
            ok,
        )
    };
    apply(&b, false);
    assert_eq!(base, f.bytes());
    assert_eq!(apply(&a, true)["applied"], true);
    assert_ne!(base, f.bytes());
    assert_eq!(f.invoke(&["draft", "show", &b], true)["conflict"], true);
    apply(&b, false);
    let undo = f.invoke(&["undo", "scn_test"], true);
    f.invoke(
        &[
            "undo",
            "scn_test",
            "--apply",
            undo["token"].as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(base, f.bytes());
    f.invoke(
        &["draft", "restore", &a, "--version", "3", "--at", "2"],
        true,
    );
    assert_eq!(
        f.invoke(&["draft", "show", &a], true)["request"]["ops"][0]["op"],
        "navmesh.split"
    );
}
#[test]
fn terrain_then_placement_and_navigation() {
    let f = Fixture::new();
    f.terrain(3.);
    let req=f.request(json!([
 {"op":"place","name":"spr_tree","at":{"xy":[40,40],"surface":"ground","anchor":"origin"}},
 {"op":"terrain.flatten","center":[40,40],"radius":8,"height":6,"smooth":2},
 {"op":"terrain.raise","center":[40,40],"radius":1,"delta":2},
 {"op":"terrain.lower","center":[40,40],"radius":1,"delta":2},
 {"op":"terrain.smooth","center":[40,40],"radius":1},
 {"op":"terrain.paint","path":[[32,40],[48,40]],"radius":1,"material":"path"},
 {"op":"navmesh.rebuild","region":"entire_scene","avoid_buildings":false,"include_bridges":false},
 {"op":"navigation.validate","agent":"infantry"}
 ]));
    let plan = f.edit(&req);
    close(&plan["changes"][0]["after"]["position"][2], 6.);
    assert_eq!(plan["spatial"][6]["op"], "navigation.validate");
    let path = f.0.path().join("map.html");
    f.invoke(
        &[
            "view",
            "scn_test",
            "--request",
            &req,
            "--out",
            path.to_str().unwrap(),
            "--map-only",
        ],
        true,
    );
    let view = payload(&fs::read_to_string(path).unwrap());
    close(&view["alternate"]["ground"]["z"][840], 6.);
    assert_ne!(view["alternate"]["faces"], view["faces"]);
    f.apply(&req);
    let probe = f.invoke(&["probe", "scn_test", "40", "40"], true);
    assert!(probe.to_string().contains("\"path\""));
    let grid = f.invoke(&["mesh", "scn_test", "--terrain"], true);
    close(&grid["heights"][840], 6.);
    assert!(grid["face_count"].as_u64().unwrap() > 1);
}
#[test]
fn heightmap_preview_placement_apply_and_validation() {
    let f = Fixture::new();
    f.terrain(3.);
    let mut base = f.bytes();
    base.extend(BRUS);
    fs::write(f.scene(), &base).unwrap();
    let heights: Vec<f32> = (0..41 * 41).map(|i| 4. + (i % 41) as f32 * 0.125).collect();
    let map = json!({"op":"terrain.heightmap","grid":[41,41],"step":2,"heights":heights});
    let id = new_tab(&f, "完整高度图");
    let req = f.request(json!([
        {"op":"place","name":"spr_tree","at":{"xy":[40,40],"surface":"ground","anchor":"origin"}},
        map,
        {"op":"terrain.raise","center":[40,40],"radius":0.5,"delta":0.5}
    ]));
    let saved = f.invoke(
        &["draft", "save", &id, "--version", "1", "--request", &req],
        true,
    );
    assert_eq!(saved["tab"]["version"], 2);
    close(&saved["changes"][0]["after"]["position"][2], 7.);
    let preview = f.invoke(&["mesh", "--tab", &id, "--terrain"], true);
    let mut expected = heights.clone();
    expected[840] += 0.5;
    for (actual, expected) in preview["heights"].as_array().unwrap().iter().zip(&expected) {
        close(actual, f64::from(*expected));
    }
    assert_eq!(preview["heights"].as_array().unwrap().len(), expected.len());
    assert_eq!(f.bytes(), base);
    f.apply(&req);
    assert!(f.bytes().ends_with(BRUS));
    let actual = f.invoke(&["mesh", "scn_test", "--terrain"], true);
    assert_eq!(actual["heights"], preview["heights"]);
    let applied = f.bytes();
    for (key, value) in [
        ("grid", json!([41, 40])),
        ("step", json!(3)),
        ("heights", json!([4.])),
        ("heights", json!(vec![100001.; 41 * 41])),
        ("heights", json!(vec![Value::Null; 41 * 41])),
        ("unexpected", json!(1)),
    ] {
        let mut invalid = map.clone();
        invalid[key] = value;
        f.reject(json!([invalid]));
        assert_eq!(f.bytes(), applied);
    }
}
#[test]
fn route_topology_and_invalid_inputs() {
    let f = Fixture::new();
    f.reject(json!([{"op":"navmesh.vertex","id":1,"at":[0,0,1]}]));
    f.reject(json!([{"op":"navmesh.add_face","vertices":[0,1,90]}]));
    f.reject(json!([{"op":"navmesh.delete_vertex","id":2}]));
    f.reject(json!([{"op":"terrain.flatten","height":2,"center":[2,2],"radius":1}]));
    let req = f.request(json!([
    {"op":"entry","number":1,"at":[1,2,0]},
    {"op":"entry","number":2,"at":[7,6,0]},
    {"op":"navmesh.replace","vertices":[[0,0,0],[8,0,0],[8,8,0],[0,8,0]],"faces":[[0,1,2],[0,2,3]]},
    {"op":"navigation.validate","from_entry":1,"to_entries":[2],"agent":"cavalry"}
    ]));
    assert_eq!(f.edit(&req)["spatial"][1]["routes"][0]["reachable"], true);
    f.apply(&req);
    let query = f.invoke(
        &[
            "mesh",
            "scn_test",
            "--from-entry",
            "1",
            "--to-entries",
            "2",
            "--full",
        ],
        true,
    );
    assert_eq!(query["edge_count"], 5);
    assert_eq!(query["navigation"]["components"], 1);
}
#[test]
fn two_writers_one_version() {
    let f = Fixture::new();
    let id = new_tab(&f, "城");
    let mut jobs = vec![];
    for x in [1, 2] {
        let req = f.request(json!([{"op":"move","id":0,"by":[x,0,0]}]));
        jobs.push(
            Command::new(env!("CARGO_BIN_EXE_oh-my-scene"))
                .current_dir(f.0.path())
                .env("OH_MY_SCENE_HOME", f.0.path().join("workspace"))
                .args(["draft", "save", &id, "--version", "1", "--request", &req])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    assert_eq!(
        jobs.into_iter()
            .filter_map(|mut j| j.wait().unwrap().success().then_some(()))
            .count(),
        1
    );
    assert_eq!(f.invoke(&["draft", "show", &id], true)["version"], 2);
}

#[test]
fn create_clone_never_overwrite_and_transform() {
    let f = Fixture::new();
    f.terrain(0.);
    f.invoke(&["create", "../scn_bad"], false);
    f.invoke(&["create", "scn_test"], false);
    let args = ["create", "scn_copy", "--from", "scn_test"];
    let dry = f.invoke(&args, true);
    let target = f.0.path().join("SceneObj/scn_copy.sco");
    assert!(!target.exists());
    f.invoke(
        &[
            "create",
            "scn_copy",
            "--from",
            "scn_test",
            "--apply",
            dry["token"].as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(fs::read(target).unwrap(), f.bytes());
    f.invoke(&args, false);
    let blank = f.invoke(&["create", "scn_blank"], true);
    f.invoke(
        &[
            "create",
            "scn_blank",
            "--apply",
            blank["token"].as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(f.invoke(&["mesh", "scn_blank"], true)["face_count"], 0);
    let req = f.request(json!([
    {"op":"orient","id":0,"angles":[90,0,0]},
    {"op":"orient","id":2,"at":[40,40,1],"align_ground":90},
    {"op":"passage","menu":3,"number":7,"at":[12,12,1]}
    ]));
    f.apply(&req);
    let result = f.query();
    close(&result["objects"][0]["rotation"][5], 1.);
    assert_eq!(result["objects"][3]["menu"], 3);
    assert_eq!(result["objects"][3]["kind"], "passage");
}
#[test]
fn draft_query_fork_and_append() {
    let f = Fixture::new();
    f.terrain(0.);
    let tab = new_tab(&f, "西门");
    let a = f.request(json!([{"op":"terrain.flatten","center":[40,40],"radius":3,"height":12}]));
    f.invoke(
        &["draft", "save", &tab, "--request", &a, "--version", "1"],
        true,
    );
    let b = f.request(json!([{"op":"entry","number":1,"at":[40,40]}]));
    f.invoke(
        &[
            "draft",
            "save",
            &tab,
            "--request",
            &b,
            "--version",
            "2",
            "--append",
        ],
        true,
    );
    let child = f.invoke(&["draft", "fork", &tab], true);
    let id = child["id"].as_str().unwrap();
    f.invoke(&["draft", "discard", &tab, "--version", "3"], true);
    let point = f.invoke(&["draft", "probe", id, "40", "40"], true);
    close(&point["ground_z"], 12.);
    let result = f.invoke(
        &["draft", "inspect", id, "--kind", "entry", "--number", "1"],
        true,
    );
    assert_eq!(result["matches"], 1);
    assert!(result["objects"][0]["original_id"].is_null());
    close(&result["objects"][0]["position"][2], 12.);
}

// ---- 地形码、自然层和跨文件撤销 ----
#[test]
fn terrain_code_round_trip_and_reserved_bits() {
    let f = Fixture::new();
    let raw = "0x0000000036c4d1958005795e00007e1c000031fe000024a1";
    let r = f.invoke(&["terrain", "--code", raw], true);
    assert_eq!(r["surface"]["extent"], json!([350., 350.]));
    assert_eq!(r["settings"]["vegetation"], 54);
    assert_eq!(r["settings"]["flora_seed"], 32284);
    assert_eq!(r["settings"]["place_river"], true);
    let edited = f.invoke(
        &[
            "terrain",
            "--code",
            raw,
            "--set",
            r#"{"disable_grass":true,"vegetation":0}"#,
        ],
        true,
    );
    assert_eq!(
        edited["code"],
        "0x000000043004d1958005795e00007e1c000031fe000024a1"
    );
    assert_eq!(edited["height_range"], r["height_range"]);
    let reserved = "0x8000000836c4d1958015795e80007e1c000031fe800024a1";
    let code = f.invoke(
        &[
            "terrain",
            "--code",
            reserved,
            "--set",
            r#"{"flora_seed":1,"shade_occluded":true}"#,
        ],
        true,
    );
    assert_eq!(
        code["code"],
        "0x8000000836c4d195c015795e80000001000031fe800024a1"
    );
    let plain = f.invoke(
        &[
            "terrain",
            "--set",
            r#"{"size_x":600,"size_y":600,"region_detail":1,"terrain_seed":31}"#,
        ],
        true,
    );
    assert_eq!(plain["surface"]["extent"], json!([600., 600.]));
    assert_ne!(plain["height_range"], r["height_range"]);
    for bad in [
        r#"{"vegetation":128}"#,
        r#"{"region_type":1}"#,
        r#"{"disable_grass":1}"#,
        r#"{"seed":1}"#,
        r#"{"size_y":-1}"#,
    ] {
        f.invoke(&["terrain", "--set", bad], false);
    }
}
fn undo_test(f: &Fixture) {
    let plan = f.invoke(&["undo", "scn_test"], true);
    f.invoke(
        &[
            "undo",
            "scn_test",
            "--apply",
            plan["token"].as_str().unwrap(),
        ],
        true,
    );
}
#[test]
fn terrain_draft_apply_preserves_other_bytes_and_rejects_stale() {
    let f = Fixture::new();
    f.terrain(1.);
    let path = f.0.path().join("scenes.txt");
    let old = format!(
        "\u{feff}{}\r\n# untouched\r\n",
        fs::read_to_string(&path)
            .unwrap()
            .trim_end()
            .replace(" none ", "\tnone  ")
    );
    fs::write(&path, &old).unwrap();
    let initial = f.bytes();
    let id = new_tab(&f, "草地");
    let r = f.invoke(
        &[
            "terrain",
            "--tab",
            &id,
            "--set",
            r#"{"vegetation":61,"disable_grass":true}"#,
        ],
        true,
    );
    let save = f.invoke(
        &[
            "draft",
            "save",
            &id,
            "--version",
            "1",
            "--request",
            &r["request"].to_string(),
        ],
        true,
    );
    assert_eq!(save["sco_changed"], false);
    assert_eq!(save["terrain_change"]["source"]["written"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), old);
    let tab = f.invoke(&["terrain", "--tab", &id], true);
    assert_eq!(tab["code"], r["code"]);
    assert_eq!(tab["version"], 2);
    let path_html = f.0.path().join("tab.html");
    let out = f.invoke(
        &[
            "terrain",
            "--tab",
            &id,
            "--out",
            path_html.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(out["preview"]["pending"], true);
    let data = payload(&fs::read_to_string(path_html).unwrap());
    assert_eq!(data["alternate"]["surface"]["generator"]["code"], r["code"]);
    assert_eq!(data["surface"]["generator"]["settings"]["vegetation"], 0);
    let next = f.invoke(
        &["terrain", "--tab", &id, "--set", r#"{"flora_seed":14}"#],
        true,
    );
    assert_eq!(next["settings"]["vegetation"], 61);
    assert_eq!(next["request"]["ops"].as_array().unwrap().len(), 1);
    let apply = f.invoke(&["draft", "apply", &id, "--version", "2"], true);
    f.invoke(
        &[
            "draft",
            "apply",
            &id,
            "--version",
            "2",
            "--apply",
            apply["token"].as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(f.bytes(), initial);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        old.replace(
            save["terrain_change"]["before"].as_str().unwrap(),
            r["code"].as_str().unwrap()
        )
    );
    f.invoke(
        &[
            "edit",
            "scn_test",
            "--request",
            &next["request"].to_string(),
        ],
        false,
    );
    undo_test(&f);
    assert_eq!(fs::read_to_string(&path).unwrap(), old);
    assert_eq!(f.bytes(), initial);
}
#[test]
fn terrain_and_sco_confirm_and_undo_together() {
    let f = Fixture::new();
    f.terrain(2.);
    let path = f.0.path().join("scenes.txt");
    let old = fs::read(&path).unwrap();
    let sco = f.bytes();
    let req = f.request(json!([
      {"op":"terrain.flatten","center":[40,40],"radius":8,"height":9},
      {"op":"terrain.generate","set":{"hill_height":40,"terrain_seed":92}},
      {"op":"place","name":"spr_tree","at":{"xy":[40,40],"surface":"ground","anchor":"origin"}}
    ]));
    let plan = f.edit(&req);
    assert_eq!(plan["sco_changed"], true);
    close(&plan["changes"][0]["after"]["position"][2], 9.);
    assert_eq!(plan["surface"]["generator"]["settings"]["terrain_seed"], 92);
    f.invoke(
        &["edit", "scn_test", "--request", &req, "--apply", "wrong"],
        false,
    );
    assert_eq!(f.bytes(), sco);
    assert_eq!(fs::read(&path).unwrap(), old);
    f.apply(&req);
    assert_ne!(f.bytes(), sco);
    assert_ne!(fs::read(&path).unwrap(), old);
    undo_test(&f);
    assert_eq!(f.bytes(), sco);
    assert_eq!(fs::read(&path).unwrap(), old);
    f.reject(json!([{"op":"terrain.generate","set":{"size_x":380}}]));
    f.reject(json!([{"op":"terrain.generate","set":{"region_detail":2}}]));
    f.reject(json!([{"op":"terrain.generate","set":{"vegetation":40}},{"op":"terrain.generate","set":{"vegetation":1}}]));
    f.declare(768);
    f.reject(json!([{"op":"terrain.generate","set":{"vegetation":40}}]));
}
#[test]
fn nature_uses_final_ground_and_independent_seeds() {
    let f = Fixture::new();
    f.terrain(0.);
    let dir = f.0.path().join("Data");
    fs::create_dir(&dir).unwrap();
    let flags = |n: u64| (800u64 << 32) | n;
    fs::write(
        dir.join("flora_kinds.txt"),
        format!(
            "3\ngrass {} 1\n blade 0\npine {} 1\n pine_a 0\nsnow {} 1\n cold 0\n",
            flags(0x180004),
            flags(0x400004),
            flags(0x400010)
        ),
    )
    .unwrap();
    let before = f.bytes();
    let preview = |name: &str, settings: Value, paint: bool| {
        let mut ops = json!([{"op":"terrain.generate","set":settings}]);
        if paint {
            ops.as_array_mut()
                .unwrap()
                .push(json!({"op":"terrain.paint","center":[40,40],"radius":60,"material":"path"}));
        }
        let path = f.0.path().join(format!("{name}.html"));
        f.invoke(
            &[
                "view",
                "scn_test",
                "--request",
                &f.request(ops),
                "--out",
                path.to_str().unwrap(),
            ],
            true,
        );
        payload(&fs::read_to_string(path).unwrap())
    };
    let a = preview("a", json!({"vegetation":100}), false);
    let b = preview("b", json!({"vegetation":100,"disable_grass":true}), false);
    let c = preview("c", json!({"vegetation":100,"flora_seed":17}), false);
    let d = preview("d", json!({"vegetation":100}), true);
    let n = &a["alternate"]["nature"];
    assert_eq!(n["summary"]["source"], "mod/Data");
    assert!(n["summary"]["grass"].as_u64().unwrap() > 0);
    assert!(n["summary"]["tree"].as_u64().unwrap() > 0);
    assert_eq!(a["nature"]["summary"]["tree"], 0);
    assert!(n["batches"]["cold"].is_null());
    assert_eq!(a["original"], a["proposed"]);
    assert_eq!(b["alternate"]["nature"]["summary"]["grass"], 0);
    assert_eq!(
        n["batches"]["pine_a"],
        b["alternate"]["nature"]["batches"]["pine_a"]
    );
    assert_ne!(n["batches"], c["alternate"]["nature"]["batches"]);
    assert_eq!(d["alternate"]["nature"]["summary"]["total"], 0);
    assert_eq!(f.bytes(), before);
}

// ---- 同一个手工对象，从场景查询到草稿预览都应使用同一张植被表 ----
#[test]
fn placed_flora_uses_one_table_for_inspect_and_drafts() {
    let f = Fixture::new();
    let dir = f.0.path();
    let mut bytes = f.bytes();
    let mut tree = vec![];
    record(&mut tree, 4, "pine", 1);
    bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
    bytes.splice(12..12, tree);
    fs::write(f.scene(), &bytes).unwrap();
    for path in ["Data", "base/Data", "base/CommonRes"] {
        fs::create_dir_all(dir.join(path)).unwrap();
    }
    let local = dir.join("Data/flora_kinds.txt");
    let base = dir.join("base/Data/flora_kinds.txt");
    fs::write(&base, "1\npine 0 2\n pine_a 0\n pine_b 0\n").unwrap();
    let inspect = || {
        f.invoke(
            &["--game", "base", "inspect", "scn_test", "--kind", "flora"],
            true,
        )
    };
    assert_eq!(inspect()["flora_source"], "mod");
    fs::write(&local, "1\npine 0 2\n local_a 0\n local_b 0\n").unwrap();
    let info = inspect();
    assert_eq!(info["flora_source"], "mod/Data");
    assert_eq!(info["objects"][0]["definition"]["meshes"][1], "local_b");
    fs::write(&local, "1\npine 0 2\n local_a 0\n").unwrap();
    let bad = inspect();
    assert!(
        bad["flora_issue"]
            .as_str()
            .unwrap()
            .contains("植被变体数量不符")
    );
    assert_eq!(bad["objects"][0]["binding"], "missing");
    fs::remove_file(local).unwrap();
    fs::remove_file(dir.join("flora_kinds.txt")).unwrap();
    let info = inspect();
    assert_eq!(info["flora_source"], "game/Data");
    assert_eq!(info["objects"][0]["binding"], "exact");
    let tab = f.invoke(&["--game", "base", "draft", "new", "scn_test"], true);
    let id = tab["id"].as_str().unwrap();
    let draft = f.invoke(&["draft", "inspect", id, "--kind", "flora"], true);
    assert_eq!(draft["flora_source"], info["flora_source"]);
    assert_eq!(
        draft["objects"][0]["definition"],
        info["objects"][0]["definition"]
    );
    f.invoke(&["draft", "render", id, "--out", "flora.html"], true);
    let html = fs::read_to_string(dir.join("flora.html")).unwrap();
    let (_, payload) = html
        .split_once(r#"id="payload" type="application/json">"#)
        .unwrap();
    let data: Value = serde_json::from_str(payload.split_once("</script>").unwrap().0).unwrap();
    assert_eq!(data["original"][0]["mesh"], "pine_b");
    assert_eq!(data["floraSource"], "game/Data");
    fs::write(&base, "1\npine 0 2\n pine_a 0\n pine_c 0\n").unwrap();
    assert_ne!(inspect()["revision"], info["revision"]);
    assert_eq!(f.bytes(), bytes);
}
