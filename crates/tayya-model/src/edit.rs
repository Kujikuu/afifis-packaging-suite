//! Editing operations on curves: trim, extend, fillet, chamfer, break, parallels, contours.

use tayya_geom::{poly, pt, region::Graph, Curve, P2};

/// Removes the piece of `c` that is under the mouse, up to the nearest crossings with the others.
/// Returns what stays: nothing, one or two curves.
pub fn trim(c: &Curve, others: &[Curve], at: P2) -> Vec<Curve> {
    let t = c.nearest(at).0;
    let mut cuts: Vec<f64> = others.iter().flat_map(|o| c.intersect(o)).map(|h| h.0).collect();
    cuts.sort_by(f64::total_cmp);
    let e = 1e-6 / c.len().max(1e-9);
    if c.is_closed() {
        // A circle needs two crossings to lose a piece.
        cuts.dedup_by(|a, b| (*a - *b).abs() < e);
        if cuts.len() < 2 {
            return vec![];
        }
        let hi = cuts.iter().copied().find(|v| *v > t).unwrap_or(cuts[0] + 1.0);
        let lo = cuts.iter().rev().copied().find(|v| *v <= t).unwrap_or(cuts[cuts.len() - 1] - 1.0);
        return vec![c.sub(hi, lo + 1.0)];
    }
    let lo = cuts.iter().rev().copied().find(|v| *v < t - e).unwrap_or(0.0);
    let hi = cuts.iter().copied().find(|v| *v > t + e).unwrap_or(1.0);
    let mut out = Vec::new();
    if lo > e {
        out.push(c.sub(0.0, lo));
    }
    if hi < 1.0 - e {
        out.push(c.sub(hi, 1.0));
    }
    out
}

/// Which end of the curve is nearer to the mouse. True for the end, false for the start.
pub fn nearer_end(c: &Curve, at: P2) -> bool {
    c.nearest(at).0 >= 0.5
}

/// Lengthens the nearer half of a line or arc to the first object in its way.
/// With `by`, it changes by that length instead; negative makes it shorter.
pub fn extend(c: &Curve, others: &[Curve], at: P2, by: Option<f64>) -> Option<Curve> {
    if matches!(c, Curve::Bezier { .. }) || c.is_closed() {
        return None;
    }
    let end = nearer_end(c, at);
    if let Some(d) = by {
        let k = d / c.len();
        if c.len() + d < 1e-6 {
            return None;
        }
        return Some(c.with_end(end, if end { 1.0 + k } else { -k }));
    }
    let e = 1e-6 / c.len().max(1e-9);
    let hit = others
        .iter()
        .flat_map(|o| {
            let tol = 1e-6 / o.len().max(1e-9);
            c.intersect_extended(o, true).into_iter().filter(move |h| h.1 >= -tol && h.1 <= 1.0 + tol)
        })
        .map(|h| h.0)
        .filter(|t| if end { *t > 1.0 + e } else { *t < -e });
    let t = if end { hit.min_by(f64::total_cmp) } else { hit.max_by(f64::total_cmp) }?;
    Some(c.with_end(end, t))
}

/// Trims or extends both objects to the point where they (would) cross.
/// The parts that were clicked are the ones that stay.
pub fn corner(a: &Curve, at_a: P2, b: &Curve, at_b: P2) -> Option<(Curve, Curve)> {
    let near = at_a.lerp(at_b, 0.5);
    let hits = a.intersect_extended(b, true);
    let (t, s, _) = hits.into_iter().min_by(|x, y| x.2.dist(near).total_cmp(&y.2.dist(near)))?;
    let keep = |c: &Curve, t: f64, at: P2| {
        // The clicked side of the crossing stays.
        let u = c.nearest(at).0;
        c.with_end(u < t, t)
    };
    Some((keep(a, t, at_a), keep(b, s, at_b)))
}

