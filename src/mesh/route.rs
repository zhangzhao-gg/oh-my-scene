/*
 * [INPUT]: 最终寻路网格、入口号和通行尺寸
 * [OUTPUT]: 含植被变体碰撞的可达入口、经过面、断开区域与瓶颈统计
 * [POS]: 离线拓扑与可选碰撞采样，不能替代游戏 AI
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use std::collections::{HashMap, VecDeque};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    op: String,
    from_entry: Option<i32>,
    to_entries: Option<Vec<i32>>,
    agent: Option<String>,
    #[serde(default)]
    collision: bool,
}
fn face(s: &Scene, n: i32) -> Result<Option<usize>> {
    let mut it = s
        .objects
        .iter()
        .filter(|o| o.kind == "entry" && o.number == n);
    let [x, y, z] = it
        .next()
        .with_context(|| format!("未找到入口 {n}"))?
        .position;
    ensure!(it.next().is_none(), "入口 {n} 重复");
    Ok(s.heights(x, y)
        .into_iter()
        .filter(|(_, h)| (h - z).abs() <= 2.)
        .min_by(|a, b| (a.1 - z).abs().total_cmp(&(b.1 - z).abs()))
        .map(|v| v.0))
}
pub fn validate(s: &Scene, v: &Value, world: Option<&World>) -> Result<Value> {
    let q: Query = serde_json::from_value(v.clone())?;
    ensure!(q.op == "navigation.validate", "未知通行操作");
    let agent = q.agent.as_deref().unwrap_or("infantry");
    let (width, slope) = match agent {
        "infantry" => (0.8, 45.),
        "cavalry" => (1.6, 30.),
        _ => bail!("agent 须为 infantry 或 cavalry"),
    };
    let mut solids = vec![];
    let mut missing = vec![];
    let mut collisions = 0;
    if q.collision {
        let w = world.context("缺少场景资源目录")?;
        let mut bodies = super::obstacles::Library::default();
        for (i, o) in s
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| matches!(o.kind, "prop" | "flora"))
        {
            if let Some(body) = bodies.lookup(w, o)? {
                solids.push(body)
            } else if w
                .project
                .definition(o.kind, &o.name)
                .and_then(|d| d.collision(o))
                .is_none_or(|key| !matches!(key, "0" | "none" | ""))
            {
                missing.push(i)
            }
        }
        ensure!(
            solids.len() * s.faces.len() <= 30_000_000,
            "碰撞检测范围过大"
        );
    }
    let blocked = |mut p: Vec3| {
        if solids.is_empty() {
            return false;
        }
        p[2] += 0.25;
        let probe = crate::layout::bounds::Shape::corridor(
            p,
            width * 0.5,
            if agent == "infantry" { 1.55 } else { 2.35 },
        );
        solids
            .iter()
            .any(|o| o.bounds.intersects(&probe) && o.touches(&probe))
    };
    let mut owners = HashMap::new();
    let mut links = vec![vec![]; s.faces.len()];
    let mut narrow = 0;
    let steep: Vec<_> = s
        .faces
        .iter()
        .map(|f| {
            f[1..].windows(2).any(|p| {
                crate::layout::bounds::slope([s.vertices[f[0]], s.vertices[p[0]], s.vertices[p[1]]])
                    > slope
            })
        })
        .collect();
    let mut excluded = steep.clone();
    for (i, f) in s.faces.iter().enumerate() {
        if !solids.is_empty()
            && blocked(std::array::from_fn(|k| {
                f.iter().map(|&v| s.vertices[v][k]).sum::<f32>() / f.len() as f32
            }))
        {
            excluded[i] = true;
            collisions += 1;
        }
        if excluded[i] {
            continue;
        }
        for (a, b) in nav::pairs(f) {
            let Some(j) = owners.insert((a.min(b), a.max(b)), i) else {
                continue;
            };
            let [x, y, _] = s.vertices[a];
            let [u, v, _] = s.vertices[b];
            if (x - u).hypot(y - v) < width {
                narrow += 1;
                continue;
            }
            if blocked(std::array::from_fn(|k| {
                (s.vertices[a][k] + s.vertices[b][k]) * 0.5
            })) {
                collisions += 1;
                continue;
            }
            links[i].push(j);
            links[j].push(i);
        }
    }
    let mut groups = vec![None; links.len()];
    let mut sizes = vec![];
    for i in 0..links.len() {
        if groups[i].is_some() || excluded[i] {
            continue;
        }
        let mut todo = vec![i];
        groups[i] = Some(sizes.len());
        let mut n = 0;
        while let Some(id) = todo.pop() {
            n += 1;
            for &j in &links[id] {
                if groups[j].is_none() {
                    groups[j] = groups[id];
                    todo.push(j);
                }
            }
        }
        sizes.push(n);
    }
    let mut out = json!({"op":q.op,"agent":agent,"components":sizes.len(),"largest":sizes.iter().max(),"narrow_edges":narrow,
 "excluded_steep":steep.iter().filter(|&&v|v).count(),"width":width,"max_slope":slope,"scope":if q.collision{"shared_edges_and_body_samples"}else{"shared_edges_only"},"blocked_samples":collisions,"bodies":solids.len(),"unresolved":missing});
    let Some(start) = q.from_entry else {
        ensure!(q.to_entries.is_none(), "缺少 from_entry");
        return Ok(out);
    };
    let origin = face(s, start)?.filter(|&i| !excluded[i]);
    let mut prev = vec![None; links.len()];
    if let Some(i) = origin {
        let mut queue = VecDeque::from([i]);
        prev[i] = Some(i);
        while let Some(a) = queue.pop_front() {
            for &b in &links[a] {
                if prev[b].is_none() {
                    prev[b] = Some(a);
                    queue.push_back(b);
                }
            }
        }
    }
    let targets = q.to_entries.unwrap_or_else(|| {
        s.objects
            .iter()
            .filter(|o| o.kind == "entry" && o.number != start)
            .map(|o| o.number)
            .collect()
    });
    ensure!(
        targets.len() <= 256 && targets.len() * s.faces.len() <= 40_000_000,
        "请分批检查入口"
    );
    let mut routes = vec![];
    for n in targets {
        let end = face(s, n)?;
        let mut path = vec![];
        if let Some(mut j) = end.filter(|&j| prev[j].is_some()) {
            path.push(j);
            while let Some(k) = prev[j] {
                if k == j {
                    break;
                }
                path.push(k);
                j = k;
            }
            path.reverse();
        }
        routes.push(json!({"entry":n,"face":end,"reachable":!path.is_empty(),"face_count":path.len(),"faces":path.iter().take(512).collect::<Vec<_>>(),"truncated":path.len()>512}));
    }
    out["from_entry"] = json!(start);
    out["from_face"] = json!(origin);
    out["routes"] = json!(routes);
    Ok(out)
}
