/*
 * [INPUT]: 战团 SCO 二进制及旧版只含入口的无头记录
 * [OUTPUT]: 对象记录、寻路网格、地表尺寸和原始尾段位置
 * [POS]: 保留未编辑字节的读取层
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use anyhow::{Context, Result, bail, ensure};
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
    pub faces: Vec<Vec<usize>>,
    pub terrain: Option<[u32; 2]>,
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
        nav.take(edges * 20)?;
        for _ in 0..nav.count(1_000_000)? {
            let n = nav.count(1024)?;
            ensure!(n >= 3, "无效寻路面");
            let mut face = vec![];
            for _ in 0..n {
                let id = nav.int()? as usize;
                ensure!(id < scene.vertices.len(), "寻路面顶点越界");
                face.push(id);
            }
            nav.take(n * 4)?;
            if nav.int()? != 0 {
                nav.take(4)?;
            }
            scene.faces.push(face)
        }
        ensure!(nav.rest() == 0, "寻路段大小不符");
        Ok(())
    }
    fn terrain(&mut self) -> Result<[u32; 2]> {
        ensure!(self.int()? == 0xff4ad1a6, "未知地表标记");
        let size = self.int()? as usize;
        ensure!(size == self.rest(), "地表段大小不符");
        let layers = self.count(256)?;
        let w = self.int()?;
        let h = self.int()?;
        let cells = w.checked_mul(h).context("地表尺寸溢出")?;
        for _ in 0..layers {
            let stride = match self.int()? as i32 {
                -7793 | -12565 => 4,
                _ => 1,
            };
            let len = self.count(4096)?;
            self.take(len)?;
            if self.int()? == 0 {
                continue;
            }
            let mut rem = cells as usize;
            while rem > 0 {
                rem -= self.count(rem)?;
                if rem == 0 {
                    break;
                }
                let n = self.count(rem)?;
                self.take(n.checked_mul(stride).context("地表长度溢出")?)?;
                rem -= n
            }
        }
        ensure!(self.rest() == 0, "地表尾段未识别");
        Ok([w, h])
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
            vertices: vec![],
            faces: vec![],
            terrain: None,
        };
        if version == 4 && r.rest() > 0 {
            r.nav(&mut s)?;
        }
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
fn height(x: f32, y: f32, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if d.abs() < 1e-7 {
        return None;
    }
    let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / d;
    let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / d;
    let z = u * a[2] + v * b[2] + (1. - u - v) * c[2];
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 && z.is_finite()).then_some(z)
}