/// Rounds the corner between two objects. Returns both trimmed objects and the arc.
pub fn fillet(a: &Curve, at_a: P2, b: &Curve, at_b: P2, r: f64) -> Option<(Curve, Curve, Curve)> {
    if r <= 0.0 {
        return None;
    }
    // The centre is where the two parallels at distance r cross. Four ways are possible.
    let mut best: Option<(f64, P2)> = None;
    for sa in [r, -r] {
        for sb in [r, -r] {
            let (Some(oa), Some(ob)) = (a.offset(sa), b.offset(sb)) else { continue };
            for (_, _, c) in oa.intersect_extended(&ob, true) {
                let score = foot(a, c).dist(at_a) + foot(b, c).dist(at_b);
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, c));
                }
            }
        }
    }
    let c = best?.1;
    let (fa, fb) = (foot(a, c), foot(b, c));
    if fa.near(fb, 1e-7) {
        return None;
    }
    let cut = |k: &Curve, f: P2, at: P2| -> Option<Curve> {
        let t = param_of(k, f)?;
        let u = k.nearest(at).0;
        let n = k.with_end(u < t, t);
        (n.len() > 1e-6).then_some(n)
    };
    let (na, nb) = (cut(a, fa, at_a)?, cut(b, fb, at_b)?);
    let ccw = (fa - c).cross(fb - c) > 0.0;
    Some((na, nb, Curve::arc_center(c, fa, fb, ccw)))
}

/// Cuts the corner between two lines at the given distances.
pub fn chamfer(a: &Curve, at_a: P2, b: &Curve, at_b: P2, da: f64, db: f64) -> Option<(Curve, Curve, Curve)> {
    let (na, nb) = corner(a, at_a, b, at_b)?;
    let q = na.intersect_extended(&nb, true).first()?.2;
    let back = |c: &Curve, d: f64| {
        let end = c.end().dist(q) < c.start().dist(q);
        let k = d / c.len();
        (k < 1.0).then(|| c.with_end(end, if end { 1.0 - k } else { k }))
    };
    let (na, nb) = (back(&na, da)?, back(&nb, db)?);
    let end = |c: &Curve| if c.end().dist(q) < c.start().dist(q) { c.end() } else { c.start() };
    let l = Curve::line(end(&na), end(&nb));
    Some((na, nb, l))
}

/// Closest point on the endless line or full circle.
fn foot(c: &Curve, p: P2) -> P2 {
    match *c {
        Curve::Line { a, b } => {
            let u = (b - a).unit();
            a + u * (p - a).dot(u)
        }
        Curve::Arc { c, r, .. } => c + (p - c).unit() * r,
        Curve::Bezier { .. } => c.at(c.nearest(p).0),
    }
}

fn param_of(c: &Curve, p: P2) -> Option<f64> {
    match *c {
        Curve::Line { a, b } => Some((p - a).dot(b - a) / (b - a).dot(b - a)),
        Curve::Arc { c: m, .. } => {
            let probe = Curve::line(m, m + (p - m) * 2.0);
            c.intersect_extended(&probe, true).into_iter().min_by(|x, y| x.2.dist(p).total_cmp(&y.2.dist(p))).map(|h| h.0)
        }
        Curve::Bezier { .. } => Some(c.nearest(p).0),
    }
}

/// Follows joined ends from `start` and returns the positions of all curves in the chain, in order.
pub fn chain(curves: &[Curve], start: usize) -> Vec<usize> {
    let mut used = vec![false; curves.len()];
    used[start] = true;
    let mut out = std::collections::VecDeque::from([start]);
    for forward in [true, false] {
        let mut tip = if forward { curves[start].end() } else { curves[start].start() };
        loop {
            let next: Vec<usize> = (0..curves.len()).filter(|&i| !used[i] && (curves[i].start().near(tip, 0.01) || curves[i].end().near(tip, 0.01))).collect();
            // A fork is where the chain stops being clear.
            let [i] = next[..] else { break };
            used[i] = true;
            tip = if curves[i].start().near(tip, 0.01) { curves[i].end() } else { curves[i].start() };
            if forward {
                out.push_back(i)
            } else {
                out.push_front(i)
            }
        }
    }
    out.into()
}

