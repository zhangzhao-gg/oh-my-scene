/*
 * [INPUT]: 独立临时 MOD、合成场景与实际可执行文件
 * [OUTPUT]: 场景读写、输入校验和离线快照端到端断言
 * [POS]: 隔离测试，不触碰游戏目录
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};
use tempfile::TempDir;
struct Fixture(TempDir);
fn record(data: &mut Vec<u8>, kind: u32, name: &str, number: u32) {
    for n in [kind, 0, 0x1122abcd] {
        data.extend(n.to_le_bytes())
    }
    for n in [1f32, 0., 0., 0., 1., 0., 0., 0., 1., 1., 2., 3.] {
        data.extend(n.to_le_bytes())
    }
    data.extend((name.len() as u32).to_le_bytes());
    data.extend(name.as_bytes());
    data.extend(number.to_le_bytes());
    data.extend([0; 4]);
    data.extend(1f32.to_le_bytes().repeat(3));
}
impl Fixture {
    fn new() -> Self {
        let f = Self(tempfile::tempdir().unwrap());
        let dir = f.0.path();
        fs::create_dir(dir.join("SceneObj")).unwrap();
        fs::write(dir.join("module.ini"), "module_name = test").unwrap();
        fs::write(
            dir.join("scene_props.txt"),
            "scene_propsfile version 1\n2\nspr_rock 0 0 rock 0 0\nspr_tree 0 0 tree 0 0",
        )
        .unwrap();
        fs::write(dir.join("flora_kinds.txt"), "1\npine 0 1\n pine_a 0").unwrap();
        let mut data = vec![];
        for n in [-717i32, 4, 3] {
            data.extend(n.to_le_bytes())
        }
        record(&mut data, 0, "spr_rock", 7);
        record(&mut data, 1, "", 42);
        record(&mut data, 0, "spr_tree", 0);
        let mut nav = 3u32.to_le_bytes().to_vec();
        for n in [0f32, 0., 1., 8., 0., 1., 0., 8., 9.] {
            nav.extend(n.to_le_bytes())
        }
        nav.extend(3u32.to_le_bytes());
        nav.extend([0; 60]);
        for n in [1u32, 3, 0, 1, 2, 0, 1, 2, 0] {
            nav.extend(n.to_le_bytes())
        }
        data.extend((nav.len() as u32).to_le_bytes());
        data.extend(nav);
        for n in [0xff4ad1a6u32, 12, 0, 1, 1] {
            data.extend(n.to_le_bytes())
        }
        fs::write(f.scene(), data).unwrap();
        f
    }
    fn scene(&self) -> PathBuf {
        self.0.path().join("SceneObj/scn_test.sco")
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(self.scene()).unwrap()
    }
    fn invoke(&self, args: &[&str], ok: bool) -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_scene-agent"))
            .current_dir(self.0.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), ok, "{:?}", output);
        serde_json::from_slice(if ok { &output.stdout } else { &output.stderr }).unwrap()
    }
    fn query(&self) -> Value {
        self.invoke(&["inspect", "scn_test"], true)
    }
    fn request(&self, ops: Value) -> String {
        json!({"revision":self.query()["revision"],"ops":ops}).to_string()
    }
    fn edit(&self, text: &str) -> Value {
        self.invoke(&["edit", "scn_test", "--request", text], true)
    }
}
#[test]
fn probe_filters_and_conflicts() {
    let f = Fixture::new();
    let a = f.invoke(
        &[
            "inspect", "scn_test", "--kind", "entry", "--number", "42", "--near", "1", "2", "1",
        ],
        true,
    );
    assert_eq!(a["conflicts"], 1);
    assert_eq!(a["matches"], 1);
    assert_eq!(a["objects"][0]["id"], 1);
    assert_eq!(a["terrain"], json!([1, 1]));
    let b = f.invoke(&["probe", "scn_test", "1", "2"], true);
    assert_eq!(b["nav_face_z"][0][1], 3.0);
}
#[test]
fn plan_apply_stale_and_exact_undo() {
    let f = Fixture::new();
    let before = f.bytes();
    let req = f.request(json!([
        {"op":"remove","id":0},
        {"op":"move","id":1,"by":[1,2,0],"yaw":90},
        {"op":"duplicate","id":0,"at":[2,4,6]},
        {"op":"place","kind":"prop","name":"spr_tree","at":[7,8,9],"scale":[2,3,4]},
        {"op":"place","kind":"flora","name":"pine","at":[1,2,3]},
        {"op":"entry","number":44,"at":[-4,2,1]}]));
    let plan = f.edit(&req);
    assert_eq!(plan["changes"].as_array().unwrap().len(), 6);
    assert_eq!(plan["applied"], false);
    assert_eq!(plan["after"], 6);
    assert!(!f.0.path().join(".scene-agent").exists());
    f.invoke(
        &["edit", "scn_test", "--request", &req, "--apply", "invalid"],
        false,
    );
    assert_eq!(before, f.bytes());
    let args = [
        "edit",
        "scn_test",
        "--request",
        &req,
        "--apply",
        plan["token"].as_str().unwrap(),
    ];
    let applied = f.invoke(&args, true);
    let new = f.query();
    assert_eq!(applied["revision"], new["revision"]);
    assert_eq!(new["objects"][0]["position"], json!([2., 4., 3.]));
    assert_eq!(new["objects"][2]["number"], 7);
    assert_eq!(new["objects"][3]["index"], 1);
    assert_eq!(new["objects"][3]["scale"], json!([2., 3., 4.]));
    assert_eq!(new["objects"][4]["kind"], "flora");
    assert_eq!(new["objects"][5]["number"], 44);
    let after = f.bytes();
    assert_eq!(&after[20..24], &before[20..24]);
    assert_eq!(&after[after.len() - 164..], &before[before.len() - 164..]);
    f.invoke(&args, false);
    let undo = f.invoke(&["undo", "scn_test"], true);
    assert_eq!(after, f.bytes());
    f.invoke(
        &[
            "undo",
            "scn_test",
            "--apply",
            undo["token"].as_str().unwrap(),
        ],
        true,
    );
    assert_eq!(before, f.bytes());
}
#[test]
fn invalid_requests_never_modify() {
    let f = Fixture::new();
    let before = f.bytes();
    for ops in [
        json!([{"op":"entry","number":42,"at":[0,0,0]}]),
        json!([{"op":"remove","id":1}]),
        json!([{"op":"move","id":0,"at":[0,0,0],"typo":5}]),
        json!([{"op":"remove","id":0},{"op":"move","id":0,"by":[2,0,0]}]),
        json!([{"op":"duplicate","id":2,"at":[0,0,0]}]),
        json!([{"op":"place","kind":"prop","name":"missing","at":[0,0,0]}]),
    ] {
        f.invoke(&["edit", "scn_test", "--request", &f.request(ops)], false);
    }
    f.invoke(&["inspect", "../scn_test"], false);
    assert_eq!(before, f.bytes());
    fs::write(f.scene(), &before[..before.len() - 2]).unwrap();
    f.invoke(&["inspect", "scn_test"], false);
}
#[test]
fn definition_change_invalidates_approval() {
    let f = Fixture::new();
    let req = f.request(json!([{"op":"move","id":0,"by":[2,0,0]}]));
    let plan = f.edit(&req);
    let before = f.bytes();
    fs::write(f.0.path().join("flora_kinds.txt"), "0\n").unwrap();
    f.invoke(
        &[
            "edit",
            "scn_test",
            "--request",
            &req,
            "--apply",
            plan["token"].as_str().unwrap(),
        ],
        false,
    );
    assert_eq!(before, f.bytes());
}
#[test]
fn offline_preview_no_clobber() {
    let f = Fixture::new();
    let req = f.request(json!([{"op":"remove","id":0}]));
    let args = [
        "view",
        "scn_test",
        "--map-only",
        "--request",
        &req,
        "--out",
        "sample.html",
    ];
    let before = f.bytes();
    let view = f.invoke(&args, true);
    assert_eq!(view["pending"], true);
    f.invoke(&args, false);
    assert_eq!(before, f.bytes());
}
#[cfg(unix)]
#[test]
fn symlink_outside_module_is_skipped() {
    let f = Fixture::new();
    std::os::unix::fs::symlink(f.scene(), f.0.path().join("SceneObj/scn_link.sco")).unwrap();
    f.invoke(&["inspect", "scn_link"], false);
}

#[test]
fn headerless_entry_list_is_read_only() {
    let f = Fixture::new();
    let mut raw = 1u32.to_le_bytes().to_vec();
    record(&mut raw, 1, "", 27);
    raw.truncate(72);
    fs::write(f.scene(), &raw).unwrap();
    let snapshot = f.query();
    assert_eq!(snapshot["version"], 0);
    assert_eq!(snapshot["objects"][0]["number"], 27);
    let req = f.request(json!([{"op":"move","id":0,"by":[2,0,0]}]));
    f.invoke(&["edit", "scn_test", "--request", &req], false);
    assert_eq!(f.bytes(), raw);
}

#[test]
fn backup_corruption_blocks_undo() {
    let f = Fixture::new();
    let req = f.request(json!([{"op":"move","id":1,"by":[0,1,0]}]));
    let plan = f.edit(&req);
    let result = f.invoke(
        &[
            "edit",
            "scn_test",
            "--request",
            &req,
            "--apply",
            plan["token"].as_str().unwrap(),
        ],
        true,
    );
    let current = f.bytes();
    fs::write(result["backup"].as_str().unwrap(), b"broken").unwrap();
    f.invoke(&["undo", "scn_test"], false);
    assert_eq!(current, f.bytes());
}
