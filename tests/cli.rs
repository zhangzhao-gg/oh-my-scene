/*
 * [INPUT]: 独立临时 MOD、合成 SCO 与双层 BRF 及实际可执行文件
 * [OUTPUT]: 单句地形的确定性、无植被别名、禁用词、数字尺寸及只读边界，草稿、网格、场景读写、BRUS 尾块保留、地形与水位、异尺寸预览与写入隔离、批量落点、快照定位和撤销断言
 * [POS]: 隔离测试，不触碰游戏目录
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};
use tempfile::TempDir;
#[path = "workbench/verification.rs"]
mod verification;
#[path = "workbench/cases.rs"]
mod workbench;
struct Fixture(TempDir);
#[test]
fn sentence_terrain_is_reproducible_and_read_only() {
    let f = Fixture::new();
    let original = f.bytes();
    let sentence = "小型雪山与河流，稀疏植被";
    let a = f.invoke(&["terrain", "--prompt", sentence], true);
    let b = f.invoke(&["terrain", "--prompt", sentence], true);
    assert_eq!(a, b);
    assert_eq!(a["settings"]["region_type"], 4);
    assert_eq!(a["settings"]["place_river"], true);
    assert_eq!(a["surface"]["extent"], json!([160.0, 160.0]));
    assert_eq!(a["generation"]["code"], a["code"]);
    let different = f.invoke(&["terrain", "--prompt", "小型雪山与河流，另一张"], true);
    assert_ne!(
        a["settings"]["terrain_seed"],
        different["settings"]["terrain_seed"]
    );
    let dry = f.invoke(&["terrain", "--prompt", "平坦草原无河流无植被"], true);
    assert_eq!(dry["settings"]["place_river"], false);
    assert_eq!(dry["settings"]["vegetation"], 0);
    for sentence in ["plain no vegetation", "plain without vegetation"] {
        let barren = f.invoke(&["terrain", "--prompt", sentence], true);
        assert_eq!(barren["settings"]["vegetation"], 0, "{sentence}");
        assert_eq!(barren["settings"]["disable_grass"], true, "{sentence}");
    }
    assert_eq!(
        f.invoke(&["terrain", "--prompt", "broad plain"], true)["settings"]["region_type"],
        3
    );
    for sentence in ["平原不要河流", "平原没有河流", "plain no river"] {
        assert_eq!(
            f.invoke(&["terrain", "--prompt", sentence], true)["settings"]["place_river"],
            false
        );
    }
    for sentence in [
        "",
        "hello",
        "有城堡的平原",
        "snow desert",
        "无森林",
        "200x300平原",
        "大型小型平原",
        "无雪平原",
        "no mountain plain",
        "茂密稀疏森林",
        "平原公路",
        "plain road",
        "无林地平原",
        "without woodland plain",
        "没有荒漠平原",
    ] {
        f.invoke(&["terrain", "--prompt", sentence], false);
    }
    for sentence in [
        "２００米平原",
        "三百米平原",
        "两百×三百米平原",
        "三百平原",
        "一里平原",
        "一英里平原",
    ] {
        assert!(
            f.invoke(&["terrain", "--prompt", sentence], false)["error"]
                .as_str()
                .unwrap()
                .contains("暂不支持数字尺寸")
        );
    }
    assert_eq!(original, f.bytes());
    assert!(!f.0.path().join("workspace").exists());
    assert!(!f.0.path().join(".oh-my-scene").exists());
    let out = f.0.path().join("sentence.html");
    f.invoke(
        &[
            "terrain",
            "--prompt",
            sentence,
            "--out",
            out.to_str().unwrap(),
        ],
        true,
    );
    assert!(
        fs::read_to_string(out)
            .unwrap()
            .contains("scn_terrain_preview")
    );
    assert_eq!(original, f.bytes());
}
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
        let output = Command::new(env!("CARGO_BIN_EXE_oh-my-scene"))
            .current_dir(self.0.path())
            .env("OH_MY_SCENE_HOME", self.0.path().join("workspace"))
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
        {"op":"place","kind":"prop","name":"spr_tree","at":[7,8,9],"scale":[2,3,4],"prop_vars":[71,84]},
        {"op":"place","kind":"flora","name":"pine","at":[1,2,3]},
        {"op":"entry","number":44,"at":[-4,2,1]}]));
    let plan = f.edit(&req);
    assert_eq!(plan["changes"].as_array().unwrap().len(), 6);
    assert_eq!(plan["applied"], false);
    assert_eq!(plan["after"], 6);
    assert!(!f.0.path().join(".oh-my-scene").exists());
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
    assert_eq!(new["objects"][3]["number"], 71);
    assert_eq!(new["objects"][3]["menu"], 84);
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
        json!([{"op":"duplicate","id":1,"at":[0,0,0]}]),
        json!([{"op":"reindex","id":0}]),
        json!([{"op":"place","name":"spr_tree","at":[1,2]}]),
        json!([{"op":"place","name":"spr_tree","at":[1,2,3],"prop_vars":[71,128]}]),
        json!([{"op":"place","kind":"flora","name":"pine","at":[1,2,3],"prop_vars":[1,0]}]),
        json!([{"op":"line","name":"spr_tree","from":[1,1],"to":[1,1],"count":3}]),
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
fn undo_after_tool_rename() {
    let f = Fixture::new();
    let before = f.bytes();
    f.apply(&f.request(json!([{"op":"move","id":0,"by":[1,0,0]}])));
    let dir = f.0.path();
    fs::rename(dir.join(".oh-my-scene"), dir.join(".scene-agent")).unwrap();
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
    assert_eq!(f.bytes(), before);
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

// ---- 在 (20,20) 改高度，叠加两个非连续的卵石顶点 ----
impl Fixture {
    fn terrain(&self, delta: f32) {
        self.terrain_grid(delta, 41, 41);
    }
    fn terrain_grid(&self, delta: f32, w: u32, h: u32) {
        self.declare(256);
        let offset = 20 * w + 20;
        let rest = w * h - offset - 1;
        let mut tail = vec![];
        for n in [2u32, w, h, (-7793_i32) as u32, 0, 1, offset, 1] {
            tail.extend(n.to_le_bytes());
        }
        tail.extend(delta.to_le_bytes());
        for n in [rest, 8, 7] {
            tail.extend(n.to_le_bytes());
        }
        tail.extend(b"pebbles");
        for n in [1u32, offset, 1] {
            tail.extend(n.to_le_bytes());
        }
        tail.push(255);
        tail.extend(2u32.to_le_bytes());
        tail.extend(1u32.to_le_bytes());
        tail.push(255);
        tail.extend((rest - 3).to_le_bytes());
        let mut data = self.bytes();
        data.truncate(data.len() - 16);
        data.extend((tail.len() as u32).to_le_bytes());
        data.extend(tail);
        fs::write(self.scene(), data).unwrap();
    }
    fn declare(&self, flags: u32) {
        let key = "0x000000003000000000014050000000000000000000000000";
        fs::write(
            self.0.path().join("scenes.txt"),
            format!("scn_test test {flags} none none 0 0 80 80 -100 {key}\n"),
        )
        .unwrap()
    }
    fn reject(&self, ops: Value) {
        self.invoke(
            &["edit", "scn_test", "--request", &self.request(ops)],
            false,
        );
    }
    fn apply(&self, req: &str) {
        let plan = self.edit(req);
        self.invoke(
            &[
                "edit",
                "scn_test",
                "--request",
                req,
                "--apply",
                plan["token"].as_str().unwrap(),
            ],
            true,
        );
    }
}
fn payload(html: &str) -> Value {
    let part = html
        .split_once(r#"<script id="payload" type="application/json">"#)
        .unwrap()
        .1;
    serde_json::from_str(part.split_once("</script>").unwrap().0).unwrap()
}
fn close(value: &Value, expected: f64) {
    assert!(
        (value.as_f64().unwrap() - expected).abs() < 0.0001,
        "{value} != {expected}"
    );
}
// ---- 地表长度只覆盖图层，BRUS 在段外独立计长 ----
const BRUS: &[u8; 20] = b"\x01\0\0\0\0\0\0\0\0\0@@BRUS\x14\0\0\0";

#[test]
fn brus_survives_terrain_rewrite() {
    let f = Fixture::new();
    f.terrain(-1.);
    let mut bytes = f.bytes();
    bytes.extend(BRUS);
    fs::write(f.scene(), bytes).unwrap();
    let height = || f.invoke(&["probe", "scn_test", "40", "40"], true)["ground_z"].clone();
    close(&height(), -1.);
    f.apply(&f.request(json!([
        {"op":"terrain.raise","center":[40,40],"radius":3,"delta":2}
    ])));
    close(&height(), 1.);
    assert!(f.bytes().ends_with(BRUS));
}

#[test]
fn rejects_malformed_terrain_and_trailers() {
    let f = Fixture::new();
    let base = f.bytes();
    let mut bad_tag = *BRUS;
    bad_tag[12] = b'X';
    let mut bad_size = *BRUS;
    bad_size[16] = 19;
    for trailer in [&BRUS[..19], &bad_tag, &bad_size, b"?"] {
        fs::write(f.scene(), [base.as_slice(), trailer].concat()).unwrap();
        f.invoke(&["inspect", "scn_test"], false);
    }
    for size in [11u32, 13, 32] {
        let mut bytes = base.clone();
        let offset = base.len() - 16;
        bytes[offset..offset + 4].copy_from_slice(&size.to_le_bytes());
        bytes.extend(BRUS);
        fs::write(f.scene(), bytes).unwrap();
        f.invoke(&["inspect", "scn_test"], false);
    }
}

#[test]
fn landscape_probe_batches_and_disambiguates_levels() {
    let f = Fixture::new();
    f.terrain(-1.);
    let q = f.invoke(
        &[
            "probe",
            "scn_test",
            "--points",
            "[[40,40],[41,40],[46,40],[80,80],[81,80]]",
        ],
        true,
    );
    assert_eq!(q["surface"]["extent"], json!([80., 80.]));
    assert_eq!(q["surface"]["declared_water_z"], -100.);
    let a = &q["points"];
    close(&a[0]["ground_z"], -1.);
    close(&a[0]["water_depth"], 0.7);
    assert_eq!(a[0]["material"], "pebbles");
    close(&a[1]["ground_z"], -0.5);
    // ---- 低点沿两条长 2 m 的边各上升 1 m，取所在三角面的坡度 ----
    close(&a[1]["slope_deg"], 0.5_f64.sqrt().atan().to_degrees());
    assert_eq!(a[2]["material"], "pebbles");
    assert!(a[2]["water_z"].is_null());
    assert!(a[3]["ground_z"].is_number());
    assert!(a[4]["ground_z"].is_null());
    assert!(a[4]["reason"].is_string());
    let higher = f.invoke(
        &["--water-level", "0.5", "probe", "scn_test", "40", "40"],
        true,
    );
    close(&higher["water_depth"], 1.5);
    assert_eq!(higher["surface"]["water_source"], "override");
    assert_eq!(q["revision"], higher["revision"]);
    let low = f.invoke(
        &["probe", "scn_test", "40", "40", "--water-level", "-2"],
        true,
    );
    assert!(low["water_z"].is_null());
    close(&low["water_depth"], 0.);
}
#[test]
fn dry_land_water_ground_and_navigation_are_explicit() {
    let f = Fixture::new();
    f.terrain(-1.);
    let before = f.bytes();
    for at in [
        json!([40, 40]),
        json!({"xy":[46,40],"surface":"water"}),
        json!({"xy":[40,40],"surface":"nav"}),
        json!({"xy":[1,2],"surface":"nav","face":2}),
        json!({"xy":[46,40],"face":2}),
        json!([-1, 0]),
    ] {
        f.reject(json!([{"op":"entry","number":1,"at":at}]));
    }
    let req = f.request(json!([
        {"op":"entry","number":1,"at":{"xy":[40,40],"surface":"ground"}},
        {"op":"entry","number":2,"at":{"xy":[40,40],"surface":"water","offset":0.5}},
        {"op":"entry","number":3,"at":{"xy":[1,2],"surface":"nav","face":0}},
        {"op":"move","id":1,"at":[46,40]},
        {"op":"place","name":"spr_tree","at":{"xy":[46,40],"anchor":"origin"}}
    ]));
    let plan = f.edit(&req);
    assert_eq!(plan["review"]["checked"], 5);
    let flags = plan["review"]["findings"].as_array().unwrap();
    assert!(flags.iter().any(|a| a["code"] == "underwater"));
    assert!(flags.iter().any(|a| a["code"] == "spawn_overlap"));
    assert_eq!(f.bytes(), before);
    f.apply(&req);
    let q = f.query();
    let o = &q["objects"];
    for (id, z) in [(1, 0.), (3, -1.), (4, 0.2), (5, 3.), (6, 0.)] {
        close(&o[id]["position"][2], z);
    }
    let after = f.bytes();
    assert_eq!(&after[after.len() - 240..], &before[before.len() - 240..]);
}
#[test]
fn line_is_atomic_and_preview_is_read_only() {
    let f = Fixture::new();
    f.terrain(-1.);
    let before = f.bytes();
    for (y, n) in [(40, 3), (46, 1), (46, 1001)] {
        f.reject(
            json!([{"op":"line","kind":"flora","name":"pine","from":[36,y],"to":[44,y],"count":n}]),
        );
    }
    let req=f.request(json!([{"op":"line","kind":"flora","name":"pine","from":[36,46],"to":[44,46],"count":3,"yaw":90.}]));
    let res = f.invoke(
        &["edit", "scn_test", "--request", &req, "--out", "line.html"],
        true,
    );
    assert_eq!(res["after"], 6);
    assert_eq!(res["preview"]["pending"], true);
    assert_eq!(res["surface"], res["preview"]["surface"]);
    let preview = fs::read_to_string(f.0.path().join("line.html")).unwrap();
    assert!(preview.contains("原场景") && preview.contains("草稿"));
    let data = payload(&preview);
    assert_eq!(data["insertedBy"], json!([[0, 0], [0, 1], [0, 2]]));
    let reproduced = f.edit(&data["request"].to_string());
    assert_eq!(reproduced["token"], res["token"]);
    assert!(!preview.contains(res["token"].as_str().unwrap()));
    for (n, x) in [36., 40., 44.].into_iter().enumerate() {
        let item = &res["changes"][n]["after"];
        for (j, value) in [x, 46., 0.].into_iter().enumerate() {
            close(&item["position"][j], value);
        }
        close(&item["rotation"][1], 1.);
    }
    assert_eq!(f.bytes(), before);
    assert!(!f.0.path().join(".oh-my-scene").exists());
    f.invoke(
        &["view", "scn_test", "--out", "bad.html", "--focus", "3"],
        false,
    );
    assert!(!f.0.path().join("bad.html").exists());
}
// ---- 故意使用不同的行宽，区分按坐标叠加、拉伸和直接拼接 ----
fn check_grid_conflict(f: &Fixture, w: u32, h: u32) {
    let surface = &f.query()["surface"];
    assert_eq!(surface["available"], false);
    assert_eq!(surface["preview_only"], true);
    assert_eq!(surface["grid"], json!([101, 102]));
    assert_eq!(surface["sco_grid"], json!([w, h]));
    let audit = f.invoke(&["check", "--terrain"], true);
    assert_eq!(audit["surface"]["available"], 0);
    assert_eq!(audit["surface"]["preview_only"], 1);
    assert_eq!(audit["surface"]["issues"][0]["preview_only"], true);
    f.invoke(
        &["view", "scn_test", "--map-only", "--out", "overlap.html"],
        true,
    );
    let data = payload(&fs::read_to_string(f.0.path().join("overlap.html")).unwrap());
    assert_eq!(&data["surface"], surface);
    check_overlay(&data["ground"]);
}
fn check_overlay(g: &Value) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let cell = 20 * 101 + 20usize;
    assert_eq!(g["z"].as_array().unwrap().len(), 101 * 102);
    close(&g["z"][cell], -1.);
    close(&g["z"][cell + 1], 0.);
    let layer = g["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "pebbles")
        .unwrap();
    let mask = STANDARD.decode(layer["weights"].as_str().unwrap()).unwrap();
    assert_eq!(mask.len(), 101 * 102);
    assert_eq!(&mask[cell..cell + 4], &[255, 0, 0, 255]);
    assert_eq!(mask.iter().filter(|&&a| a > 0).count(), 2);
}
fn check_untrusted_heights(f: &Fixture) {
    let probe = f.invoke(&["probe", "scn_test", "80", "80"], true);
    assert!(probe["ground_z"].is_null() && probe["water_depth"].is_null());
    f.invoke(&["mesh", "scn_test", "--terrain"], false);
    f.reject(json!([{"op":"entry","number":0,"at":[80,80]}]));
    f.reject(json!([{"op":"terrain.paint","center":[80,80],"radius":4,"material":"path"}]));
    f.reject(json!([{"op":"navmesh.rebuild","region":"entire_scene","step":2}]));
    f.reject(json!([{"op":"terrain.generate","set":{"hill_height":35}}]));
}
#[test]
fn mismatched_grids_render_by_xy_without_granting_editable_ground() {
    for (w, h) in [(117, 114), (61, 70), (117, 70)] {
        let f = Fixture::new();
        f.terrain_grid(-1., w, h);
        let table = f.0.path().join("scenes.txt");
        let row = "scn_test test 256 none none 0 0 100 100 -100 0x000000023000000000065192000000000000000000000000\n";
        fs::write(&table, row).unwrap();
        let before = f.bytes();
        check_grid_conflict(&f, w, h);
        check_untrusted_heights(&f);
        assert_eq!(f.bytes(), before);
        assert_eq!(fs::read_to_string(table).unwrap(), row);
    }
}
#[test]
fn unavailable_land_never_supplies_a_fake_height() {
    let f = Fixture::new();
    f.declare(256);
    let audit = f.invoke(&["check", "--terrain"], true);
    assert_eq!(audit["surface"]["sources"]["fixed"], 1);
    assert_eq!(audit["surface"]["issues"][0]["scene"], "scn_test");
    assert_eq!(audit["surface"]["preview_only"], 0);
    assert!(
        f.query()["surface"]["reason"]
            .as_str()
            .unwrap()
            .contains("不符")
    );
    f.terrain(-1.);
    let audit = f.invoke(&["check", "--terrain"], true);
    assert_eq!(audit["surface"]["with_water"], 1);
    assert_eq!(audit["surface"]["available"], 1);
    assert_eq!(audit["surface"]["issues"], json!([]));
    for flags in [257, 768, 0] {
        f.declare(flags);
        let q = f.invoke(&["probe", "scn_test", "1", "2"], true);
        assert!(q["ground_z"].is_null() && q["water_depth"].is_null());
        close(&q["nav_face_z"][0][1], 3.);
        f.reject(json!([{"op":"entry","number":0,"at":[1,2]}]));
    }
    let bad = Fixture::new();
    bad.terrain(f32::NAN);
    bad.invoke(&["inspect", "scn_test"], false);
}
#[test]
fn old_index_is_preserved_except_on_explicit_reindex_or_new_copy() {
    let f = Fixture::new();
    let a = f.invoke(&["inspect", "scn_test", "--conflicts"], true);
    assert_eq!(a["matches"], 1);
    assert_eq!(a["objects"][0]["binding"], "by_name");
    let req = f.request(json!([{"op":"duplicate","id":2,"at":[0,0,0]}]));
    f.apply(&req);
    let q = f.query();
    assert_eq!(q["objects"][2]["index"], 0);
    assert_eq!(q["objects"][3]["index"], 1);
    let req = f.request(json!([{"op":"reindex","id":2}]));
    let old = f.bytes();
    f.apply(&req);
    let current = f.bytes();
    assert_eq!(current.len(), old.len());
    assert_eq!(
        current.iter().zip(old).filter(|(a, b)| **a != *b).count(),
        1
    );
    assert_eq!(f.query()["conflicts"], 0);
}
#[test]
fn translated_titles_do_not_change_scene_identity() {
    let f = Fixture::new();
    let before = f.query();
    let lang = f.0.path().join("languages/cns");
    fs::create_dir_all(&lang).unwrap();
    fs::write(lang.join("parties.csv"), "p_test|江 户\n").unwrap();
    let matches = f.invoke(&["list", "江户"], true);
    assert_eq!(matches[0]["scene"], "scn_test");
    assert_eq!(matches[0]["title"], "江户");
    assert_eq!(before["revision"], f.query()["revision"]);
}

// ---- 两层水平三角面。模型本身与场景实例分别测试，避免错误共享局部坐标 ----
#[derive(Default)]
struct TestBrf(Vec<u8>);
impl TestBrf {
    fn words(&mut self, words: &[u32]) {
        self.0.extend(words.iter().flat_map(|n| n.to_le_bytes()));
    }
    fn name(&mut self, s: &str) {
        self.words(&[s.len() as u32]);
        self.0.extend(s.as_bytes());
    }
    fn room(&mut self) {
        self.name("rfver");
        self.words(&[1]);
        self.name("mesh");
        self.words(&[1]);
        self.name("tree");
        self.words(&[0]);
        self.name("stone");
        self.words(&[6]);
        for z in [0.5_f32, 3.5] {
            for p in [[0., 0., z], [6., 0., z], [0., 6., z]] {
                self.words(&p.map(f32::to_bits));
            }
        }
        self.words(&[0, 0, 6]);
        for i in 0..6 {
            self.words(&[i, 0xffff_ffff, 0, 0, 1f32.to_bits(), 0, 0]);
        }
        self.words(&[2, 0, 1, 2, 3, 4, 5]);
        self.name("end");
    }
}
fn room() -> Fixture {
    let f = Fixture::new();
    let dir = f.0.path();
    for path in ["Resource", "Textures", "CommonRes"] {
        fs::create_dir(dir.join(path)).unwrap();
    }
    fs::write(dir.join("module.ini"), "load_mod_resource = room\n").unwrap();
    fs::write(
        dir.join("scenes.txt"),
        "scn_test test 1 tree none 0 0 10 10 -100 0\n",
    )
    .unwrap();
    let mut brf = TestBrf::default();
    brf.room();
    fs::write(dir.join("Resource/room.brf"), brf.0).unwrap();
    f
}
#[test]
fn multi_level_support_and_ambiguous_floors() {
    let f = room();
    let p = f.invoke(
        &["probe", "scn_test", "1", "2", "--model", "interior"],
        true,
    );
    assert!(p["ground_z"].is_null());
    assert_eq!(p["model_hits"].as_array().unwrap().len(), 2);
    close(&p["model_hits"][0]["z"], 0.5);
    close(&p["model_hits"][1]["z"], 3.5);
    let p = f.invoke(
        &[
            "probe",
            "scn_test",
            "--model",
            "2",
            "--points",
            "[[2,3],[10,10]]",
        ],
        true,
    );
    assert_eq!(p["model"], 2);
    close(&p["points"][0]["model_hits"][1]["z"], 6.5);
    assert_eq!(p["points"][1]["model_hits"], json!([]));
    let at = json!({"xy":[2,3],"surface":"model","model":2,"near_z":6.49});
    let ops = json!([{"op":"place","name":"spr_tree","scale":[1,1,2],"at":at}]);
    let plan = f.edit(&f.request(ops.clone()));
    close(&plan["changes"][0]["after"]["position"][2], 5.5);
    assert_eq!(plan["changes"][0]["support"], 2);
    for bad in [
        json!({"xy":[2,3],"surface":"model","model":2}),
        json!({"xy":[2,3],"surface":"model","model":2,"near_z":5}),
        json!({"xy":[2,3],"surface":"model","model":5,"near_z":5}),
        json!({"xy":[10,10],"surface":"model","model":2}),
        json!({"xy":[1,2],"surface":"model"}),
        json!({"xy":[1,2],"surface":"nav","model":2}),
        json!({"xy":[1,2],"surface":"nav","near_z":1}),
    ] {
        f.reject(json!([{"op":"place","name":"spr_tree","at":bad}]));
    }
    f.reject(json!([ops[0],{"op":"remove","id":2}]));
    f.reject(json!([{"op":"move","id":2,"at":[3,4,5]},ops[0]]));
    let place = json!({"op":"entry","number":55,"at":{"xy":[1,1],"surface":"model","model":"interior","near_z":0.48}});
    let req = f.request(json!([place]));
    let plan = f.edit(&req);
    assert_eq!(plan["changes"][0]["support"], "interior");
    close(&plan["changes"][0]["after"]["position"][2], 0.5);
    assert!(
        !plan["review"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["code"] == "unknown_ground")
    );
}
#[test]
fn rotated_scaled_support_and_original_ids() {
    let f = room();
    let req = f.request(json!([{"op":"move","id":2,"at":[10,20,30],"scale":[2,2,2],"yaw":90.}]));
    f.apply(&req);
    let p = f.invoke(&["probe", "scn_test", "9", "21", "--model", "2"], true);
    close(&p["model_hits"][0]["z"], 31.);
    close(&p["model_hits"][1]["z"], 37.);
    let req = f.request(json!([
        {"op":"remove","id":0},
        {"op":"move","id":1,"by":[0,0,2]},
        {"op":"entry","number":30,"at":{"xy":[9,21],"surface":"model","model":2,"near_z":37.}}
    ]));
    let before = f.bytes();
    let plan = f.invoke(
        &["edit", "scn_test", "--request", &req, "--out", "test.html"],
        true,
    );
    assert_eq!(plan["changes"][2]["new_id"], 2);
    let html = fs::read_to_string(f.0.path().join("test.html")).unwrap();
    let data = payload(&html);
    assert_eq!(data["originalIds"], json!([1, 2, null]));
    assert_eq!(data["insertedBy"], json!([[2, 0]]));
    assert_eq!(f.edit(&data["request"].to_string())["token"], plan["token"]);
    assert_eq!(before, f.bytes());
}
