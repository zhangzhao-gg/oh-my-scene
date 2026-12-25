/*
 * [INPUT]: 临时 MOD 和独立工作目录
 * [OUTPUT]: 重复启动唤醒、工作簿、空间编辑及版本冲突回归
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
