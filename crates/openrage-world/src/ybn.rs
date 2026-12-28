// Invisible walls still count as witnesses.
//! YBN collision foundation — ORKB `fmt.ybn.foundation`.
//!
//! Semantic AABB / sphere extents from public CodeWalker `Bounds` fields
//! (`BoxMin`, `BoxMax`, `SphereCenter`, `SphereRadius` in Bounds.cs @ pinned
//! `src.codewalker`). This is **not** a YBN binary parser — fixtures and debug
//! draw only.

use openrage_math::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    pub fn center(self) -> Vec3 {
        Vec3::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
            (self.min.z + self.max.z) * 0.5,
        )
    }

    pub fn contains_point(self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }

    /// Twelve edges as (a, b) corners for line-list debug draw.
    pub fn wireframe_edges(self) -> [([f32; 3], [f32; 3]); 12] {
        let x0 = self.min.x;
        let y0 = self.min.y;
        let z0 = self.min.z;
        let x1 = self.max.x;
        let y1 = self.max.y;
        let z1 = self.max.z;
        let c = |x, y, z| [x, y, z];
        [
            (c(x0, y0, z0), c(x1, y0, z0)),
            (c(x1, y0, z0), c(x1, y1, z0)),
            (c(x1, y1, z0), c(x0, y1, z0)),
            (c(x0, y1, z0), c(x0, y0, z0)),
            (c(x0, y0, z1), c(x1, y0, z1)),
            (c(x1, y0, z1), c(x1, y1, z1)),
            (c(x1, y1, z1), c(x0, y1, z1)),
            (c(x0, y1, z1), c(x0, y0, z1)),
            (c(x0, y0, z0), c(x0, y0, z1)),
            (c(x1, y0, z0), c(x1, y0, z1)),
            (c(x1, y1, z0), c(x1, y1, z1)),
            (c(x0, y1, z0), c(x0, y1, z1)),
        ]
    }
}

/// One collision bound's extents (Bound box + optional bounding sphere).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CollisionBound {
    pub name: String,
    /// CodeWalker `BoxMin` / `BoxMax`.
    pub aabb: Aabb,
    /// CodeWalker `SphereCenter` / radius when known; zero radius = unused.
    #[serde(default)]
    pub sphere_center: Vec3,
    #[serde(default)]
    pub sphere_radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct YbnDocument {
    pub name: String,
    pub bounds: Vec<CollisionBound>,
    pub orkb_ids: Vec<String>,
}

impl YbnDocument {
    pub fn empty(name: &str) -> Self {
        Self {
            name: name.into(),
            bounds: Vec::new(),
            orkb_ids: vec!["fmt.ybn.foundation".into()],
        }
    }

    pub fn from_json_str(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    pub fn from_path(path: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
        let s = std::fs::read_to_string(path)?;
        serde_json::from_str(&s)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Union AABB of all bounds (for framing).
    pub fn union_aabb(&self) -> Option<Aabb> {
        let mut iter = self.bounds.iter().map(|b| b.aabb);
        let first = iter.next()?;
        let mut u = first;
        for a in iter {
            u.min.x = u.min.x.min(a.min.x);
            u.min.y = u.min.y.min(a.min.y);
            u.min.z = u.min.z.min(a.min.z);
            u.max.x = u.max.x.max(a.max.x);
            u.max.y = u.max.y.max(a.max.y);
            u.max.z = u.max.z.max(a.max.z);
        }
        Some(u)
    }

    /// All wireframe edges for debug overlay.
    pub fn wireframe_edges(&self) -> Vec<([f32; 3], [f32; 3])> {
        let mut out = Vec::with_capacity(self.bounds.len() * 12);
        for b in &self.bounds {
            out.extend(b.aabb.wireframe_edges());
        }
        out
    }
}

/// Back-compat alias used by earlier stubs.
pub type CollisionBounds = YbnDocument;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wireframe_has_twelve_edges() {
        let a = Aabb::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(a.wireframe_edges().len(), 12);
        assert!(a.contains_point(Vec3::new(0.5, 1.0, 1.5)));
        assert!(!a.contains_point(Vec3::new(2.0, 0.0, 0.0)));
    }

    #[test]
    fn fixture_loads() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block_bounds.json"
        );
        let doc = YbnDocument::from_path(path).unwrap();
        assert_eq!(doc.bounds.len(), 3);
        assert_eq!(doc.wireframe_edges().len(), 36);
        assert!(doc.union_aabb().is_some());
    }
}
