/*
 * [INPUT]: 寻路多边形、边格式、顶点和面属性
 * [OUTPUT]: 共享边重建、顶点修改、分面与替换
 * [POS]: 寻路拓扑与二进制写入
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
enum Edit {
    #[serde(rename = "navmesh.vertex")]
    Vertex { id: usize, at: Vec3 },
    #[serde(rename = "navmesh.add_vertex")]
    AddVertex { at: Vec3 },
    #[serde(rename = "navmesh.delete_vertex")]
    DeleteVertex { id: usize },
    #[serde(rename = "navmesh.add_face")]
    AddFace { vertices: Vec<usize> },
    #[serde(rename = "navmesh.delete")]
    Delete { faces: Vec<usize> },
    #[serde(rename = "navmesh.split")]
    Split { face: usize },
    #[serde(rename = "navmesh.replace")]
    Replace {
        vertices: Vec<Vec3>,
        faces: Vec<Vec<usize>>,
    },
}
pub fn pairs(f: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    f.iter().copied().zip(f.iter().copied().cycle().skip(1))
}
fn check(s: &Scene, f: &[usize]) -> Result<()> {
    ensure!(
        (3..=1024).contains(&f.len()) && f.iter().all(|&v| v < s.vertices.len()),
        "面顶点数或索引无效"
    );
    ensure!(
        f.iter().collect::<HashSet<_>>().len() == f.len(),
        "面含重复顶点"
    );
    let mut side = 0.;
    let mut turns = 0.;
    for i in 0..f.len() {
        let [a, b, _] = s.vertices[f[i]];
        let [c, d, _] = s.vertices[f[(i + 1) % f.len()]];
        let [x, y, _] = s.vertices[f[(i + 2) % f.len()]];
        let det = (c - a) * (y - d) - (d - b) * (x - c);
        ensure!(
            (c - a).hypot(d - b) > 0.0001 && det * side >= 0.,
            "寻路面退化或非凸"
        );
        if det.abs() > 1e-7 {
            side = det.signum();
        }
        turns += det.atan2((c - a) * (x - c) + (d - b) * (y - d));
    }
    ensure!(
        side != 0. && (turns.abs() - std::f32::consts::TAU).abs() < 0.01,
        "重叠或退化的寻路面"
    );
    Ok(())
}
fn stage(s: &mut Scene, op: Edit) -> Result<bool> {
    let default = s
        .tags
        .first()
        .map(|t| if t.0 == 0 { (0, None) } else { (1, Some(0)) })
        .unwrap_or((1, Some(0)));
    match op {
        Edit::Vertex { id, at } => {
            let v = s.vertices.get_mut(id).context("顶点不存在")?;
            *v = at;
            for f in s.faces.iter().filter(|f| f.contains(&id)) {
                check(s, f)?
            }
            return Ok(false);
        }
        Edit::AddVertex { at } => s.vertices.push(at),
        Edit::DeleteVertex { id } => {
            ensure!(
                id < s.vertices.len() && !s.faces.iter().any(|f| f.contains(&id)),
                "请先删除引用该顶点的面"
            );
            s.vertices.remove(id);
            for v in s.faces.iter_mut().flatten() {
                if *v > id {
                    *v -= 1;
                }
            }
        }
        Edit::AddFace { vertices } => {
            check(s, &vertices)?;
            s.faces.push(vertices);
            s.tags.push(default);
        }
        Edit::Delete { faces } => {
            let mut ids = faces;
            ids.sort_unstable();
            ids.dedup();
            ensure!(
                !ids.is_empty() && ids.last().unwrap() < &s.faces.len(),
                "删除面编号无效"
            );
            let mut i = 0;
            s.faces.retain(|_| {
                let keep = ids.binary_search(&i).is_err();
                i += 1;
                keep
            });
            s.tags = s
                .tags
                .iter()
                .enumerate()
                .filter_map(|(i, t)| ids.binary_search(&i).is_err().then_some(*t))
                .collect();
        }
        Edit::Split { face } => {
            let f = s.faces.get(face).context("面不存在")?.clone();
            check(s, &f)?;
            let center = std::array::from_fn(|k| {
                f.iter().map(|&v| s.vertices[v][k]).sum::<f32>() / f.len() as f32
            });
            let id = s.vertices.len();
            s.vertices.push(center);
            for (i, (a, b)) in pairs(&f).enumerate() {
                let piece = vec![a, b, id];
                check(s, &piece)?;
                if i == 0 {
                    s.faces[face] = piece;
                } else {
                    s.faces.push(piece);
                    s.tags.push(s.tags[face]);
                }
            }
        }
        Edit::Replace { vertices, faces } => {
            s.vertices = vertices;
            s.faces = faces;
            s.tags = vec![default; s.faces.len()];
            for f in &s.faces {
                check(s, f)?
            }
        }
    }
    Ok(true)
}
fn edges(s: &mut Scene) -> Result<()> {
    let linked = !s.edges.is_empty() && s.edges.iter().all(|e| matches!(e[0], 1 | 2));
    let mut ids = HashMap::new();
    s.edges.clear();
    s.face_edges.clear();
    for (i, f) in s.faces.iter().enumerate() {
        let mut refs = Vec::with_capacity(f.len());
        for (a, b) in pairs(f) {
            let key = (a.min(b), a.max(b));
            let (idx, count) = ids.entry(key).or_insert_with(|| {
                let id = s.edges.len();
                s.edges.push(if linked {
                    [1, a as i32, b as i32, i as i32, -10000]
                } else {
                    [-1, a as i32, b as i32, -1, -1]
                });
                (id, 0)
            });
            *count += 1;
            ensure!(*count <= 2, "超过两面共用一条边");
            if linked && *count == 2 {
                let edge = &mut s.edges[*idx];
                ensure!(edge[1] == b as i32, "相邻面绕序不一致");
                edge[0] = 2;
                edge[4] = i as i32;
            }
            refs.push(*idx as u32);
        }
        s.face_edges.push(refs);
    }
    Ok(())
}
fn encode(s: &Scene, bytes: &mut Vec<u8>) -> Result<()> {
    let tail = bytes.split_off(s.terrain_at);
    bytes.truncate(s.tail);
    word(bytes, 0);
    word(bytes, s.vertices.len());
    for n in s.vertices.iter().flatten() {
        ensure!(n.abs() <= 100_000., "顶点越界");
        bytes.extend(n.to_le_bytes());
    }
    word(bytes, s.edges.len());
    for n in s.edges.iter().flatten() {
        bytes.extend(n.to_le_bytes());
    }
    word(bytes, s.faces.len());
    for (i, f) in s.faces.iter().enumerate() {
        word(bytes, f.len());
        for &v in f {
            word(bytes, v);
        }
        for e in &s.face_edges[i] {
            bytes.extend(e.to_le_bytes());
        }
        let (tag, extra) = s.tags[i];
        bytes.extend(tag.to_le_bytes());
        if let Some(n) = extra {
            bytes.extend(n.to_le_bytes());
        }
    }
    let size = (bytes.len() - s.tail - 4) as u32;
    bytes[s.tail..s.tail + 4].copy_from_slice(&size.to_le_bytes());
    bytes.extend(tail);
    let back = Scene::parse(bytes)?;
    ensure!(
        back.vertices == s.vertices
            && back.faces == s.faces
            && back.edges == s.edges
            && back.tags == s.tags
            && back.face_edges == s.face_edges,
        "寻路数据回读不一致"
    );
    Ok(())
}
pub fn apply(
    world: &World,
    bytes: &mut Vec<u8>,
    ops: &[Value],
    report: &mut Vec<Value>,
) -> Result<()> {
    let mut s = Scene::parse(bytes)?;
    let mut rebuild = false;
    for v in ops.iter().filter(|v| prefix(v, "navmesh.")) {
        if v["op"] == "navmesh.rebuild" {
            report.push(rebuild::apply(world, &mut s, v)?);
            rebuild = true;
        } else {
            rebuild |= stage(&mut s, serde_json::from_value(v.clone())?)?;
            report.push(json!({"op":v["op"],"vertices":s.vertices.len(),"faces":s.faces.len()}));
        }
    }
    if rebuild {
        edges(&mut s)?;
    }
    encode(&s, bytes)
}
