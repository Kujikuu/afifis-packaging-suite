//! Polygons as plain point lists. The last point joins back to the first.

use crate::{pt, BBox, P2};
use geo::{BooleanOps, Buffer, Coord, LineString, MultiPolygon, Polygon};

pub type Poly = Vec<P2>;

/// A filled area with optional holes in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Region {
    pub outer: Poly,
    pub holes: Vec<Poly>,
}

impl Region {
    pub fn area(&self) -> f64 {
        area(&self.outer).abs() - self.holes.iter().map(|h| area(h).abs()).sum::<f64>()
    }
    pub fn contains(&self, p: P2) -> bool {
        contains(&self.outer, p) && !self.holes.iter().any(|h| contains(h, p))
    }
}

/// Signed area. Positive when the points go counter-clockwise.
pub fn area(p: &[P2]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].cross(p[(i + 1) % n])).sum::<f64>() * 0.5
}

pub fn perimeter(p: &[P2]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].dist(p[(i + 1) % n])).sum()
}

pub fn bbox(p: &[P2]) -> BBox {
    BBox::of(p.iter().copied())
}

pub fn centroid(p: &[P2]) -> P2 {
    let a = area(p);
    if a.abs() < 1e-12 {
        return bbox(p).center();
    }
    let n = p.len();
    let mut c = pt(0.0, 0.0);
    for i in 0..n {
        let (u, v) = (p[i], p[(i + 1) % n]);
        c = c + (u + v) * u.cross(v);
    }
    c / (6.0 * a)
}

