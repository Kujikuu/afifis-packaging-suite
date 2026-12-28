//! Small geometry helpers that several of the production modules share.

use geo::{unary_union, Buffer, Coord, LineString, Polygon};
use tayya_geom::poly::{self, Poly, Region};
use tayya_geom::region::simplify;
use tayya_geom::{arc_from_three_points, pt, BBox, Curve, Xf, P2};
use tayya_model::style::{self, StyleId};
use tayya_model::{Geom, Layer, Object};

/// Turns by a quarter `n` times, counter-clockwise, without any rounding.
pub fn quarter(n: u8) -> Xf {
    let (c, s) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][usize::from(n % 4)];
    Xf { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
}

pub fn move_poly(p: &[P2], m: &Xf) -> Poly {
    p.iter().map(|q| m.apply(*q)).collect()
}

pub fn shape_box(shape: &[Poly]) -> BBox {
    BBox::of(shape.iter().flatten().copied())
}

pub fn solid(outer: Poly) -> Region {
    Region { outer, holes: vec![] }
}

pub fn box_poly(b: &BBox) -> Poly {
    b.corners().to_vec()
}

/// A ring for the geometry library, with its points going the way that library wants.
pub fn ring(p: impl IntoIterator<Item = P2>, ccw: bool) -> LineString<f64> {
    let mut v: Poly = p.into_iter().collect();
    if (poly::area(&v) > 0.0) != ccw {
        v.reverse();
    }
    LineString::from(v.iter().map(|q| Coord { x: q.x, y: q.y }).collect::<Vec<_>>())
}

fn region(p: &Polygon<f64>) -> Region {
    let ring = |l: &LineString<f64>| {
        let mut v: Poly = l.coords().map(|c| pt(c.x, c.y)).collect();
        v.pop();
        v
    };
    Region { outer: ring(p.exterior()), holes: p.interiors().iter().map(ring).collect() }
}

/// Everything nearer than `d` to a path of points, with round ends.
pub fn around(path: &[P2], d: f64) -> Vec<Region> {
    let line = LineString::from(path.iter().map(|p| Coord { x: p.x, y: p.y }).collect::<Vec<_>>());
    line.buffer(d).iter().map(region).collect()
}

/// Joins areas that may lie on top of each other.
pub fn cover(r: &[Region]) -> Vec<Region> {
    let one = |r: &Region| Polygon::new(ring(r.outer.iter().copied(), true), r.holes.iter().map(|h| ring(h.iter().copied(), false)).collect());
    let all: Vec<Polygon<f64>> = r.iter().map(one).collect();
    unary_union(&all).iter().map(region).filter(|r| r.outer.len() >= 3).collect()
}

/// What is left of `a` without `b`. `poly::difference` alone would count a place that is
/// covered twice by `b` as not covered at all.
pub fn take_away(a: &[Region], b: &[Region]) -> Vec<Region> {
    if b.is_empty() {
        a.to_vec()
    } else {
        poly::difference(a, &cover(b))
    }
}

/// Parameter of the place that is `s` mm along the curve.
pub fn at_length(c: &Curve, s: f64) -> f64 {
    let len = c.len();
    if !matches!(c, Curve::Bezier { .. }) {
        return if len > 0.0 { s / len } else { 0.0 };
    }
    let n = 200;
    let mut gone = 0.0;
    for i in 0..n {
        let (t0, t1) = (f64::from(i) / f64::from(n), f64::from(i + 1) / f64::from(n));
        let step = c.at(t0).dist(c.at(t1));
        if gone + step >= s && step > 0.0 {
            return t0 + (t1 - t0) * ((s - gone) / step).max(0.0);
        }
        gone += step;
    }
    1.0
}

/// A polygon as lines and arcs. Runs of short sides that follow one circle become a single
/// arc again, so machines don't have to stop at every little corner.
pub fn poly_curves(p: &[P2]) -> Vec<Curve> {
    let p = simplify(p, 1e-4);
    let n = p.len();
    if n < 3 {
        return vec![];
    }
    if let Some(c) = whole_circle(&p) {
        return vec![c];
    }
    // Start after the longest side: that is surely not the middle of an arc.
    let longest = (0..n).max_by(|&i, &j| side(&p, i).total_cmp(&side(&p, j))).unwrap_or(0);
    let pts: Vec<P2> = (0..=n).map(|i| p[(longest + 1 + i) % n]).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        match longest_arc(&pts[i..]) {
            Some((arc, used)) => {
                out.push(arc);
                i += used;
            }
            None => {
                out.push(Curve::line(pts[i], pts[i + 1]));
                i += 1;
            }
        }
    }
    out
}

fn side(p: &[P2], i: usize) -> f64 {
    p[i].dist(p[(i + 1) % p.len()])
}

fn whole_circle(p: &[P2]) -> Option<Curve> {
    let n = p.len();
    if n < 12 {
        return None;
    }
    let arc = arc_from_three_points(p[0], p[n / 3], p[2 * n / 3])?;
    let Curve::Arc { c, r, .. } = arc else {
        return None;
    };
    p.iter().all(|q| (q.dist(c) - r).abs() < 0.02).then_some(Curve::circle(c, r))
}

