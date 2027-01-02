/*
 * [INPUT]: 合成临时 MOD、实际 CLI、独立工作簿和真实碰撞三角面
 * [OUTPUT]: 路线净空、植被变体碰撞与缺失、编号和地形缺失、历史身份、证据失效和只读回归
 * [POS]: 不依赖游戏资源的端到端验收
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
type Tri = [[f32; 3]; 3];
fn plane(x0: f32, y0: f32, x1: f32, y1: f32, z: f32) -> Vec<Tri> {
    vec![
        [[x0, y0, z], [x1, y0, z], [x1, y1, z]],
        [[x0, y0, z], [x1, y1, z], [x0, y1, z]],
    ]
}
fn wall(x: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> Vec<Tri> {
    vec![
        [[x, y0, z0], [x, y1, z0], [x, y1, z1]],
        [[x, y0, z0], [x, y1, z1], [x, y0, z1]],
    ]
}
fn bank(floor: &[Tri], obstacle: &[Tri]) -> Vec<u8> {
    let mut b = TestBrf::default();
    b.name("body");
    b.words(&[2]);
    for (name, tris) in [("bo_floor", floor), ("bo_obstacle", obstacle)] {
        b.name(name);
        b.name("composite");
        b.words(&[tris.len() as u32]);
        for t in tris {
            b.name("face");
            b.words(&[3]);
            for p in t {
                b.words(&p.map(f32::to_bits));
            }
            b.words(&[0]);
        }
    }
    b.name("end");
    b.0
}
fn fixture(floor: &[Tri], obstacle: &[Tri]) -> Fixture {
    let f = Fixture::new();
    let root = f.0.path();
    for d in ["Resource", "CommonRes", "Textures"] {
        fs::create_dir(root.join(d)).unwrap();
    }
    fs::write(root.join("module.ini"), "load_mod_resource=checks\n").unwrap();
    fs::write(root.join("Resource/checks.brf"), bank(floor, obstacle)).unwrap();
    fs::write(root.join("scene_props.txt"),"scene_propsfile version 1\n2\nspr_floor 0 0 0 bo_floor 0\nspr_obstacle 0 0 0 bo_obstacle 0\n").unwrap();
    fs::write(
        root.join("scenes.txt"),
        "scn_test test 0 none none 0 0 10 10 -3 0\n",
    )
    .unwrap();
    let mut data = vec![];
    for n in [-717i32, 4, 2] {
        data.extend(n.to_le_bytes());
    }
    for (index, name) in ["spr_floor", "spr_obstacle"].into_iter().enumerate() {
        let start = data.len();
        record(&mut data, 0, name, 0);
        data[start + 4..start + 8].copy_from_slice(&(index as u32).to_le_bytes());
        data[start + 48..start + 60].fill(0);
    }
    for n in [12i32, 0, 0, 0] {
        data.extend(n.to_le_bytes());
    }
    fs::write(f.scene(), data).unwrap();
    f
}
fn tab(f: &Fixture) -> String {
    f.invoke(
        &[
            "--game",
            f.0.path().to_str().unwrap(),
            "draft",
            "new",
            "scn_test",
        ],
        true,
    )["id"]
        .as_str()
        .unwrap()
        .into()
}
fn spec(z: f32) -> Value {
    json!({"schema_version":1,"routes":[{"name":"whole_route","waypoints":[[-4,0,z],[4,0,z]]}],"constraints":[{"kind":"uniform_scale","object":0,"expected_name":"spr_floor"}]})
}
fn verify(f: &Fixture, id: &str, s: &Value) -> Value {
    f.invoke(&["draft", "verify", id, "--checks", &s.to_string()], true)
}
#[test]
fn verification_whole_routes_and_actual_open_door() {
    let floor = plane(-8., -8., 8., 8., 0.);
    let mut door = wall(0., -8., -0.5, 0., 4.);
    door.extend(wall(0., 0.5, 8., 0., 4.));
    door.extend(wall(0., -0.5, 0.5, 2.5, 4.));
    let f = fixture(&floor, &door);
    let before = f.bytes();
    let id = tab(&f);
    let good = verify(&f, &id, &spec(0.));
    assert_eq!(good["status"], "PASS", "{good}");
    assert_eq!(good["routes"][0]["reverse"]["status"], "PASS");
    assert!(good["routes"][0]["forward"]["samples"].as_u64().unwrap() > 40);
    let out = f.0.path().join("actual.html");
    let preview = f.invoke(
        &["draft", "render", &id, "--out", out.to_str().unwrap()],
        true,
    );
    assert_eq!(preview["content_identity"], good["identity"]["content"]);
    assert_eq!(preview["draft_identity"], good["identity"]["draft"]);
    let data = payload(&fs::read_to_string(out).unwrap());
    assert_eq!(data["content_identity"], good["identity"]["content"]);
    let inspect = f.invoke(&["draft", "inspect", &id], true);
    assert_eq!(inspect["content_identity"], good["identity"]["content"]);
    let show = f.invoke(&["draft", "show", &id], true);
    assert_eq!(show["content_identity"], good["identity"]["content"]);
    assert_eq!(before, f.bytes());
    fs::write(
        f.0.path().join("Resource/checks.brf"),
        bank(&floor, &wall(0., -8., 8., 0., 4.)),
    )
    .unwrap();
    let blocked = verify(&f, &id, &spec(0.));
    assert_eq!(blocked["status"], "FAIL", "{blocked}");
    assert_eq!(
        blocked["routes"][0]["forward"]["failure"]["reason"],
        "body_collision"
    );
    assert_eq!(blocked["routes"][0]["forward"]["failure"]["object"], 1);
    assert_eq!(blocked["routes"][0]["reverse"]["status"], "FAIL");
    assert_eq!(before, f.bytes());
}
#[test]
fn verification_selects_requested_floor_and_checks_headroom() {
    let mut floors = plane(-8., -8., 8., 8., 0.);
    floors.extend(plane(-8., -8., 8., 8., 4.));
    let f = fixture(&floors, &plane(-8., -8., 8., 8., 1.3));
    let id = tab(&f);
    let low = verify(&f, &id, &spec(0.));
    assert_eq!(low["status"], "FAIL", "{low}");
    assert_eq!(
        low["routes"][0]["forward"]["failure"]["reason"],
        "body_collision"
    );
    let high = verify(&f, &id, &spec(4.));
    assert_eq!(high["status"], "PASS", "{high}");
    let missing = verify(&f, &id, &spec(8.));
    assert_eq!(missing["status"], "FAIL");
    assert_eq!(
        missing["routes"][0]["forward"]["failure"]["reason"],
        "unsupported_or_steep"
    );
}
#[test]
fn verification_stair_landing_and_low_ceiling_regressions() {
    let mut stairs = vec![];
    for i in 0..9 {
        stairs.extend(plane(
            i as f32 - 4.,
            -2.,
            i as f32 - 3.,
            2.,
            i as f32 * 0.18,
        ));
    }
    let f = fixture(&stairs, &plane(-8., 6., 8., 8., 9.));
    let id = tab(&f);
    let mut q = spec(0.);
    q["routes"][0]["waypoints"] = json!([[-3.5, 0, 0], [4.5, 0, 1.44]]);
    let pass = verify(&f, &id, &q);
    assert_eq!(pass["status"], "PASS", "{pass}");
    assert_eq!(pass["routes"][0]["reverse"]["status"], "PASS");
    fs::write(
        f.0.path().join("Resource/checks.brf"),
        bank(&stairs, &plane(3., -2., 5., 2., 2.8)),
    )
    .unwrap();
    let fail = verify(&f, &id, &q);
    assert_eq!(fail["status"], "FAIL", "{fail}");
    assert_eq!(
        fail["routes"][0]["forward"]["failure"]["reason"],
        "body_collision"
    );
}
#[test]
fn verification_constraints_and_missing_collision_are_not_passes() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 0.));
    let id = tab(&f);
    let q = json!({"schema_version":1,"constraints":[{"kind":"region","object":1,"expected_name":"spr_obstacle","min":[-1,-1,2],"max":[1,1,4]},{"kind":"uniform_scale","object":0}]});
    assert_eq!(
        verify(&f, &id, &q)["constraints"][0]["reason"],
        "outside_region"
    );
    let request = f.request(json!([{"op":"move","id":0,"by":[0,0,0],"scale":[1,1,0.5]}]));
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
    let scaled = verify(&f, &id, &q);
    assert_eq!(scaled["constraints"][1]["reason"], "non_uniform_scale");
    let id2 = tab(&f);
    let props = f.0.path().join("scene_props.txt");
    fs::write(props,"scene_propsfile version 1\n2\nspr_floor 0 0 0 bo_floor 0\nspr_obstacle 0 0 0 bo_missing 0\n").unwrap();
    let incomplete = verify(&f, &id2, &spec(0.));
    assert_eq!(incomplete["status"], "INCOMPLETE", "{incomplete}");
    assert!(
        incomplete["unresolved"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().starts_with("collision:1:"))
    );
}
#[test]
fn verification_uses_flora_variant_collisions_and_reports_unknown_bodies() {
    for doubled in [false, true] {
        for (variant, expected) in [
            (0, "PASS"),
            (1, "FAIL"),
            (2, "PASS"),
            (3, "INCOMPLETE"),
            (4, "INCOMPLETE"),
            (5, "INCOMPLETE"),
        ] {
            let f = fixture(&plane(-8., -8., 8., 8., 0.), &wall(0., -8., 8., 0., 4.));
            let mut flora = String::from("1\npine 0 5\n");
            for row in ["0 bo_floor", "0 bo_obstacle", "0 0", "0 bo_missing", "0"] {
                flora.push_str(row);
                flora.push('\n');
                if doubled {
                    flora.push_str(" 0 0 0 0\n");
                }
            }
            fs::write(f.0.path().join("flora_kinds.txt"), flora).unwrap();
            let mut bytes = vec![];
            for n in [-717i32, 4, 2] {
                bytes.extend(n.to_le_bytes());
            }
            for (kind, name, number) in [(0, "spr_floor", 0), (4, "pine", variant)] {
                let start = bytes.len();
                record(&mut bytes, kind, name, number);
                bytes[start + 48..start + 60].fill(0);
            }
            for n in [12i32, 0, 0, 0] {
                bytes.extend(n.to_le_bytes());
            }
            fs::write(f.scene(), &bytes).unwrap();
            let id = tab(&f);
            let result = verify(&f, &id, &spec(0.));
            assert_eq!(
                result["status"], expected,
                "variant={variant}, doubled={doubled}: {result}"
            );
            assert_eq!(
                result["routes"][0]["forward"]["status"], expected,
                "{result}"
            );
            assert_eq!(
                result["routes"][0]["reverse"]["status"], expected,
                "{result}"
            );
            if expected == "FAIL" {
                assert_eq!(
                    result["routes"][0]["forward"]["failure"]["reason"],
                    "body_collision"
                );
                assert_eq!(result["routes"][0]["forward"]["failure"]["object"], 1);
            }
            assert_eq!(
                result["unresolved"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str().unwrap().starts_with("collision:1:")),
                expected == "INCOMPLETE",
                "{result}"
            );
            if !doubled && variant <= 2 {
                let out = f.0.path().join("flora.html");
                f.invoke(
                    &["draft", "render", &id, "--out", out.to_str().unwrap()],
                    true,
                );
                let preview = payload(&fs::read_to_string(out).unwrap());
                let body = ["bo_floor", "bo_obstacle", "0"][variant as usize];
                assert_eq!(preview["original"][1]["body"], body);
                if variant != 2 {
                    assert!(preview["bodies"][body].is_object());
                }
            }
            assert_eq!(f.bytes(), bytes);
        }
    }
}
#[test]
fn verification_report_content_freshness_and_read_only_output() {
    let floor = plane(-8., -8., 8., 8., 0.);
    let unused = plane(-8., 6., 8., 8., 3.);
    let f = fixture(&floor, &unused);
    fs::write(f.0.path().join("Textures/existing.dds"), b"aaaa").unwrap();
    let id = tab(&f);
    let q = spec(0.);
    let before = f.bytes();
    let report = f.0.path().join("evidence.json");
    let checks = f.0.path().join("checks.json");
    fs::write(&checks, q.to_string()).unwrap();
    let old = f.invoke(
        &[
            "draft",
            "verify",
            &id,
            "--checks",
            &format!("@{}", checks.display()),
            "--out",
            "evidence.json",
        ],
        true,
    );
    let compare = |spec: &Value| {
        f.invoke(
            &[
                "draft",
                "verify",
                &id,
                "--checks",
                &spec.to_string(),
                "--against",
                report.to_str().unwrap(),
            ],
            true,
        )
    };
    assert_eq!(compare(&q)["freshness"]["status"], "CURRENT");
    let mut previous_checker = old.clone();
    previous_checker["checker"] = json!("static-route-box-v1");
    fs::write(&report, previous_checker.to_string()).unwrap();
    assert_eq!(
        compare(&q)["freshness"]["reasons"],
        json!(["checker_changed"])
    );
    fs::write(&report, old.to_string()).unwrap();
    fs::write(f.0.path().join("Textures/existing.dds"), b"bbbb").unwrap();
    assert_eq!(
        compare(&q)["freshness"]["reasons"],
        json!(["resources_changed"])
    );
    fs::write(f.0.path().join("Textures/existing.dds"), b"aaaa").unwrap();
    assert_eq!(compare(&q)["freshness"]["status"], "CURRENT");
    f.invoke(
        &[
            "draft",
            "verify",
            &id,
            "--checks",
            &q.to_string(),
            "--out",
            report.to_str().unwrap(),
        ],
        false,
    );
    assert_eq!(
        fs::read_to_string(&report)
            .unwrap()
            .parse::<Value>()
            .unwrap(),
        old
    );
    for mutate in 0..3 {
        let mut malformed = old.clone();
        match mutate {
            0 => malformed["checks_hash"] = json!("z".repeat(64)),
            1 => malformed["identity"]["content"]["scene_hash"] = json!("0".repeat(64)),
            _ => malformed["status"] = json!("FAIL"),
        }
        fs::write(&report, malformed.to_string()).unwrap();
        f.invoke(
            &[
                "draft",
                "verify",
                &id,
                "--checks",
                &q.to_string(),
                "--against",
                report.to_str().unwrap(),
            ],
            false,
        );
    }
    let mut altered = old.clone();
    altered["routes"][0]["forward"]["samples"] = json!(1);
    fs::write(&report, altered.to_string()).unwrap();
    assert_eq!(
        compare(&q)["freshness"]["reasons"],
        json!(["results_changed"])
    );
    fs::write(&report, old.to_string()).unwrap();
    let mut changed = q.clone();
    changed["routes"][0]["max_slope"] = json!(40.);
    assert_eq!(
        compare(&changed)["freshness"]["reasons"],
        json!(["checks_changed"])
    );
    fs::write(f.0.path().join("Textures/unused.dds"), b"aaaa").unwrap();
    assert_eq!(
        compare(&q)["freshness"]["reasons"],
        json!(["resources_changed"])
    );
    fs::remove_file(f.0.path().join("Textures/unused.dds")).unwrap();
    let mut other = unused.clone();
    other[0][0][2] += 0.1;
    fs::write(f.0.path().join("Resource/checks.brf"), bank(&floor, &other)).unwrap();
    assert_eq!(compare(&q)["freshness"]["status"], "STALE");
    fs::write(
        f.0.path().join("Resource/checks.brf"),
        bank(&floor, &unused),
    )
    .unwrap();
    let req = f.request(json!([{"op":"move","id":1,"by":[0,0,0.1]}]));
    f.invoke(
        &["draft", "save", &id, "--version", "1", "--request", &req],
        true,
    );
    let moved = compare(&q);
    assert_eq!(moved["freshness"]["status"], "STALE");
    assert!(
        moved["freshness"]["reasons"]
            .as_array()
            .unwrap()
            .contains(&json!("draft_changed"))
    );
    assert_ne!(moved["identity"]["content"], old["identity"]["content"]);
    let id2 = f.invoke(
        &[
            "--game",
            f.0.path().to_str().unwrap(),
            "--water-level",
            "5",
            "draft",
            "new",
            "scn_test",
        ],
        true,
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let water = f.invoke(
        &[
            "draft",
            "verify",
            &id2,
            "--checks",
            &q.to_string(),
            "--against",
            report.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(water["freshness"]["status"], "STALE");
    assert_eq!(water["identity"]["content"]["water_level"], 5.);
    assert_eq!(before, f.bytes());
    assert!(!f.0.path().join(".oh-my-scene").exists());
    fs::write(&report, "{\"schema_version\":1}").unwrap();
    f.invoke(
        &[
            "draft",
            "verify",
            &id2,
            "--checks",
            &q.to_string(),
            "--against",
            report.to_str().unwrap(),
        ],
        false,
    );
}
#[test]
fn verification_uniform_scale_checks_effective_basis_and_shear() {
    for (matrix, expected) in [
        ([2f32, 0., 0., 0., 1., 0., 0., 0., 1.], "FAIL"),
        ([1., 0., 0., 0.6, 0.8, 0., 0., 0., 1.], "FAIL"),
        ([0., 2., 0., -2., 0., 0., 0., 0., 2.], "PASS"),
    ] {
        let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
        let mut data = f.bytes();
        for (i, v) in matrix.into_iter().enumerate() {
            data[24 + i * 4..28 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        fs::write(f.scene(), data).unwrap();
        let id = tab(&f);
        let q = json!({"schema_version":1,"constraints":[{"kind":"uniform_scale","object":0}]});
        let report = verify(&f, &id, &q);
        assert_eq!(report["status"], expected, "{report}");
        if expected == "FAIL" {
            assert_eq!(report["constraints"][0]["reason"], "non_uniform_scale");
        }
    }
}
#[test]
fn verification_missing_material_texture_and_sequence_frames_are_incomplete() {
    let floor = plane(-8., -8., 8., 8., 0.);
    let unused = plane(-8., 6., 8., 8., 3.);
    let f = fixture(&floor, &unused);
    fs::write(f.0.path().join("scene_props.txt"), "scene_propsfile version 1\n2\nspr_floor 0 0 tree bo_floor 0\nspr_obstacle 0 0 0 bo_obstacle 0\n").unwrap();
    let bank_with = |material: bool, sequence: bool| {
        let mut b = TestBrf::default();
        b.room();
        b.0.truncate(b.0.len() - 7);
        let bodies = bank(&floor, &unused);
        b.0.extend(&bodies[..bodies.len() - 7]);
        if material {
            b.name("material");
            b.words(&[1]);
            b.name("stone");
            b.words(&[0]);
            b.name("shader");
            for name in ["diffuse", "none", "0", "", "none"] {
                b.name(name);
            }
            b.words(&[0; 4]);
        }
        if sequence {
            b.name("texture");
            b.words(&[1]);
            b.name("diffuse");
            b.words(&[1 << 24]);
        }
        b.name("end");
        b.0
    };
    let resource = f.0.path().join("Resource/checks.brf");
    fs::write(&resource, bank_with(false, false)).unwrap();
    let id = tab(&f);
    let missing_material = verify(&f, &id, &spec(0.));
    assert_eq!(
        missing_material["status"], "INCOMPLETE",
        "{missing_material}"
    );
    assert!(
        missing_material["unresolved"]
            .as_array()
            .unwrap()
            .contains(&json!("material:tree:stone"))
    );
    fs::write(&resource, bank_with(true, false)).unwrap();
    let missing_texture = verify(&f, &id, &spec(0.));
    assert_eq!(missing_texture["status"], "INCOMPLETE");
    assert!(
        missing_texture["unresolved"]
            .as_array()
            .unwrap()
            .contains(&json!("texture:tree:diffuse"))
    );
    fs::write(
        f.0.path().join("Textures/diffuse.dds"),
        b"present_without_decoding",
    )
    .unwrap();
    assert_eq!(verify(&f, &id, &spec(0.))["status"], "PASS");
    fs::write(&resource, bank_with(true, true)).unwrap();
    for i in 0..3 {
        fs::write(
            f.0.path().join(format!("Textures/diffuse_{i}.dds")),
            b"present",
        )
        .unwrap();
    }
    let missing_frame = verify(&f, &id, &spec(0.));
    assert_eq!(missing_frame["status"], "INCOMPLETE");
    assert!(
        missing_frame["unresolved"]
            .as_array()
            .unwrap()
            .contains(&json!("texture:tree:diffuse_3"))
    );
    fs::write(f.0.path().join("Textures/diffuse_3.dds"), b"present").unwrap();
    assert_eq!(verify(&f, &id, &spec(0.))["status"], "PASS");
    fs::write(
        f.0.path().join("module.ini"),
        "load_mod_resource=checks\nload_mod_resource=absent\n",
    )
    .unwrap();
    let missing_archive = verify(&f, &id, &spec(0.));
    assert_eq!(missing_archive["status"], "INCOMPLETE");
    assert!(
        missing_archive["unresolved"]
            .as_array()
            .unwrap()
            .contains(&json!("Resource/absent.brf"))
    );
}
#[test]
fn verification_terrain_heightmap_invalidates_previous_evidence() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
    f.declare(256);
    let mut data = f.bytes();
    for n in [0xff4ad1a6u32, 12, 0, 41, 41] {
        data.extend(n.to_le_bytes());
    }
    fs::write(f.scene(), data).unwrap();
    let before = f.bytes();
    let id = tab(&f);
    let q = json!({"schema_version":1,"constraints":[{"kind":"uniform_scale","object":0}]});
    let report = f.0.path().join("terrain-evidence.json");
    let old = f.invoke(
        &[
            "draft",
            "verify",
            &id,
            "--checks",
            &q.to_string(),
            "--out",
            report.to_str().unwrap(),
        ],
        true,
    );
    let req = f.request(
        json!([{"op":"terrain.heightmap","grid":[41,41],"step":2,"heights":vec![4.;41*41]}]),
    );
    f.invoke(
        &["draft", "save", &id, "--version", "1", "--request", &req],
        true,
    );
    let changed = f.invoke(
        &[
            "draft",
            "verify",
            &id,
            "--checks",
            &q.to_string(),
            "--against",
            report.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(changed["freshness"]["status"], "STALE");
    assert_eq!(
        changed["freshness"]["reasons"],
        json!(["scene_content_changed", "draft_changed"])
    );
    assert_ne!(
        changed["identity"]["content"]["scene_hash"],
        old["identity"]["content"]["scene_hash"]
    );
    assert_eq!(
        changed["identity"]["content"]["source_revision"],
        old["identity"]["content"]["source_revision"]
    );
    let preview = f.invoke(
        &["draft", "render", &id, "--out", "terrain-preview.html"],
        true,
    );
    assert_eq!(preview["content_identity"], changed["identity"]["content"]);
    assert_eq!(before, f.bytes());
}
#[test]
fn verification_invalid_specs_are_rejected() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
    let id = tab(&f);
    let q = spec(0.);
    let mut invalid = vec![
        json!({"schema_version":1}),
        json!({"schema_version":2,"routes":q["routes"]}),
        json!({"schema_version":1,"routes":q["routes"],"typo":1}),
    ];
    for (key, value) in [
        ("waypoints", json!([[0, 0, 0]])),
        ("radius", json!(-1)),
        ("sample_spacing", json!(10)),
        ("max_step", json!(100)),
        ("height", json!(0)),
        ("typo", json!(1)),
        ("waypoints", json!([[0, 0, 0], [0, 0, 0]])),
    ] {
        let mut x = q.clone();
        x["routes"][0][key] = value;
        invalid.push(x);
    }
    let mut duplicate = q.clone();
    duplicate["routes"] = json!([q["routes"][0], q["routes"][0]]);
    invalid.push(duplicate);
    for x in invalid {
        f.invoke(&["draft", "verify", &id, "--checks", &x.to_string()], false);
    }
}

#[test]
fn verification_accepts_non_utf8_ini_comments_and_hashes_original_bytes() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
    let id = tab(&f);
    let before = verify(&f, &id, &spec(0.));
    fs::write(
        f.0.path().join("module.ini"),
        b"load_mod_resource=checks # caf\xe9\n",
    )
    .unwrap();
    let after = verify(&f, &id, &spec(0.));
    assert_eq!(after["status"], "PASS", "{after}");
    assert_ne!(
        before["resource_fingerprint"],
        after["resource_fingerprint"]
    );
}

#[test]
fn verification_requires_exact_object_binding_and_fixed_terrain() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
    let id = tab(&f);
    assert_eq!(verify(&f, &id, &spec(0.))["status"], "PASS");
    let mut data = f.bytes();
    data[16..20].copy_from_slice(&1u32.to_le_bytes());
    fs::write(f.scene(), &data).unwrap();
    let stale = verify(&f, &id, &spec(0.));
    assert_eq!(stale["status"], "INCOMPLETE", "{stale}");
    assert!(
        stale["unresolved"]
            .as_array()
            .unwrap()
            .contains(&json!("binding:0:by_name"))
    );
    let req = f.request(json!([{"op":"reindex","id":0}]));
    f.invoke(
        &["draft", "save", &id, "--version", "1", "--request", &req],
        true,
    );
    assert_eq!(verify(&f, &id, &spec(0.))["status"], "PASS");
    data[16..20].copy_from_slice(&0u32.to_le_bytes());
    for n in [0xff4ad1a6u32, 12, 0, 2, 2] {
        data.extend(n.to_le_bytes());
    }
    fs::write(f.scene(), data).unwrap();
    f.declare(256);
    let id = tab(&f);
    let q = json!({"schema_version":1,"constraints":[{"kind":"uniform_scale","object":0}]});
    let missing = verify(&f, &id, &q);
    assert_eq!(missing["status"], "INCOMPLETE", "{missing}");
    assert!(
        missing["unresolved"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().starts_with("terrain:"))
    );
}

#[test]
fn verification_random_terrain_is_incomplete_but_no_terrain_is_valid() {
    for (flags, status) in [(0, "PASS"), (256 | 512, "INCOMPLETE")] {
        let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
        f.declare(flags);
        let id = tab(&f);
        let result = verify(&f, &id, &spec(0.));
        assert_eq!(result["status"], status, "{result}");
        assert_eq!(result["routes"][0]["forward"]["status"], "PASS");
        assert_eq!(
            result["unresolved"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| { value.as_str().unwrap().starts_with("terrain:") }),
            flags != 0,
            "{result}"
        );
        if flags != 0 {
            let mut old = result.clone();
            old["unresolved"] = json!([]);
            old["status"] = json!("PASS");
            let report = f.0.path().join("old-random-report.json");
            fs::write(&report, old.to_string()).unwrap();
            let compared = f.invoke(
                &[
                    "draft",
                    "verify",
                    &id,
                    "--checks",
                    &spec(0.).to_string(),
                    "--against",
                    report.to_str().unwrap(),
                ],
                true,
            );
            assert_eq!(compared["status"], "INCOMPLETE");
            assert_eq!(compared["freshness"]["status"], "STALE");
            assert_eq!(compared["freshness"]["reasons"], json!(["results_changed"]));
        }
    }
}

#[test]
fn historical_draft_show_binds_identities_to_the_selected_request() {
    let f = fixture(&plane(-8., -8., 8., 8., 0.), &plane(-8., 6., 8., 8., 3.));
    let id = tab(&f);
    for (version, z) in [(1, 1), (2, 2)] {
        let req = f.request(json!([{"op":"move","id":1,"by":[0,0,z]}]));
        f.invoke(
            &[
                "draft",
                "save",
                &id,
                "--version",
                &version.to_string(),
                "--request",
                &req,
            ],
            true,
        );
        if version == 1 {
            let old = f.invoke(&["draft", "show", &id], true);
            fs::write(f.0.path().join("old-show.json"), old.to_string()).unwrap();
        }
    }
    let old: Value =
        serde_json::from_slice(&fs::read(f.0.path().join("old-show.json")).unwrap()).unwrap();
    let historical = f.invoke(&["draft", "show", &id, "--at", "2"], true);
    assert_eq!(historical["request"], old["request"]);
    assert_eq!(historical["content_identity"], old["content_identity"]);
    assert_eq!(historical["draft_identity"], old["draft_identity"]);
    let empty = f.invoke(&["draft", "show", &id, "--at", "1"], true);
    assert!(empty["request"].is_null());
    assert!(empty.get("content_identity").is_none());
    assert_eq!(empty["history"].as_array().unwrap().len(), 3);
}

#[test]
fn verification_checks_terrain_even_when_a_lower_prop_supplies_support() {
    for ground in [1., 5.] {
        let f = fixture(&plane(0., 0., 80., 80., 0.), &plane(0., 60., 80., 80., 3.));
        f.declare(256);
        let mut data = f.bytes();
        for n in [0xff4ad1a6u32, 12, 0, 41, 41] {
            data.extend(n.to_le_bytes());
        }
        fs::write(f.scene(), data).unwrap();
        let id = tab(&f);
        let req = f.request(json!([{"op":"terrain.heightmap","grid":[41,41],"step":2,"heights":vec![ground;41*41]}]));
        f.invoke(
            &["draft", "save", &id, "--version", "1", "--request", &req],
            true,
        );
        let q = json!({"schema_version":1,"routes":[{"name":"buried_floor","waypoints":[[6,10,0],[14,10,0]]}]});
        let result = verify(&f, &id, &q);
        assert_eq!(result["status"], "FAIL", "{result}");
        assert_eq!(
            result["routes"][0]["forward"]["failure"]["reason"],
            "terrain_collision"
        );
        assert_eq!(result["routes"][0]["reverse"]["status"], "FAIL");
    }
}

#[test]
fn verification_checks_steep_terrain_intersecting_only_the_body_edge() {
    let f = fixture(&plane(0., 0., 80., 80., 0.), &plane(0., 60., 80., 80., 3.));
    f.declare(256);
    let mut data = f.bytes();
    for n in [0xff4ad1a6u32, 12, 0, 41, 41] {
        data.extend(n.to_le_bytes());
    }
    fs::write(f.scene(), data).unwrap();
    let id = tab(&f);
    let heights = (0..41 * 41)
        .map(|i| ((i % 41) as f32 * 2. - 6.3) * 5.)
        .collect::<Vec<_>>();
    let req =
        f.request(json!([{"op":"terrain.heightmap","grid":[41,41],"step":2,"heights":heights}]));
    f.invoke(
        &["draft", "save", &id, "--version", "1", "--request", &req],
        true,
    );
    let sample = f.invoke(&["draft", "probe", &id, "6", "10"], true);
    assert!(sample["ground_z"].as_f64().unwrap() < 0.);
    let q = json!({"schema_version":1,"routes":[{"name":"slope_edge","waypoints":[[6,10,0],[6,11,0]]}]});
    let result = verify(&f, &id, &q);
    assert_eq!(result["status"], "FAIL", "{result}");
    assert_eq!(
        result["routes"][0]["forward"]["failure"]["reason"],
        "terrain_collision"
    );
}