/// Shifts a joined chain sideways and mends the corners. Positive goes to the left.
pub fn offset_chain(curves: &[Curve], d: f64) -> Vec<Curve> {
    // Put every curve in walking direction first.
    let mut path: Vec<Curve> = Vec::new();
    for (i, c) in curves.iter().enumerate() {
        let flip = match (path.last(), curves.get(i + 1)) {
            (Some(p), _) => p.end().dist(c.end()) < p.end().dist(c.start()),
            (None, Some(n)) => {
                let ends = [n.start(), n.end()];
                let gap = |p: P2| ends.iter().map(|e| e.dist(p)).fold(f64::INFINITY, f64::min);
                gap(c.start()) < gap(c.end())
            }
            _ => false,
        };
        path.push(if flip { c.reversed() } else { *c });
    }
    let closed = path.len() > 1 && path[0].start().near(path[path.len() - 1].end(), 0.01);
    let mut out: Vec<Curve> = path.iter().filter_map(|c| c.offset(d)).collect();
    let n = out.len();
    if n < 2 {
        return out;
    }
    for i in 0..if closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let (p, q) = (out[i].end(), out[j].start());
        if p.near(q, 1e-6) {
            continue;
        }
        let mid = p.lerp(q, 0.5);
        let hit = out[i].intersect_extended(&out[j], true).into_iter().min_by(|a, b| a.2.dist(mid).total_cmp(&b.2.dist(mid)));
        if let Some((t, s, x)) = hit {
            if x.dist(mid) < 12.0 * d.abs().max(1.0) {
                out[i] = out[i].with_end(true, t);
                out[j] = out[j].with_end(false, s);
            }
        }
    }
    out.retain(|c| !c.is_empty());
    out
}

/// Contour around the outside of a drawing at a distance: the bleed line.
pub fn contour_around(curves: &[Curve], d: f64) -> Vec<Curve> {
    let g = Graph::build(curves, 0.02);
    let regions: Vec<poly::Region> = g.outlines().into_iter().map(|o| poly::Region { outer: o, holes: vec![] }).collect();
    poly::offset(&regions, d)
        .iter()
        .flat_map(|r| {
            let p = tayya_geom::region::simplify(&r.outer, 0.01);
            (0..p.len()).map(|i| Curve::line(p[i], p[(i + 1) % p.len()])).collect::<Vec<_>>()
        })
        .collect()
}

/// Regular polygon around `c`, with one corner at `corner`.
pub fn polygon(c: P2, corner: P2, sides: usize) -> Vec<Curve> {
    let v = corner - c;
    let p: Vec<P2> = (0..sides).map(|i| c + v.rotated(i as f64 * std::f64::consts::TAU / sides as f64)).collect();
    (0..sides).map(|i| Curve::line(p[i], p[(i + 1) % sides])).collect()
}

/// Smooth curve through the given points.
pub fn spline(p: &[P2]) -> Vec<Curve> {
    let n = p.len();
    if n < 2 {
        return vec![];
    }
    let closed = n > 2 && p[0].near(p[n - 1], 1e-6);
    let slope = |i: usize| -> P2 {
        let (a, b) = match i {
            0 if closed => (p[n - 2], p[1]),
            i if i == n - 1 && closed => (p[n - 2], p[1]),
            0 => (p[0], p[1]),
            i if i == n - 1 => (p[n - 2], p[n - 1]),
            i => (p[i - 1], p[i + 1]),
        };
        (b - a)
            * if i == 0 || i == n - 1 {
                if closed {
                    0.5
                } else {
                    1.0
                }
            } else {
                0.5
            }
    };
    (0..n - 1).map(|i| Curve::Bezier { p: [p[i], p[i] + slope(i) / 3.0, p[i + 1] - slope(i + 1) / 3.0, p[i + 1]] }).collect()
}

/// Lines from a point, or from a circle, that touch a circle.
pub fn tangent_line(from: P2, circle: &Curve, near: P2) -> Option<Curve> {
    let Curve::Arc { c, r, .. } = *circle else { return None };
    let d = from.dist(c);
    if d <= r {
        return None;
    }
    let a = (r / d).acos();
    let base = (from - c).angle();
    let ends = [a, -a].map(|s| c + P2::polar(r, base + s));
    let e = if ends[0].dist(near) < ends[1].dist(near) { ends[0] } else { ends[1] };
    Some(Curve::line(from, e))
}

/// Line that touches two circles, near the two clicked places.
pub fn tangent_between(a: &Curve, at_a: P2, b: &Curve, at_b: P2) -> Option<Curve> {
    let (Curve::Arc { c: c1, r: r1, .. }, Curve::Arc { c: c2, r: r2, .. }) = (*a, *b) else { return None };
    let v = c2 - c1;
    let d = v.len();
    let mut best: Option<(f64, Curve)> = None;
    for s2 in [1.0, -1.0] {
        let k = (r1 - s2 * r2) / d;
        if k.abs() > 1.0 {
            continue;
        }
        for side in [1.0, -1.0] {
            let n = P2::polar(1.0, v.angle() + side * k.acos());
            let (p, q) = (c1 + n * r1, c2 + n * (s2 * r2));
            let score = p.dist(at_a) + q.dist(at_b);
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, Curve::line(p, q)));
            }
        }
    }
    best.map(|b| b.1)
}