/// The arc that takes in the most points from the start, and how many sides it replaces.
fn longest_arc(p: &[P2]) -> Option<(Curve, usize)> {
    let mut best = None;
    for k in 3..p.len() {
        let arc = arc_from_three_points(p[0], p[k / 2], p[k])?;
        let Curve::Arc { c, r, .. } = arc else { break };
        let on_circle = p[..=k].iter().all(|q| (q.dist(c) - r).abs() < 0.02);
        // A long side is a straight line, even when its ends happen to be on the circle.
        let fine = p[..=k].windows(2).map(|w| w[0].dist(w[1])).all(|d| d < 0.6 * r && d * d < 0.8 * r);
        if !on_circle || !fine {
            break;
        }
        best = Some((arc, k));
    }
    best
}

/// Objects for the outline and the holes of an area.
pub fn region_objects(r: &Region, style: StyleId, layer: Layer) -> Vec<Object> {
    let rings = std::iter::once(&r.outer).chain(&r.holes);
    rings.flat_map(|p| poly_curves(p)).map(|c| on_layer(style, layer, Geom::Curve(c))).collect()
}

/// Cuts an area in pieces until none has a hole, for drawing types that can't hold one.
pub fn without_holes(r: Region) -> Vec<Region> {
    let Some(h) = r.holes.first() else {
        return vec![r];
    };
    let x = poly::bbox(h).center().x;
    let b = poly::bbox(&r.outer).grow(1.0);
    let left = BBox { min: b.min, max: pt(x, b.max.y) };
    let right = BBox { min: pt(x, b.min.y), max: b.max };
    [left, right].iter().flat_map(|half| poly::intersection(std::slice::from_ref(&r), &[solid(box_poly(half))])).flat_map(without_holes).collect()
}

pub fn on_layer(style: StyleId, layer: Layer, geom: Geom) -> Object {
    Object { id: 0, style, layer, geom, fold: None, hidden: false }
}

/// A helper line that no machine makes.
pub fn aux_line(style: StyleId, a: P2, b: P2) -> Object {
    on_layer(style, Layer::Auxiliary, Geom::Curve(Curve::line(a, b)))
}

pub fn aux_box(style: StyleId, b: &BBox) -> Vec<Object> {
    let c = b.corners();
    (0..4).map(|i| aux_line(style, c[i], c[(i + 1) % 4])).collect()
}

pub fn note(at: P2, height: f64, text: &str) -> Object {
    on_layer(style::ANNOTATION, Layer::Annotation, Geom::Text { at, height, angle: 0.0, text: text.into() })
}

/// Gives the objects running numbers from 1.
pub fn number(objects: &mut [Object]) {
    for (i, o) in objects.iter_mut().enumerate() {
        o.id = i as u64 + 1;
    }
}

/// The sheet that a layout was drawn on.
pub fn sheet_box(objects: &[Object]) -> Option<BBox> {
    let b = objects.iter().filter(|o| o.style == style::SHEET).fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    (!b.is_empty()).then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_square_becomes_four_lines_and_four_arcs() {
        let square = solid(vec![pt(0.0, 0.0), pt(50.0, 0.0), pt(50.0, 50.0), pt(0.0, 50.0)]);
        let grown = poly::offset(&[square], 5.0);
        let c = poly_curves(&grown[0].outer);
        let arcs = c.iter().filter(|c| matches!(c, Curve::Arc { .. })).count();
        assert_eq!((c.len(), arcs), (8, 4));
        let len: f64 = c.iter().map(Curve::len).sum();
        assert!((len - (200.0 + std::f64::consts::TAU * 5.0)).abs() < 0.1, "{len}");
        for i in 0..8 {
            assert!(c[i].end().near(c[(i + 1) % 8].start(), 1e-6));
        }
    }

    #[test]
    fn a_place_covered_twice_is_still_covered() {
        let sq = |x: f64| solid(vec![pt(x, 0.0), pt(x + 10.0, 0.0), pt(x + 10.0, 10.0), pt(x, 10.0)]);
        let left = take_away(&[sq(0.0)], &[sq(4.0), sq(6.0)]);
        assert!((left.iter().map(Region::area).sum::<f64>() - 40.0).abs() < 1e-3);
        assert!((cover(&[sq(0.0), sq(5.0)])[0].area() - 150.0).abs() < 1e-3);
    }

    #[test]
    fn a_nearly_straight_corner_stays_two_lines() {
        let p = [pt(0.0, 0.0), pt(100.0, 0.0), pt(100.0, 50.0), pt(98.0, 100.0), pt(0.0, 100.0)];
        assert!(poly_curves(&p).iter().all(|c| matches!(c, Curve::Line { .. })));
    }

    #[test]
    fn a_circle_comes_back_as_a_circle() {
        let c = poly_curves(&Curve::circle(pt(3.0, 4.0), 6.0).flatten(0.01)[1..]);
        assert_eq!(c.len(), 1);
        assert!((c[0].len() - 12.0 * std::f64::consts::PI).abs() < 0.05);
    }

    #[test]
    fn a_ring_is_cut_into_pieces_of_the_same_area() {
        let sq = |s: f64| vec![pt(-s, -s), pt(s, -s), pt(s, s), pt(-s, s)];
        let ring = Region { outer: sq(10.0), holes: vec![sq(5.0)] };
        let parts = without_holes(ring);
        assert!(parts.iter().all(|r| r.holes.is_empty()));
        assert!((parts.iter().map(Region::area).sum::<f64>() - 300.0).abs() < 1e-3);
    }

    #[test]
    fn length_along_a_bezier() {
        let c = Curve::Bezier { p: [pt(0.0, 0.0), pt(0.0, 10.0), pt(40.0, 10.0), pt(40.0, 0.0)] };
        let t = at_length(&c, 10.0);
        assert!((c.sub(0.0, t).len() - 10.0).abs() < 0.05);
    }
}
