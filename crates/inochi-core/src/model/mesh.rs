use glam::Vec2;
use serde::{Deserialize, Serialize};

/// 2D triangle mesh for a `Part` or `MeshGroup`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshData {
    /// Vertex positions in local node space (pixels).
    pub verts: Vec<Vec2>,
    /// Normalized texture coordinates `[0.0, 1.0]`.
    pub uvs: Vec<Vec2>,
    /// Triangle indices (triples into `verts` / `uvs`).
    pub indices: Vec<u16>,
    /// Mesh origin offset in local node space.
    #[serde(default)]
    pub origin: Vec2,
}

impl Default for MeshData {
    fn default() -> Self {
        Self::quad(256.0, 256.0)
    }
}

impl MeshData {
    /// Creates a centered 4-vertex, 2-triangle quad mesh for a texture of `(width, height)`.
    pub fn quad(width: f32, height: f32) -> Self {
        let hw = width * 0.5;
        let hh = height * 0.5;
        Self {
            verts: vec![
                Vec2::new(-hw, -hh),
                Vec2::new(hw, -hh),
                Vec2::new(hw, hh),
                Vec2::new(-hw, hh),
            ],
            uvs: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            origin: Vec2::ZERO,
        }
    }

    /// Creates a subdivided grid mesh with `cols x rows` quads (`cols >= 1, rows >= 1`).
    pub fn grid(width: f32, height: f32, cols: usize, rows: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let hw = width * 0.5;
        let hh = height * 0.5;

        let mut verts = Vec::with_capacity((cols + 1) * (rows + 1));
        let mut uvs = Vec::with_capacity((cols + 1) * (rows + 1));
        let mut indices = Vec::with_capacity(cols * rows * 6);

        for r in 0..=rows {
            let v = r as f32 / rows as f32;
            let y = -hh + v * height;
            for c in 0..=cols {
                let u = c as f32 / cols as f32;
                let x = -hw + u * width;
                verts.push(Vec2::new(x, y));
                uvs.push(Vec2::new(u, v));
            }
        }

        let stride = cols + 1;
        for r in 0..rows {
            for c in 0..cols {
                let i0 = (r * stride + c) as u16;
                let i1 = i0 + 1;
                let i2 = ((r + 1) * stride + c + 1) as u16;
                let i3 = ((r + 1) * stride + c) as u16;
                indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
            }
        }

        Self {
            verts,
            uvs,
            indices,
            origin: Vec2::ZERO,
        }
    }