pub fn midpoint(a: P2, b: P2) -> P2 {
    pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(a: f64, b: f64, c: f64, d: f64) -> Curve {
        Curve::line(pt(a, b), pt(c, d))
    }

    #[test]
    fn trim_removes_the_piece_between_crossings() {
        let others = [l(30.0, -5.0, 30.0, 5.0), l(60.0, -5.0, 60.0, 5.0)];
        let out = trim(&l(0.0, 0.0, 100.0, 0.0), &others, pt(45.0, 1.0));
        assert_eq!(out.len(), 2);
        assert!((out[0].len() - 30.0).abs() < 1e-9 && (out[1].len() - 40.0).abs() < 1e-9);
        assert!(trim(&l(0.0, 0.0, 100.0, 0.0), &[], pt(45.0, 1.0)).is_empty());
    }

    #[test]
    fn trimming_a_circle_leaves_the_other_side() {
        let c = Curve::circle(pt(0.0, 0.0), 10.0);
        let out = trim(&c, &[l(0.0, -20.0, 0.0, 20.0)], pt(10.0, 0.0));
        assert_eq!(out.len(), 1);
        assert!(out[0].mid().near(pt(-10.0, 0.0), 1e-6), "{:?}", out[0]);
    }

    #[test]
    fn extend_stops_at_the_first_object() {
        let c = extend(&l(0.0, 0.0, 10.0, 0.0), &[l(50.0, -5.0, 50.0, 5.0), l(30.0, -5.0, 30.0, 5.0)], pt(9.0, 0.0), None).unwrap();
        assert!(c.end().near(pt(30.0, 0.0), 1e-9));
        let c = extend(&l(0.0, 0.0, 10.0, 0.0), &[], pt(1.0, 0.0), Some(-4.0)).unwrap();
        assert!(c.start().near(pt(4.0, 0.0), 1e-9));
    }

    #[test]
    fn fillet_touches_both_lines() {
        let (a, b, arc) = fillet(&l(0.0, 0.0, 50.0, 0.0), pt(10.0, 0.0), &l(0.0, 0.0, 0.0, 50.0), pt(0.0, 10.0), 8.0).unwrap();
        assert!(a.start().near(pt(8.0, 0.0), 1e-9) && b.start().near(pt(0.0, 8.0), 1e-9));
        assert!((arc.len() - 8.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn chamfer_and_corner() {
        let (a, b) = (l(5.0, 0.0, 50.0, 0.0), l(0.0, 5.0, 0.0, 50.0));
        let (na, nb) = corner(&a, pt(40.0, 0.0), &b, pt(0.0, 40.0)).unwrap();
        assert!(na.start().near(pt(0.0, 0.0), 1e-9) && nb.start().near(pt(0.0, 0.0), 1e-9));
        let (_, _, c) = chamfer(&a, pt(40.0, 0.0), &b, pt(0.0, 40.0), 10.0, 10.0).unwrap();
        assert!((c.len() - 200f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn a_square_grows_evenly() {
        let sq = [l(0.0, 0.0, 10.0, 0.0), l(10.0, 0.0, 10.0, 10.0), l(10.0, 10.0, 0.0, 10.0), l(0.0, 10.0, 0.0, 0.0)];
        let out = offset_chain(&sq, -2.0);
        assert!((out.iter().map(Curve::len).sum::<f64>() - 56.0).abs() < 1e-6);
        assert_eq!(chain(&sq, 2).len(), 4);
        let around = contour_around(&sq, 3.0);
        assert!(around.iter().map(Curve::len).sum::<f64>() > 55.0);
    }

    #[test]
    fn tangents_touch() {
        let c = Curve::circle(pt(0.0, 0.0), 5.0);
        let t = tangent_line(pt(20.0, 0.0), &c, pt(0.0, 5.0)).unwrap();
        assert!(((t.end() - t.start()).dot(t.end())).abs() < 1e-9);
        let t = tangent_between(&c, pt(0.0, 5.0), &Curve::circle(pt(30.0, 0.0), 5.0), pt(30.0, 5.0)).unwrap();
        assert!((t.start().y - 5.0).abs() < 1e-9 && (t.end().y - 5.0).abs() < 1e-9);
    }
}
