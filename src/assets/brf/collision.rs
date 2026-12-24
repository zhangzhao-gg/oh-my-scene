/*
 * [INPUT]: BRF 碰撞体记录的文件范围
 * [OUTPUT]: 多面体、面片、球和胶囊的本地坐标
 * [POS]: 碰撞数据按名称延迟读取，不影响普通网格解码
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use super::{Context, Path, Read, Reader, Result, Seek, SeekFrom, Serialize, bail, ensure};
type Point = [f32; 3];
#[derive(Serialize, Default)]
pub struct Body {
    pub triangles: Vec<[Point; 3]>,
    pub capsules: Vec<(Point, Point, f32)>,
}
impl Body {
    pub(crate) fn read(path: &Path, start: usize, len: usize) -> Result<Self> {
        ensure!(len <= 64 * 1024 * 1024, "碰撞体过大");
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(start as u64))?;
        let mut data = vec![0; len];
        file.read_exact(&mut data)?;
        let mut r = Reader(&data);
        let mut b = Self::default();
        b.decode(&mut r, 0)?;
        ensure!(r.0.is_empty(), "碰撞体记录长度不符");
        Ok(b)
    }
    fn decode(&mut self, r: &mut Reader, depth: u8) -> Result<()> {
        ensure!(depth < 32, "碰撞体嵌套过深");
        let kind = r.text()?;
        match kind.as_str() {
            "composite" => {
                for _ in 0..r.int()? {
                    self.decode(r, depth + 1)?;
                }
            }
            "capsule" | "sphere" => {
                let radius = scalar(r)?.abs();
                let a = point(r)?;
                let b = if kind == "sphere" { a } else { point(r)? };
                r.int()?;
                self.capsules.push((a, b, radius));
            }
            "manifold" | "face" => {
                let n = r.int()?;
                ensure!(n <= 1_000_000, "碰撞体点过多");
                let points = (0..n).map(|_| point(r)).collect::<Result<Vec<_>>>()?;
                if kind == "face" {
                    self.fan(&points)?;
                    r.int()?;
                    return Ok(());
                }
                for _ in 0..r.int()? {
                    r.take(8)?;
                    let mut face = vec![];
                    for _ in 0..r.int()? {
                        let i = r.int()? as usize;
                        face.push(*points.get(i).context("碰撞面索引越界")?);
                    }
                    self.fan(&face)?;
                }
            }
            _ => bail!("未知碰撞体 {kind}"),
        }
        Ok(())
    }
    fn fan(&mut self, points: &[Point]) -> Result<()> {
        ensure!(
            self.triangles.len() + points.len() <= 1_000_002,
            "碰撞面过多"
        );
        for t in points.windows(3) {
            self.triangles.push([points[0], t[1], t[2]]);
        }
        Ok(())
    }
}
fn scalar(r: &mut Reader) -> Result<f32> {
    let v = f32::from_bits(r.int()?);
    ensure!(v.is_finite(), "非有限碰撞坐标");
    Ok(v)
}
fn point(r: &mut Reader) -> Result<Point> {
    Ok([scalar(r)?, scalar(r)?, scalar(r)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn encoded(s: &str) -> Vec<u8> {
        let mut raw = (s.len() as u32).to_le_bytes().to_vec();
        raw.extend(s.as_bytes());
        raw
    }
    #[test]
    fn compound_body() {
        let mut bytes = encoded("composite");
        bytes.extend(2u32.to_le_bytes());
        bytes.extend(encoded("face"));
        bytes.extend(4u32.to_le_bytes());
        for n in [0f32, 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0.] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend([0; 4]);
        bytes.extend(encoded("sphere"));
        for n in [2f32, 1., 1., 1.] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend([0; 4]);
        let mut b = Body::default();
        b.decode(&mut Reader(&bytes), 0).unwrap();
        assert_eq!(b.triangles.len(), 2);
        assert_eq!(b.capsules[0], ([1.; 3], [1.; 3], 2.));
    }
}
