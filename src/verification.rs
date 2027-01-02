/*
 * [INPUT]: 最终草稿、场景定义、验证规范及可选旧报告
 * [OUTPUT]: 内容身份、资源字节指纹、绑定与固定或随机地形缺失、路线和约束、旧证据失效原因
 * [POS]: 只读静态验收报告，不持久化工作簿状态，不授权应用或部署
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{
    assets,
    draft::Tab,
    layout::{World, bounds::axes},
    mesh::walk::{RouteResult, RouteSpec, Walk},
    project::{Project, Site, Snapshot, hash},
    sco::Vec3,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};
const CHECKER: &str = "static-route-box-v2";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Pass,
    Fail,
    Incomplete,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentIdentity {
    pub schema_version: u32,
    pub scene: String,
    pub source_revision: String,
    pub scene_hash: String,
    pub site_hash: String,
    pub definitions_hash: String,
    pub water_level: Option<f32>,
    pub content_hash: String,
}
pub fn content(
    p: &Project,
    s: &Snapshot,
    data: &[u8],
    site: &Site,
    level: Option<f32>,
) -> Result<ContentIdentity> {
    let mut id = ContentIdentity {
        schema_version: 1,
        scene: s.name.clone(),
        source_revision: s.revision.clone(),
        scene_hash: hash(&[data]),
        site_hash: hash(&[&serde_json::to_vec(site)?]),
        definitions_hash: hash(&[&serde_json::to_vec(&p.defs)?]),
        water_level: level,
        content_hash: String::new(),
    };
    id.content_hash = hash(&[&serde_json::to_vec(&id)?]);
    Ok(id)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftIdentity {
    pub id: String,
    pub version: u64,
    pub request_hash: Option<String>,
}
pub fn draft(t: &Tab) -> Result<DraftIdentity> {
    Ok(DraftIdentity {
        id: t.id.clone(),
        version: t.version,
        request_hash: t
            .request(None)?
            .map(|r| serde_json::to_vec(&r).map(|b| hash(&[&b])))
            .transpose()?,
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    content: ContentIdentity,
    draft: DraftIdentity,
}
fn tolerance() -> f32 {
    0.001
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Constraint {
    UniformScale {
        object: usize,
        expected_name: Option<String>,
        #[serde(default = "tolerance")]
        tolerance: f32,
    },
    Region {
        object: usize,
        expected_name: Option<String>,
        min: Vec3,
        max: Vec3,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    schema_version: u32,
    #[serde(default)]
    routes: Vec<RouteSpec>,
    #[serde(default)]
    constraints: Vec<Constraint>,
}
impl Spec {
    fn validate(&self) -> Result<()> {
        ensure!(self.schema_version == 1, "不支持的验证规范版本");
        ensure!(
            !self.routes.is_empty() || !self.constraints.is_empty(),
            "验证规范不能为空"
        );
        ensure!(
            self.routes.len() <= 64 && self.constraints.len() <= 1024,
            "验证项目过多"
        );
        let mut names = BTreeSet::new();
        for r in &self.routes {
            r.validate()?;
            ensure!(names.insert(&r.name), "路线名称重复");
        }
        for c in &self.constraints {
            match c {
                Constraint::UniformScale { tolerance, .. } => ensure!(
                    tolerance.is_finite() && (0.0..=0.01).contains(tolerance),
                    "等比容差无效"
                ),
                Constraint::Region { min, max, .. } => ensure!(
                    (0..3).all(|k| min[k].is_finite()
                        && max[k].is_finite()
                        && min[k].abs() <= 100000.
                        && max[k].abs() <= 100000.
                        && min[k] < max[k]),
                    "约束区域无效"
                ),
            }
        }
        Ok(())
    }
}
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConstraintResult {
    object: usize,
    kind: String,
    status: Status,
    reason: Option<String>,
}
fn constraints(spec: &Spec, world: &World) -> Vec<ConstraintResult> {
    spec.constraints
        .iter()
        .map(|c| {
            let (id, name, kind) = match c {
                Constraint::UniformScale {
                    object,
                    expected_name,
                    ..
                } => (*object, expected_name, "uniform_scale"),
                Constraint::Region {
                    object,
                    expected_name,
                    ..
                } => (*object, expected_name, "region"),
            };
            let reason = match world.src.scene.objects.get(id) {
                None => Some("object_missing"),
                Some(o) if name.as_ref().is_some_and(|name| name != &o.name) => {
                    Some("object_name_changed")
                }
                Some(o) => match c {
                    Constraint::UniformScale { tolerance, .. } => {
                        let basis = axes(o);
                        let dot = |a: Vec3, b: Vec3| {
                            (0..3)
                                .map(|k| f64::from(a[k]) * f64::from(b[k]))
                                .sum::<f64>()
                        };
                        let lengths = basis.map(|v| dot(v, v).sqrt());
                        let max = lengths.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        let min = lengths.iter().copied().fold(f64::INFINITY, f64::min);
                        let tolerance = f64::from(*tolerance);
                        let orthogonal = [(0, 1), (0, 2), (1, 2)].into_iter().all(|(i, j)| {
                            dot(basis[i], basis[j]).abs() <= tolerance * lengths[i] * lengths[j]
                        });
                        (!(o.scale.iter().all(|s| *s > 0.)
                            && min > 0.
                            && max.is_finite()
                            && max - min <= tolerance * max
                            && orthogonal))
                            .then_some("non_uniform_scale")
                    }
                    Constraint::Region { min, max, .. } => (!(0..3).all(|k| {
                        o.position[k].is_finite() && (min[k]..=max[k]).contains(&o.position[k])
                    }))
                    .then_some("outside_region"),
                },
            };
            ConstraintResult {
                object: id,
                kind: kind.into(),
                status: if reason.is_none() {
                    Status::Pass
                } else {
                    Status::Fail
                },
                reason: reason.map(str::to_owned),
            }
        })
        .collect()
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum FreshnessStatus {
    Current,
    Stale,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Freshness {
    status: FreshnessStatus,
    reasons: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    schema_version: u32,
    checker: String,
    identity: Identity,
    resource_fingerprint: Option<assets::Fingerprint>,
    checks_hash: String,
    status: Status,
    scope: String,
    limitations: Vec<String>,
    routes: Vec<RouteResult>,
    constraints: Vec<ConstraintResult>,
    unresolved: Vec<String>,
    freshness: Option<Freshness>,
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn report_status(
    routes: &[RouteResult],
    constraints: &[ConstraintResult],
    unresolved: &[String],
) -> Status {
    if !unresolved.is_empty()
        || routes.iter().any(|r| {
            std::iter::once(&r.forward)
                .chain(r.reverse.as_ref())
                .any(|d| d.status == Status::Incomplete)
        })
    {
        Status::Incomplete
    } else if routes.iter().any(|r| {
        std::iter::once(&r.forward)
            .chain(r.reverse.as_ref())
            .any(|d| d.status == Status::Fail)
    }) || constraints.iter().any(|r| r.status == Status::Fail)
    {
        Status::Fail
    } else {
        Status::Pass
    }
}
impl Report {
    fn validate(&self) -> Result<()> {
        let content = &self.identity.content;
        let draft = &self.identity.draft;
        ensure!(
            self.schema_version == 1
                && content.schema_version == 1
                && !self.checker.is_empty()
                && self.checker.len() <= 128
                && !content.scene.is_empty()
                && !draft.id.is_empty()
                && draft.version > 0
                && [
                    content.source_revision.as_str(),
                    &content.scene_hash,
                    &content.site_hash,
                    &content.definitions_hash,
                    &content.content_hash,
                    &self.checks_hash
                ]
                .into_iter()
                .all(digest)
                && draft.request_hash.as_deref().is_none_or(digest)
                && content.water_level.is_none_or(f32::is_finite),
            "旧验证报告身份无效"
        );
        let mut unhashed = content.clone();
        unhashed.content_hash.clear();
        ensure!(
            hash(&[&serde_json::to_vec(&unhashed)?]) == content.content_hash,
            "旧验证报告内容摘要无效"
        );
        ensure!(
            self.resource_fingerprint
                .as_ref()
                .is_none_or(|f| digest(&f.sha256) && f.files <= 100000)
                && self.scope == "static_sampled_upright_box_and_explicit_constraints"
                && !self.limitations.is_empty()
                && (!self.routes.is_empty() || !self.constraints.is_empty())
                && self.routes.len() <= 64
                && self.constraints.len() <= 1024,
            "旧验证报告格式无效"
        );
        let mut names = BTreeSet::new();
        for r in &self.routes {
            ensure!(
                !r.name.trim().is_empty() && names.insert(&r.name),
                "旧验证报告路线无效"
            );
            for d in std::iter::once(&r.forward).chain(r.reverse.as_ref()) {
                ensure!(
                    d.samples > 0
                        && d.samples <= 20000
                        && (d.status == Status::Fail) == d.failure.is_some(),
                    "旧验证报告路线结果无效"
                );
                if let Some(f) = &d.failure {
                    ensure!(
                        f.segment < 255
                            && f.position
                                .iter()
                                .all(|v| v.is_finite() && v.abs() <= 100000.)
                            && matches!(
                                f.reason.as_str(),
                                "unsupported_or_steep"
                                    | "unsupported_footprint"
                                    | "footprint_step"
                                    | "step_height"
                                    | "body_collision"
                                    | "terrain_collision"
                            )
                            && (f.reason == "body_collision") == f.object.is_some(),
                        "旧验证报告失败位置无效"
                    );
                }
            }
        }
        for c in &self.constraints {
            ensure!(
                matches!(c.kind.as_str(), "uniform_scale" | "region")
                    && c.status != Status::Incomplete
                    && (c.status == Status::Fail) == c.reason.is_some()
                    && c.reason.as_deref().is_none_or(|r| matches!(
                        r,
                        "object_missing"
                            | "object_name_changed"
                            | "non_uniform_scale"
                            | "outside_region"
                    )),
                "旧验证报告约束结果无效"
            );
        }
        ensure!(
            self.status == report_status(&self.routes, &self.constraints, &self.unresolved),
            "旧验证报告总状态与结果不一致"
        );
        Ok(())
    }
}
pub fn run(t: &Tab, input: &str, against: Option<&Path>, out: Option<&Path>) -> Result<Value> {
    let text = crate::request_text(input)?;
    ensure!(text.len() <= 4 * 1024 * 1024, "验证规范过大");
    let spec: Spec = serde_json::from_str(&text)?;
    spec.validate()?;
    let checks_hash = hash(&[&serde_json::to_vec(&spec)?]);
    let (p, s, _) = t.resolved()?;
    let identity = Identity {
        content: content(&p, &s, &s.data, &p.sites[&s.name], t.level)?,
        draft: draft(t)?,
    };
    let mut unresolved = vec![];
    let fingerprint = match assets::fingerprint(&p.root, t.game.as_deref()) {
        Ok(f) => {
            unresolved.extend(f.unresolved.iter().cloned());
            Some(f)
        }
        Err(e) => {
            unresolved.push(format!("resource_fingerprint:{e:#}"));
            None
        }
    };
    let world = World::read(&p, &s, t.game.as_deref(), t.level, true);
    unresolved.extend(world.issue.iter().cloned());
    if matches!(
        crate::terrain::Source::of(&p.sites[&s.name]),
        crate::terrain::Source::Fixed | crate::terrain::Source::Random
    ) && world.land.mesh.is_none()
    {
        unresolved.push(format!(
            "terrain:{}",
            world.land.reason.as_deref().unwrap_or("unavailable")
        ));
    }
    unresolved.extend(p.flora_issue.iter().cloned());
    for (id, o) in s
        .scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o.kind, "prop" | "flora" | "item"))
    {
        if p.conflict(o) {
            unresolved.push(format!("binding:{id}:{}", p.binding(o)));
        }
        let missing = match world.model(o) {
            Some(("" | "0" | "none", _)) => false,
            Some((name, _)) => match &world.catalog {
                Some(c) => {
                    unresolved.extend(c.model_issues(name));
                    c.mesh_parts(name).is_empty()
                }
                None => true,
            },
            None => true,
        };
        if missing {
            unresolved.push(format!("model:{id}:{}", o.name));
        }
    }
    let mut walk = Walk::new(&world)?;
    let mut routes = vec![];
    for q in &spec.routes {
        routes.push(walk.check(q)?);
    }
    unresolved.extend(walk.unresolved);
    let constraints = constraints(&spec, &world);
    let after = assets::fingerprint(&p.root, t.game.as_deref());
    if after.as_ref().ok() != fingerprint.as_ref() {
        unresolved.push("resources_changed_during_verification".into());
    }
    let current = crate::draft::read()?;
    let fresh = current.tab(&t.id)?;
    let (p2, s2, _) = fresh.resolved()?;
    ensure!(
        draft(fresh)? == identity.draft
            && content(&p2, &s2, &s2.data, &p2.sites[&s2.name], fresh.level)? == identity.content,
        "验证期间草稿或原场景改变，请重试"
    );
    unresolved.sort();
    unresolved.dedup();
    let freshness = if let Some(path) = against {
        crate::project::regular(path)?;
        ensure!(
            fs::metadata(path)?.len() <= 16 * 1024 * 1024,
            "旧验证报告过大"
        );
        let old: Report = serde_json::from_slice(&fs::read(path)?)?;
        old.validate()?;
        let mut reasons = vec![];
        if old.checker != CHECKER {
            reasons.push("checker_changed".into());
        }
        if old.identity.content != identity.content {
            reasons.push("scene_content_changed".into());
        }
        if old.identity.draft != identity.draft {
            reasons.push("draft_changed".into());
        }
        if old.resource_fingerprint != fingerprint {
            reasons.push("resources_changed".into());
        }
        if old.checks_hash != checks_hash {
            reasons.push("checks_changed".into());
        }
        if reasons.is_empty()
            && (old.routes != routes
                || old.constraints != constraints
                || old.unresolved != unresolved)
        {
            reasons.push("results_changed".into());
        }
        Some(Freshness {
            status: if reasons.is_empty() {
                FreshnessStatus::Current
            } else {
                FreshnessStatus::Stale
            },
            reasons,
        })
    } else {
        None
    };
    let status = report_status(&routes, &constraints, &unresolved);
    let report=Report {schema_version:1,checker:CHECKER.into(),identity,resource_fingerprint:fingerprint,checks_hash,status,scope:"static_sampled_upright_box_and_explicit_constraints".into(),limitations:vec!["Not an engine character controller, capsule sweep, gameplay or performance test.".into(),"Discrete samples can miss obstacles between samples; the upright square body and round-body bounds are conservative.".into(),"Nine footprint supports select the layer near each requested Z; body bottom uses the highest support plus 0.02m skin. Bridging footprint height differences within max_step is an approximation.".into(),"Static body collision checks cover terrain and prop/flora collisions. Items are checked for model dependencies, not gameplay collision or behavior.".into(),"Object-model material and texture references, including sequence frames, are checked for existence. Terrain-layer and river textures are not checked. DDS contents are fingerprinted but not decoded or visually validated.".into(),"Resource fingerprint conservatively includes loaded archives, all enumerated DDS and selected definition/script tables. Freshness is content matching, not an attestation or deployment proof.".into()],routes,constraints,unresolved,freshness};
    let value = json!(report);
    if let Some(path) = out {
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()?.join(path)
        };
        ensure!(
            path.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("json")),
            "报告需要新的 .json 文件"
        );
        crate::store::temp(&path, &serde_json::to_vec_pretty(&value)?)?
            .persist_noclobber(&path)
            .context("报告已存在或无法保存")?;
    }
    Ok(value)
}
