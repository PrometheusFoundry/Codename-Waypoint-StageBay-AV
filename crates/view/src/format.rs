//! Data model and the compact binary form sent to the UI.

pub const MAGIC: &[u8; 4] = b"SBV1";

#[derive(Clone, Debug, PartialEq)]
pub struct ViewLayer {
    pub name: String,
    /// The layer's own colour (what the layer panel shows).
    pub rgb: [u8; 3],
    /// Off or frozen in the file: hidden at first, the user can show it.
    pub off: bool,
    pub strokes: u32,
}

/// One polyline: `len` points starting at point index `start` of its group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub start: u32,
    pub len: u32,
    /// min x, min y, max x, max y (relative to the origin).
    pub bbox: [f32; 4],
}

/// Strokes of one layer in one colour. Runs are sorted largest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub layer: u32,
    pub rgb: [u8; 3],
    pub runs: Vec<Run>,
    /// x, y pairs.
    pub coords: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewText {
    pub layer: u32,
    pub rgb: [u8; 3],
    pub at: [f32; 2],
    pub height: f32,
    /// Radians, counter-clockwise.
    pub rotation: f32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawingView {
    /// Drawing coordinates of the (0,0) of every stored point.
    pub origin: [f64; 2],
    /// min x, min y, max x, max y in drawing coordinates (everything drawn).
    pub extents: [f64; 4],
    /// The box of the dense part of the drawing: strays far from the plan
    /// (a lone marker kilometres away) do not count. "Fit" frames this one;
    /// `extents` stays reachable by zooming out.
    pub core: [f64; 4],
    pub layers: Vec<ViewLayer>,
    pub groups: Vec<Group>,
    pub texts: Vec<ViewText>,
    /// Entities that were read but not drawn, by kind (meshes, solids...).
    pub skipped: Vec<(String, u32)>,
    /// True when the point budget stopped the block expansion.
    pub truncated: bool,
}

impl DrawingView {
    pub fn stroke_count(&self) -> usize {
        self.groups.iter().map(|g| g.runs.len()).sum()
    }
    pub fn point_count(&self) -> usize {
        self.groups.iter().map(|g| g.coords.len() / 2).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid drawing view: {}", self.0)
    }
}

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
}

struct R<'a>(&'a [u8], usize);
impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.1.checked_add(n).filter(|&e| e <= self.0.len());
        let end = end.ok_or_else(|| DecodeError("truncated".into()))?;
        let s = &self.0[self.1..end];
        self.1 = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, DecodeError> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| DecodeError("bad text".into()))
    }
    /// A count that cannot exceed what is left (4 bytes minimum per item).
    fn count(&mut self, min_item: usize) -> Result<usize, DecodeError> {
        let n = self.u32()? as usize;
        if n.saturating_mul(min_item) > self.0.len() - self.1 {
            return Err(DecodeError("count larger than the data".into()));
        }
        Ok(n)
    }
}

impl DrawingView {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(self.point_count() * 8 + 4096));
        w.0.extend_from_slice(MAGIC);
        w.f64(self.origin[0]);
        w.f64(self.origin[1]);
        for v in self.extents.into_iter().chain(self.core) {
            w.f64(v);
        }
        w.u8(self.truncated as u8);
        w.u32(self.layers.len() as u32);
        for l in &self.layers {
            w.str(&l.name);
            w.0.extend_from_slice(&l.rgb);
            w.u8(l.off as u8);
            w.u32(l.strokes);
        }
        w.u32(self.groups.len() as u32);
        for g in &self.groups {
            w.u32(g.layer);
            w.0.extend_from_slice(&g.rgb);
            w.u32(g.runs.len() as u32);
            for r in &g.runs {
                w.u32(r.start);
                w.u32(r.len);
                for v in r.bbox {
                    w.f32(v);
                }
            }
            w.u32((g.coords.len() / 2) as u32);
            for &c in &g.coords {
                w.f32(c);
            }
        }
        w.u32(self.texts.len() as u32);
        for t in &self.texts {
            w.u32(t.layer);
            w.0.extend_from_slice(&t.rgb);
            w.f32(t.at[0]);
            w.f32(t.at[1]);
            w.f32(t.height);
            w.f32(t.rotation);
            w.str(&t.text);
        }
        w.u32(self.skipped.len() as u32);
        for (k, n) in &self.skipped {
            w.str(k);
            w.u32(*n);
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<DrawingView, DecodeError> {
        let mut r = R(bytes, 0);
        if r.take(4)? != MAGIC {
            return Err(DecodeError("not a drawing view".into()));
        }
        let origin = [r.f64()?, r.f64()?];
        let extents = [r.f64()?, r.f64()?, r.f64()?, r.f64()?];
        let core = [r.f64()?, r.f64()?, r.f64()?, r.f64()?];
        let truncated = r.u8()? != 0;
        let n = r.count(12)?;
        let mut layers = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.str()?;
            let c = r.take(3)?;
            let rgb = [c[0], c[1], c[2]];
            let off = r.u8()? != 0;
            layers.push(ViewLayer {
                name,
                rgb,
                off,
                strokes: r.u32()?,
            });
        }
        let n = r.count(11)?;
        let mut groups = Vec::with_capacity(n);
        for _ in 0..n {
            let layer = r.u32()?;
            if layer as usize >= layers.len() {
                return Err(DecodeError("group names a missing layer".into()));
            }
            let c = r.take(3)?;
            let rgb = [c[0], c[1], c[2]];
            let nr = r.count(24)?;
            let mut runs = Vec::with_capacity(nr);
            for _ in 0..nr {
                runs.push(Run {
                    start: r.u32()?,
                    len: r.u32()?,
                    bbox: [r.f32()?, r.f32()?, r.f32()?, r.f32()?],
                });
            }
            let np = r.count(8)?;
            for run in &runs {
                if (run.start as usize).saturating_add(run.len as usize) > np {
                    return Err(DecodeError("stroke outside its points".into()));
                }
            }
            let mut coords = Vec::with_capacity(np * 2);
            for _ in 0..np * 2 {
                coords.push(r.f32()?);
            }
            groups.push(Group {
                layer,
                rgb,
                runs,
                coords,
            });
        }
        let n = r.count(28)?;
        let mut texts = Vec::with_capacity(n);
        for _ in 0..n {
            let layer = r.u32()?;
            let c = r.take(3)?;
            let rgb = [c[0], c[1], c[2]];
            texts.push(ViewText {
                layer,
                rgb,
                at: [r.f32()?, r.f32()?],
                height: r.f32()?,
                rotation: r.f32()?,
                text: r.str()?,
            });
        }
        let n = r.count(8)?;
        let mut skipped = Vec::with_capacity(n);
        for _ in 0..n {
            skipped.push((r.str()?, r.u32()?));
        }
        Ok(DrawingView {
            origin,
            extents,
            core,
            layers,
            groups,
            texts,
            skipped,
            truncated,
        })
    }
}
