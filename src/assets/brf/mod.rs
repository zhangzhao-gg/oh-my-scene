/*
 * [INPUT]: BRF 二进制流
 * [OUTPUT]: 碰撞体索引、材质、贴图、按固定数组切片读取的首帧包围盒与静态几何
 * [POS]: 场景只读资源层，复用 OpenBRF Studio 的 BRF 磁盘坐标
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
//! BRF 解析。索引只保存网格偏移，选中时才读取顶点。
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
mod collision;
pub use collision::Body;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug)]
pub struct Mesh {
    pub name: String,
    pub material: String,
    pub points: u32,
    pub vertices: u32,
    pub bounds: Option<Bounds>,
    pub triangles: u32,
    offset: usize,
    length: usize,
    stride: usize,
}

#[derive(Debug)]
pub struct Material {
    pub name: String,
    pub maps: [String; 5],
    pub flags: u32,
}

// 首帧所有位置点都参与计算，包括未被三角面引用的点。对外使用磁盘 XYZ。
#[derive(Debug)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

fn bounds(bytes: &[u8]) -> Result<Option<Bounds>> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in bytes.as_chunks::<12>().0 {
        for (axis, value) in point.as_chunks::<4>().0.iter().enumerate() {
            let n = f32::from_le_bytes(*value);
            ensure!(n.is_finite(), "非有限位置");
            min[axis] = min[axis].min(n);
            max[axis] = max[axis].max(n);
        }
    }
    let size: [f32; 3] = std::array::from_fn(|i| max[i] - min[i]);
    ensure!(size.iter().all(|x| x.is_finite()), "包围盒尺寸溢出");
    Ok(Some(Bounds { min, max }))
}

#[derive(Default, Debug)]
pub struct Bank {
    pub bodies: Vec<(String, usize, usize)>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub textures: Vec<(String, u32)>,
}

#[derive(Default, Serialize)]
pub struct Geometry {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uv: Vec<f32>,
    pub indices: Vec<u32>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n).context("BRF 记录截断")?;
        self.0 = tail;
        Ok(head)
    }
    fn int(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn text(&mut self) -> Result<String> {
        let n = self.int()? as usize;
        ensure!(n <= 4096, "BRF 名称长度异常");
        let bytes = self.take(n)?;
        let name = match std::str::from_utf8(bytes) {
            Ok(s) => s.into(),
            Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0,
        };
        Ok(name.trim_end_matches('\0').to_owned())
    }
    fn table(&mut self, width: usize) -> Result<u32> {
        let n = self.int()?;
        self.take((n as usize).checked_mul(width).context("记录过长")?)?;
        Ok(n)
    }
    fn body(&mut self, depth: u8) -> Result<()> {
        ensure!(depth < 32, "碰撞体嵌套过深");
        match self.text()?.as_str() {
            "composite" => {
                for _ in 0..self.int()? {
                    self.body(depth + 1)?;
                }
            }
            "sphere" => {
                self.take(20)?;
            }
            "capsule" => {
                self.take(32)?;
            }
            "face" => {
                self.table(12)?;
                self.take(4)?;
            }
            "manifold" => {
                self.table(12)?;
                for _ in 0..self.int()? {
                    self.take(8)?;
                    self.table(4)?;
                }
            }
            other => bail!("未知碰撞体 {other}"),
        }
        Ok(())
    }
    fn mesh(&mut self, name: String, warband: bool, size: usize) -> Result<Mesh> {
        let flags = self.int()?;
        let stride = match (warband, flags & 0x10000 != 0) {
            (false, _) => 36,
            (true, true) => 41,
            (true, false) => 28,
        };
        let material = self.text()?;
        let offset = size - self.0.len();
        let points = self.int()?;
        let bounds = bounds(self.take((points as usize).checked_mul(12).context("位置表过长")?)?)?;
        for _ in 0..self.int()? {
            self.take(4)?;
            self.table(8)?;
        }
        self.skip_morphs()?;
        let vertices = self.table(stride)?;
        let triangles = self.table(12)?;
        Ok(Mesh {
            name,
            material,
            points,
            bounds,
            vertices,
            triangles,
            offset,
            length: size - self.0.len() - offset,
            stride,
        })
    }
    // ---- 索引时只看表长，选中网格后校验绑定，无需分配整套蒙皮 ----
    fn check_weights(&mut self, points: usize) -> Result<()> {
        let bones = self.int()?;
        ensure!(bones == 0 || points <= 4_000_000, "蒙皮位置过多");
        for _ in 0..bones {
            u16::try_from(self.int()?).context("骨骼编号过大")?;
            for _ in 0..self.int()? {
                ensure!((self.int()? as usize) < points, "蒙皮位置越界");
                ensure!(f32::from_bits(self.int()?).is_finite(), "蒙皮权重非有限值");
            }
        }
        Ok(())
    }
    fn skip_morphs(&mut self) -> Result<()> {
        for _ in 0..self.int()? {
            self.take(4)?;
            self.table(12)?;
            self.table(12)?;
        }
        Ok(())
    }
    fn skeleton(&mut self) -> Result<()> {
        let n = self.int()?;
        ensure!(n <= 1024, "骨架过大");
        let mut parents = vec![];
        for _ in 0..n {
            parents.push(self.int()? as i32);
            self.text()?;
            self.take(4)?;
            for _ in 0..12 {
                ensure!(f32::from_bits(self.int()?).is_finite(), "骨架包含非有限值")
            }
        }
        for &id in &parents {
            let mut p = id;
            let mut depth = 0;
            while p >= 0 {
                ensure!(depth < n, "骨骼层级成环");
                p = *parents.get(p as usize).context("父骨骼超出范围")?;
                depth += 1;
            }
        }
        Ok(())
    }
    fn material(&mut self, name: String) -> Result<Material> {
        let flags = self.int()?;
        self.text()?;
        let mut maps: [String; 5] = Default::default();
        for slot in &mut maps {
            *slot = self.text()?;
        }
        self.take(16)?;
        Ok(Material { name, flags, maps })
    }
}

pub fn parse(bytes: &[u8]) -> Result<Bank> {
    let mut r = Reader(bytes);
    let mut bank = Bank::default();
    let mut warband = false;
    loop {
        let kind = r.text()?;
        let kind = kind.trim();
        if kind == "end" {
            ensure!(r.0.is_empty(), "BRF 末尾有额外字节");
            return Ok(bank);
        }
        if kind == "rfver" {
            ensure!(r.int()? == 1, "未知 BRF 版本");
            warband = true;
            continue;
        }
        let count = r.int()?;
        for _ in 0..count {
            let name = r.text()?;
            let payload = bytes.len() - r.0.len();
            match kind {
                "shader" => {
                    r.take(8)?;
                    r.text()?;
                    for _ in 0..r.int()? {
                        r.text()?;
                    }
                    r.table(16)?;
                }
                "skeleton" => r.skeleton()?,
                "skeleton_anim" => {
                    for _ in 0..r.int()? {
                        r.table(20)?;
                    }
                    r.table(16)?;
                }
                "mesh" => bank.meshes.push(r.mesh(name, warband, bytes.len())?),
                "texture" => {
                    bank.textures.push((name, r.int()?));
                }
                "material" => bank.materials.push(r.material(name)?),
                "body" => {
                    r.body(0)?;
                    bank.bodies
                        .push((name, payload, bytes.len() - r.0.len() - payload));
                }
                _ => bail!("未知 BRF 区段 {kind}"),
            }
        }
    }
}

fn floats(bytes: &[u8], dst: &mut Vec<f32>) -> Result<()> {
    for part in bytes.as_chunks::<4>().0 {
        let v = f32::from_le_bytes(*part);
        ensure!(v.is_finite(), "非有限坐标");
        dst.push(v);
    }
    Ok(())
}

fn read_record(path: &Path, offset: usize, length: usize) -> Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset as u64))?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}
impl Mesh {
    pub(crate) fn geometry(&self, path: &Path) -> Result<Geometry> {
        let bytes = read_record(path, self.offset, self.length)?;
        self.decode(&bytes)
    }
    fn decode(&self, bytes: &[u8]) -> Result<Geometry> {
        let mut r = Reader(bytes);
        let n = r.int()? as usize;
        ensure!(n == self.points as usize, "位置表已改变，请重新载入");
        let points = r.take(n.checked_mul(12).context("位置表过长")?)?;
        r.check_weights(n)?;
        r.skip_morphs()?;
        ensure!(r.int()? == self.vertices, "网格已改变，请重新载入");
        let mut geo = Geometry::default();
        for _ in 0..self.vertices {
            let idx = r.int()? as usize;
            ensure!(idx < n, "位置索引越界");
            floats(&points[idx * 12..idx * 12 + 12], &mut geo.positions)?;
            r.take(4)?;
            floats(r.take(12)?, &mut geo.normals)?;
            if self.stride == 41 {
                r.take(13)?;
            }
            floats(r.take(8)?, &mut geo.uv)?;
            let v = geo.uv.last_mut().unwrap();
            *v = 1.0 - *v;
            if self.stride == 36 {
                r.take(8)?;
            }
        }
        ensure!(r.int()? == self.triangles, "面数已改变，请重新载入");
        for _ in 0..self.triangles as usize * 3 {
            let idx = r.int()?;
            ensure!(idx < self.vertices, "三角面索引越界");
            geo.indices.push(idx);
        }
        Ok(geo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_truncated_input() {
        let end = b"\x03\0\0\0end";
        assert!(parse(end).is_ok());
        for i in 0..end.len() {
            assert!(parse(&end[..i]).is_err());
        }
    }
    #[test]
    fn static_geometry_checks_bone_and_weight_ranges() {
        let check = |bone: u32, idx: u32, weight: f32| {
            let bytes: Vec<_> = [1, bone, 1, idx, weight.to_bits()]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect();
            Reader(&bytes).check_weights(1)
        };
        assert!(check(0, 0, 1.0).is_ok());
        assert!(check(65_536, 0, 0.5).is_err());
        assert!(check(0, 1, 1.0).is_err());
        assert!(check(0, 0, f32::NAN).is_err());
    }

    #[test]
    fn reads_texture() {
        let bank =
            parse(b"\x07\0\0\0texture\x01\0\0\0\x05\0\0\0a.dds\0\0\0\0\x03\0\0\0end").unwrap();
        assert_eq!(bank.textures, [("a.dds".to_owned(), 0)]);
    }

    #[test]
    fn decodes_shared_positions_and_checks_indices() {
        // 两个顶点共享位置，但各有自己的 UV。
        let mut data = vec![];
        for word in [1, 1.0f32.to_bits(), 0, 0, 0, 0, 2] {
            data.extend(word.to_le_bytes());
        }
        for u in [0.0f32, 1.0] {
            for word in [0, 0, 0, 0, 1.0f32.to_bits(), u.to_bits(), 0] {
                data.extend(word.to_le_bytes());
            }
        }
        for word in [1u32, 0, 1, 0] {
            data.extend(word.to_le_bytes());
        }
        let mesh = Mesh {
            name: "sample".into(),
            material: "cloth".into(),
            points: 1,
            bounds: None,
            vertices: 2,
            triangles: 1,
            offset: 0,
            length: data.len(),
            stride: 28,
        };
        let g = mesh.decode(&data).unwrap();
        assert_eq!(g.positions, [1., 0., 0., 1., 0., 0.]);
        assert_eq!(g.uv, [0., 1., 1., 1.]);
        assert_eq!(g.indices, [0, 1, 0]);
        let last = data.len() - 4;
        data[last] = 2;
        assert!(mesh.decode(&data).is_err());
    }

    #[test]
    fn bounds_keep_file_axes_and_offset() {
        let data: Vec<u8> = [2.0f32, -4., 7., 6., 2., -1.]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let b = bounds(&data).unwrap().unwrap();
        assert_eq!(b.min, [2., -4., -1.]);
        assert_eq!(b.max, [6., 2., 7.]);
        assert!(bounds(&[]).unwrap().is_none());
    }
}
