/*
 * [INPUT]: 战团 SCO 二进制及旧版只含入口的无头记录
 * [OUTPUT]: 对象、寻路网格、固定浮点数组读取的地表高差与笔刷、原始涂层、可选 BRUS 尾块和三角面采样
 * [POS]: 保留未编辑字节的读取层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use anyhow::{Result, bail, ensure};
use serde::Serialize;
use std::io::{Cursor, Read};

pub type Vec3 = [f32; 3];
#[derive(Clone, Serialize, Debug)]
pub struct Object {
    pub kind: &'static str,
    pub index: u32,
    pub name: String,
    pub position: Vec3,
    pub rotation: [f32; 9],
    pub scale: Vec3,
    pub number: i32,
    pub menu: i32,
    #[serde(skip)]
    pub raw: Vec<u8>,
}
pub struct Scene {
    pub version: u32,
    pub objects: Vec<Object>,
    pub tail: usize,
    pub vertices: Vec<Vec3>,
    pub edges: Vec<[i32; 5]>,
    pub face_edges: Vec<Vec<u32>>,
    pub tags: Vec<(u32, Option<u32>)>,
    pub terrain_at: usize,
    pub faces: Vec<Vec<usize>>,
    pub terrain: Option<Edits>,
}
pub struct Edits {
    pub size: [usize; 2],
    pub brus: Vec<u8>,
    pub raw: Vec<(i32, String, Vec<u8>)>,
    pub elevation: Vec<f32>,
    pub layers: Vec<(String, Vec<u8>)>,
}
struct Reader<'a>(Cursor<&'a [u8]>);
impl<'a> Reader<'a> {
    fn pos(&self) -> usize {
        self.0.position() as usize
    }
    fn rest(&self) -> usize {
        self.0.get_ref().len() - self.pos()
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        ensure!(n <= self.rest(), "SCO 截断 @{}", self.pos());
        let start = self.pos();
        self.0.set_position((start + n) as u64);
        Ok(&self.0.get_ref()[start..start + n])
    }
    fn int(&mut self) -> Result<u32> {
        let mut raw = [0; 4];
        self.0.read_exact(&mut raw)?;
        Ok(u32::from_le_bytes(raw))
    }
    fn count(&mut self, max: usize) -> Result<usize> {
        let n = self.int()? as usize;
        ensure!(n <= max, "SCO 数量越界 @{}", self.pos() - 4);
        Ok(n)
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.; N];
        for num in &mut out {
            *num = f32::from_bits(self.int()?);
            ensure!(num.is_finite(), "场景含非有限坐标");
        }
        Ok(out)
    }
    fn object(&mut self, v: u32) -> Result<Object> {
        let start = self.pos();
        let kind = match self.int()? {
            0 => "prop",
            1 => "entry",
            2 => "item",
            3 => "unused",
            4 => "flora",
            5 => "passage",
            _ => bail!("未知对象类型"),
        };
        let index = self.int()?;
        self.take(4)?;
        let rotation = self.floats()?;
        let position = self.floats()?;
        let len = self.count(4096)?;
        let name = String::from_utf8_lossy(self.take(len)?).into_owned();
        let number = self.int()? as i32;
        let menu = if v == 0 {
            ensure!(kind == "entry" && len == 0, "仅支持无头入口表");
            0
        } else {
            self.int()? as i32
        };
        let scale = if v > 2 { self.floats()? } else { [1.; 3] };
        let raw = self.0.get_ref()[start..self.pos()].to_vec();
        Ok(Object {
            kind,
            index,
            name,
            position,
            rotation,
            scale,
            number,
            menu,
            raw,
        })
    }
    fn nav(&mut self, scene: &mut Scene) -> Result<()> {
        let size = self.int()? as usize;
        let mut nav = Reader(Cursor::new(self.take(size)?));
        for _ in 0..nav.count(2_000_000)? {
            scene.vertices.push(nav.floats()?);
        }
        let edges = nav.count(4_000_000)?;
        for _ in 0..edges {
            let mut e = [0; 5];
            for v in &mut e {
                *v = nav.int()? as i32;
            }
            scene.edges.push(e);
        }
        for _ in 0..nav.count(1_000_000)? {
            let n = nav.count(1024)?;
            ensure!(n >= 3, "无效寻路面");
            let mut face = vec![];
            for _ in 0..n {
                let id = nav.int()? as usize;
                ensure!(id < scene.vertices.len(), "寻路面顶点越界");
                face.push(id);
            }
            let mut refs = Vec::with_capacity(n);
            for _ in 0..n {
                refs.push(nav.int()?);
            }
            scene.face_edges.push(refs);
            let flag = nav.int()?;
            scene
                .tags
                .push((flag, (flag != 0).then(|| nav.int()).transpose()?));
            scene.faces.push(face)
        }
        ensure!(nav.rest() == 0, "寻路段大小不符");
        Ok(())
    }
    // ---- 每段先跳过未涂色的格点，再读取连续数据 ----
    fn runs(
        &mut self,
        cells: usize,
        stride: usize,
        mut read: impl FnMut(usize, &[u8]) -> Result<()>,
    ) -> Result<()> {
        let mut index = 0;
        while index < cells {
            let start = index;
            index += self.count(cells - index)?;
            if index == cells {
                break;
            }
            let n = self.count(cells - index)?;
            ensure!(n > 0 || start < index, "空地表记录");
            read(index, self.take(n * stride)?)?;
            index += n;
        }
        Ok(())
    }
    fn layer(&mut self, edits: &mut Edits, cells: usize) -> Result<()> {
        let start = self.pos();
        let id = self.int()? as i32;
        let len = self.count(4096)?;
        let name = String::from_utf8_lossy(self.take(len)?).to_ascii_lowercase();
        edits.raw.push((id, name.clone(), vec![]));
        let active = self.int()?;
        if active == 0 {
            edits.raw.last_mut().unwrap().2 = self.0.get_ref()[start..self.pos()].to_vec();
            return Ok(());
        }
        match id {
            -7793 => {
                ensure!(edits.elevation.is_empty(), "地表高度层重复");
                edits.elevation.resize(cells, 0.);
                self.runs(cells, 4, |i, block| {
                    for (j, raw) in block.as_chunks::<4>().0.iter().enumerate() {
                        let delta = f32::from_le_bytes(*raw);
                        ensure!(delta.is_finite() && delta.abs() <= 100_000., "地形高差无效");
                        edits.elevation[i + j] = delta;
                    }
                    Ok(())
                })
            }
            -12565 => self.runs(cells, 4, |_, _| Ok(())),
            _ => {
                ensure!(
                    (edits.layers.len() + 1) * cells <= 16 * 1024 * 1024,
                    "地表涂层过大"
                );
                let mut values = vec![0; cells];
                self.runs(cells, 1, |i, block| {
                    values[i..i + block.len()].copy_from_slice(block);
                    Ok(())
                })?;
                edits.layers.push((name, values));
                Ok(())
            }
        }?;
        edits.raw.last_mut().unwrap().2 = self.0.get_ref()[start..self.pos()].to_vec();
        Ok(())
    }
    fn terrain(&mut self) -> Result<Edits> {
        ensure!(self.int()? == 0xff4ad1a6, "未知地表标记");
        let size = self.int()? as usize;
        ensure!(size <= self.rest(), "地表段大小不符");
        let mut body = Reader(Cursor::new(self.take(size)?));
        let layers = body.count(256)?;
        let size = [body.count(1024)?, body.count(1024)?];
        let mut edits = Edits {
            size,
            brus: self.brus()?,
            raw: vec![],
            elevation: Vec::new(),
            layers: Vec::new(),
        };
        for _ in 0..layers {
            body.layer(&mut edits, size[0] * size[1])?;
        }
        ensure!(body.rest() == 0, "地表段大小不符");
        Ok(edits)
    }
    // ---- 仅接收已知的 20 字节 BRUS 尾块，前三个字段原样保留 ----
    fn brus(&mut self) -> Result<Vec<u8>> {
        let bytes = self.take(self.rest())?;
        ensure!(
            bytes.is_empty()
                || (bytes.len() == 20
                    && &bytes[12..16] == b"BRUS"
                    && bytes[16..] == 20u32.to_le_bytes()),
            "地表尾段未识别"
        );
        Ok(bytes.to_vec())
    }
}
impl Object {
    pub fn from_record(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader(Cursor::new(bytes));
        let o = reader.object(4)?;
        ensure!(reader.rest() == 0, "对象记录边界错误");
        Ok(o)
    }
}
impl Scene {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader(Cursor::new(data));
        // ---- Native 旧会面场景只有数量和固定宽度的入口记录 ----
        let marker = r.int()?;
        let (version, n) = if marker as i32 == -717 {
            let v = r.int()?;
            ensure!((2..=4).contains(&v), "不支持的 SCO 版本 {v}");
            (v, r.count(200_000)?)
        } else {
            ensure!(
                (1..=200_000).contains(&marker) && r.rest() == marker as usize * 68,
                "无法识别 SCO 文件头"
            );
            (0, marker as usize)
        };
        let mut objects = vec![];
        for _ in 0..n {
            objects.push(r.object(version)?)
        }
        let mut s = Self {
            version,
            objects,
            tail: r.pos(),
            edges: vec![],
            face_edges: vec![],
            tags: vec![],
            terrain_at: 0,
            vertices: vec![],
            faces: vec![],
            terrain: None,
        };
        if version == 4 && r.rest() > 0 {
            r.nav(&mut s)?;
        }
        s.terrain_at = r.pos();
        if r.rest() > 0 {
            s.terrain = Some(r.terrain()?);
        }
        Ok(s)
    }
    // ---- 同一 XY 可能跨楼层，按高度返回所有命中面 ----
    pub fn heights(&self, x: f32, y: f32) -> Vec<(usize, f32)> {
        let mut out = vec![];
        for (id, f) in self.faces.iter().enumerate() {
            let a = self.vertices[f[0]];
            if let Some(z) = f[1..]
                .windows(2)
                .find_map(|w| height(x, y, a, self.vertices[w[0]], self.vertices[w[1]]))
            {
                out.push((id, z))
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }
}
pub fn height(x: f32, y: f32, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if d.abs() < 1e-7 {
        return None;
    }
    let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / d;
    let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / d;
    let z = u * a[2] + v * b[2] + (1. - u - v) * c[2];
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 && z.is_finite()).then_some(z)
}