    /// Returns `(min, max)` bounding box of `verts`.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        if self.verts.is_empty() {
            return (Vec2::ZERO, Vec2::ZERO);
        }
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for &v in &self.verts {
            min = min.min(v);
            max = max.max(v);
        }
        (min, max)
    }

    /// Adds a vertex at `pos`, computing its UV from the current bounding box (or `[0.5, 0.5]`).
    pub fn add_vertex(&mut self, pos: Vec2) -> usize {
        let (min, max) = self.bounds();
        let size = max - min;
        let uv = if size.x.abs() > 1e-4 && size.y.abs() > 1e-4 {
            (pos - min) / size
        } else {
            Vec2::splat(0.5)
        };
        let idx = self.verts.len();
        self.verts.push(pos);
        self.uvs.push(uv);
        idx
    }

    /// Removes a vertex at `idx` and re-triangulates if needed.
    pub fn remove_vertex(&mut self, idx: usize) {
        if idx >= self.verts.len() {
            return;
        }
        self.verts.remove(idx);
        if idx < self.uvs.len() {
            self.uvs.remove(idx);
        }
        self.auto_triangulate();
    }

    /// Recomputes `indices` using Bowyer-Watson 2D Delaunay triangulation.
    ///
    /// If there are fewer than 3 vertices, `indices` is cleared.
    pub fn auto_triangulate(&mut self) {
        self.indices.clear();
        let n = self.verts.len();
        if n < 3 {
            return;
        }

        let (min, max) = self.bounds();
        let delta = (max - min).max(Vec2::splat(1.0));
        let dmax = delta.x.max(delta.y);
        let mid = (min + max) * 0.5;

        // Super-triangle vertices appended after real vertices.
        let mut pts = self.verts.clone();
        let st0 = pts.len();
        pts.push(Vec2::new(mid.x - 20.0 * dmax, mid.y - dmax));
        let st1 = pts.len();
        pts.push(Vec2::new(mid.x, mid.y + 20.0 * dmax));
        let st2 = pts.len();
        pts.push(Vec2::new(mid.x + 20.0 * dmax, mid.y - dmax));

        let mut triangles: Vec<[usize; 3]> = vec![[st0, st1, st2]];

        for (p_idx, &p) in self.verts.iter().enumerate() {
            let mut bad_tris = Vec::new();
            for (t_idx, &tri) in triangles.iter().enumerate() {
                if in_circumcircle(p, pts[tri[0]], pts[tri[1]], pts[tri[2]]) {
                    bad_tris.push(t_idx);
                }
            }

            // Collect boundary edges of the polygonal hole.
            let mut polygon_edges: Vec<[usize; 2]> = Vec::new();
            for &t_idx in &bad_tris {
                let tri = triangles[t_idx];
                let edges = [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]];
                for edge in edges {
                    let shared = bad_tris.iter().any(|&other_idx| {
                        if other_idx == t_idx {
                            return false;
                        }
                        let o = triangles[other_idx];
                        let o_edges = [[o[0], o[1]], [o[1], o[2]], [o[2], o[0]]];
                        o_edges.iter().any(|&oe| {
                            (oe[0] == edge[0] && oe[1] == edge[1])
                                || (oe[0] == edge[1] && oe[1] == edge[0])
                        })
                    });
                    if !shared {
                        polygon_edges.push(edge);
                    }
                }
            }

            // Remove bad triangles (in reverse index order).
            bad_tris.sort_unstable_by(|a, b| b.cmp(a));
            for t_idx in bad_tris {
                triangles.swap_remove(t_idx);
            }

            // Re-triangulate the hole with p_idx.
            for edge in polygon_edges {
                let mut tri = [edge[0], edge[1], p_idx];
                // Ensure counter-clockwise winding.
                if orient2d(pts[tri[0]], pts[tri[1]], pts[tri[2]]) < 0.0 {
                    tri.swap(0, 1);
                }
                triangles.push(tri);
            }
        }

        // Keep only triangles that don't reference the super-triangle.
        for tri in triangles {
            if tri[0] < n && tri[1] < n && tri[2] < n {
                // Skip degenerate zero-area triangles.
                if orient2d(pts[tri[0]], pts[tri[1]], pts[tri[2]]).abs() > 1e-5 {
                    self.indices.push(tri[0] as u16);
                    self.indices.push(tri[1] as u16);
                    self.indices.push(tri[2] as u16);
                }
            }
        }
    }
}

#[inline]
fn orient2d(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn in_circumcircle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let (a, b, c) = if orient2d(a, b, c) >= 0.0 {
        (a, b, c)
    } else {
        (a, c, b)
    };
    let ax = a.x - p.x;
    let ay = a.y - p.y;
    let bx = b.x - p.x;
    let by = b.y - p.y;
    let cx = c.x - p.x;
    let cy = c.y - p.y;

    let det = (ax * ax + ay * ay) * (bx * cy - cx * by)
        - (bx * bx + by * by) * (ax * cy - cx * ay)
        + (cx * cx + cy * cy) * (ax * by - bx * ay);
    det > 1e-6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_and_grid_valid() {
        let q = MeshData::quad(100.0, 200.0);
        assert_eq!(q.verts.len(), 4);
        assert_eq!(q.indices.len(), 6);

        let g = MeshData::grid(100.0, 100.0, 3, 2);
        assert_eq!(g.verts.len(), 12);
        assert_eq!(g.indices.len(), 3 * 2 * 6);
        for &idx in &g.indices {
            assert!((idx as usize) < g.verts.len());
        }
    }

    #[test]
    fn delaunay_triangulation_produces_valid_mesh() {
        let mut m = MeshData::quad(100.0, 100.0);
        m.add_vertex(Vec2::new(0.0, 0.0));
        m.add_vertex(Vec2::new(15.0, -20.0));
        m.auto_triangulate();
        assert!(!m.indices.is_empty());
        assert_eq!(m.indices.len() % 3, 0);
        for &idx in &m.indices {
            assert!((idx as usize) < m.verts.len());
        }
    }
}