/// Even-odd test: true when `q` is inside.
pub fn contains(p: &[P2], q: P2) -> bool {
    let n = p.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (p[i], p[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A point that is surely inside, even for shapes like a U.
pub fn inner_point(p: &[P2]) -> P2 {
    let c = centroid(p);
    if contains(p, c) {
        return c;
    }
    let b = bbox(p);
    let mut best = (0.0, c);
    for k in 1..12 {
        let y = b.min.y + b.h() * (k as f64 + 0.137) / 12.3;
        let mut xs: Vec<f64> = Vec::new();
        for i in 0..p.len() {
            let (u, v) = (p[i], p[(i + 1) % p.len()]);
            if (u.y > y) != (v.y > y) {
                xs.push(u.x + (v.x - u.x) * (y - u.y) / (v.y - u.y));
            }
        }
        xs.sort_by(f64::total_cmp);
        for w in xs.chunks_exact(2) {
            if w[1] - w[0] > best.0 {
                best = (w[1] - w[0], pt((w[0] + w[1]) * 0.5, y));
            }
        }
    }
    best.1
}

fn to_geo(r: &Region) -> Polygon<f64> {
    let ring = |p: &Poly| LineString::from(p.iter().map(|q| Coord { x: q.x, y: q.y }).collect::<Vec<_>>());
    Polygon::new(ring(&r.outer), r.holes.iter().map(ring).collect())
}

fn from_geo(m: &MultiPolygon<f64>) -> Vec<Region> {
    let ring = |l: &LineString<f64>| {
        let mut v: Poly = l.coords().map(|c| pt(c.x, c.y)).collect();
        if v.len() > 1 && v[0].near(v[v.len() - 1], 1e-9) {
            v.pop();
        }
        v
    };
    m.iter().map(|p| Region { outer: ring(p.exterior()), holes: p.interiors().iter().map(ring).collect() }).filter(|r| r.outer.len() >= 3).collect()
}

/// Grows (positive) or shrinks (negative) areas by `d`.
pub fn offset(regions: &[Region], d: f64) -> Vec<Region> {
    let m = MultiPolygon::new(regions.iter().map(to_geo).collect());
    from_geo(&m.buffer(d))
}

pub fn union(regions: &[Region]) -> Vec<Region> {
    let mut acc = MultiPolygon::<f64>::new(vec![]);
    for r in regions {
        acc = acc.union(&to_geo(r));
    }
    from_geo(&acc)
}

/// What is left of `a` after taking `b` away.
pub fn difference(a: &[Region], b: &[Region]) -> Vec<Region> {
    let ma = MultiPolygon::new(a.iter().map(to_geo).collect());
    let mb = MultiPolygon::new(b.iter().map(to_geo).collect());
    from_geo(&ma.difference(&mb))
}

pub fn intersection(a: &[Region], b: &[Region]) -> Vec<Region> {
    let ma = MultiPolygon::new(a.iter().map(to_geo).collect());
    let mb = MultiPolygon::new(b.iter().map(to_geo).collect());
    from_geo(&ma.intersection(&mb))
}

/// How far `b` must move along +x so that it just clears `a`. `None` when the two never
/// share a horizontal line, so nothing limits the move. The answer is exact for polygons.
pub fn slide_x(a: &[P2], b: &[P2]) -> Option<f64> {
    let mut best = f64::NEG_INFINITY;
    // The tightest spot is always at a corner of one shape against a side of the other.
    let mut check = |corners: &[P2], sides: &[P2], sign: f64| {
        let n = sides.len();
        for i in 0..n {
            let (u, v) = (sides[i], sides[(i + 1) % n]);
            let (lo, hi) = if u.y <= v.y { (u, v) } else { (v, u) };
            for q in corners {
                if q.y < lo.y - 1e-9 || q.y > hi.y + 1e-9 {
                    continue;
                }
                let xs = if hi.y - lo.y < 1e-9 {
                    [u.x, v.x]
                } else {
                    let x = lo.x + (hi.x - lo.x) * ((q.y - lo.y) / (hi.y - lo.y)).clamp(0.0, 1.0);
                    [x, x]
                };
                for x in xs {
                    best = best.max((q.x - x) * sign);
                }
            }
        }
    };
    check(a, b, 1.0);
    check(b, a, -1.0);
    (best > f64::NEG_INFINITY).then_some(best)
}

/// True when the two shapes share some area.
pub fn overlaps(a: &[P2], b: &[P2]) -> bool {
    if !bbox(a).touches(&bbox(b)) {
        return false;
    }
    let (ra, rb) = (Region { outer: a.to_vec(), holes: vec![] }, Region { outer: b.to_vec(), holes: vec![] });
    intersection(&[ra], &[rb]).iter().map(Region::area).sum::<f64>() > 1e-3
}

/// Triangles that fill a region, as indices into the returned points.
pub fn triangulate(r: &Region) -> (Vec<P2>, Vec<[usize; 3]>) {
    use geo::TriangulateEarcut;
    let raw = to_geo(r).earcut_triangulation();
    let pts = raw.vertices.iter().map(|v| pt(v[0], v[1])).collect();
    let tris = raw.triangle_indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    (pts, tris)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, s: f64) -> Poly {
        vec![pt(x, y), pt(x + s, y), pt(x + s, y + s), pt(x, y + s)]
    }

    #[test]
    fn slide_finds_the_touching_distance() {
        let d = slide_x(&square(0.0, 0.0, 10.0), &square(2.0, 5.0, 10.0)).unwrap();
        assert!((d - 8.0).abs() < 1e-9);
        assert!(slide_x(&square(0.0, 0.0, 10.0), &square(0.0, 20.0, 10.0)).is_none());
    }

    #[test]
    fn offset_and_boolean_areas() {
        let r = Region { outer: square(0.0, 0.0, 10.0), holes: vec![] };
        let shrunk = offset(std::slice::from_ref(&r), -1.0);
        assert!((shrunk[0].area() - 64.0).abs() < 1e-3);
        let cut = difference(&[r], &[Region { outer: square(5.0, 5.0, 10.0), holes: vec![] }]);
        assert!((cut[0].area() - 75.0).abs() < 1e-6);
    }

    #[test]
    fn triangles_cover_a_shape_with_a_hole() {
        let r = Region { outer: square(0.0, 0.0, 10.0), holes: vec![square(4.0, 4.0, 2.0)] };
        let (p, t) = triangulate(&r);
        let sum: f64 = t.iter().map(|t| area(&[p[t[0]], p[t[1]], p[t[2]]]).abs()).sum();
        assert!((sum - 96.0).abs() < 1e-6);
    }
}
