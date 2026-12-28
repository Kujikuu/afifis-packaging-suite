//! Bezier curves as arcs, and loose curves joined end to end.

use std::collections::HashMap;
use tayya_geom::{pt, Curve, P2};

/// How far arcs may be from the Bezier curve they stand for, in mm.
pub const TOL: f64 = 0.02;

/// The curve itself, or arcs and lines that stay within `TOL` of a Bezier curve.
pub fn arcs(c: &Curve) -> Vec<Curve> {
    if !matches!(c, Curve::Bezier { .. }) {
        return vec![*c];
    }
    let mut out = Vec::new();
    // Curves shaped like an S or a loop are cut in the middle first, so no half hides a bend.
    for half in [c.sub(0.0, 0.5), c.sub(0.5, 1.0)] {
        bezier_arcs(&half, TOL, 0, &mut out);
    }
    out
}

fn bezier_arcs(c: &Curve, tol: f64, depth: usize, out: &mut Vec<Curve>) {
    let (a, b) = (c.start(), c.end());
    if a.dist(b) < 1e-6 && c.len() < 1e-6 {
        return;
    }
    let pair = biarc(a, c.tangent(0.0), b, c.tangent(1.0));
    let close = |parts: &[Curve]| {
        (1..16).all(|i| {
            let p = c.at(f64::from(i) / 16.0);
            parts.iter().any(|q| q.nearest(p).1 <= tol)
        }) && parts.iter().map(Curve::len).sum::<f64>() < c.len() * 1.1 + tol
    };
    if close(&[Curve::line(a, b)]) {
        out.push(Curve::line(a, b));
    } else if let Some(p) = pair.filter(|p| close(p)) {
        out.extend(p);
    } else if depth > 10 {
        out.push(Curve::line(a, b));
    } else {
        bezier_arcs(&c.sub(0.0, 0.5), tol, depth + 1, out);
        bezier_arcs(&c.sub(0.5, 1.0), tol, depth + 1, out);
    }
}

/// Two arcs that leave `a` along `ta`, reach `b` along `tb` and meet smoothly.
fn biarc(a: P2, ta: P2, b: P2, tb: P2) -> Option<Vec<Curve>> {
    let v = b - a;
    let t = ta + tb;
    let (qa, qb, qc) = (2.0 * (1.0 - ta.dot(tb)), 2.0 * v.dot(t), -v.dot(v));
    let d = if qa.abs() < 1e-9 {
        if qb.abs() < 1e-12 {
            return None;
        } else {
            -qc / qb
        }
    } else {
        (-qb + (qb * qb - 4.0 * qa * qc).max(0.0).sqrt()) / (2.0 * qa)
    };
    if !d.is_finite() || d <= 0.0 {
        return None;
    }
    let mid = (a + ta * d).lerp(b - tb * d, 0.5);
    Some(vec![arc_from_tangent(a, ta, mid), arc_from_tangent(b, -tb, mid).reversed()])
}

/// The arc that leaves `a` along `t` and ends at `b`. A straight line when they are in line.
fn arc_from_tangent(a: P2, t: P2, b: P2) -> Curve {
    let v = b - a;
    let side = t.left().dot(v);
    if side.abs() < 1e-9 * v.len().max(1e-9) {
        return Curve::line(a, b);
    }
    let r = v.dot(v) / (2.0 * side);
    Curve::arc_center(a + t.left() * r, a, b, r > 0.0)
}

/// Formats without arcs store them as Bezier curves. This finds the arc again, when there was one.
pub fn round(c: Curve) -> Curve {
    if !matches!(c, Curve::Bezier { .. }) {
        return c;
    }
    let Some(arc) = tayya_geom::arc_from_three_points(c.start(), c.mid(), c.end()) else { return c };
    let Curve::Arc { c: center, r, sweep, .. } = arc else { return c };
    // How far the usual way of writing an arc strays from it, plus rounding in the file.
    let stray = 2.8e-4 * r * (sweep.abs() / std::f64::consts::FRAC_PI_2).powi(6) + 0.002;
    let fits = (1..12).all(|i| (c.at(f64::from(i) / 12.0).dist(center) - r).abs() <= stray);
    let smooth = c.tangent(0.0).dot(arc.tangent(0.0)) > 0.9999 && c.tangent(1.0).dot(arc.tangent(1.0)) > 0.9999;
    if fits && smooth && sweep.abs() < 1.8 && r < 1e5 {
        arc
    } else {
        c
    }
}

/// Puts curves in drawing order, end to start, turning them round where needed. Each list is one
/// unbroken line. Where more than two curves meet, the line simply goes on along one of them.
pub fn chains(curves: &[Curve], tol: f64) -> Vec<Vec<Curve>> {
    let cell = |p: P2| ((p.x / tol).floor() as i64, (p.y / tol).floor() as i64);
    let mut ends: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, c) in curves.iter().enumerate() {
        ends.entry(cell(c.start())).or_default().push(i);
        ends.entry(cell(c.end())).or_default().push(i);
    }
    let mut used = vec![false; curves.len()];
    let next = |p: P2, used: &mut Vec<bool>| -> Option<Curve> {
        let (x, y) = cell(p);
        for key in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))) {
            for &i in ends.get(&key).into_iter().flatten() {
                let c = &curves[i];
                if used[i] || c.is_closed() {
                    continue;
                }
                let forward = c.start().dist(p) <= tol;
                if forward || c.end().dist(p) <= tol {
                    used[i] = true;
                    return Some(if forward { *c } else { c.reversed() });
                }
            }
        }
        None
    };
    let mut out = Vec::new();
    for i in 0..curves.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut chain = vec![curves[i]];
        if !curves[i].is_closed() {
            while let Some(c) = next(chain[chain.len() - 1].end(), &mut used) {
                chain.push(c);
            }
            // Then grow it at the other end.
            let mut front = Vec::new();
            let mut at = chain[0].start();
            while let Some(c) = next(at, &mut used) {
                at = c.end();
                front.push(c.reversed());
            }
            front.reverse();
            front.extend(chain);
            chain = front;
        }
        out.push(chain);
    }
    out
}

/// True when a chain ends where it started.
pub fn is_loop(chain: &[Curve], tol: f64) -> bool {
    match chain {
        [] => false,
        [c] => c.is_closed(),
        [a, .., b] => a.start().dist(b.end()) <= tol,
    }
}

/// A circle through three points as centre and radius.
pub fn circle_through(a: P2, m: P2, b: P2) -> Option<(P2, f64)> {
    let (u, v) = (m - a, b - a);
    let k = 2.0 * u.cross(v);
    if k.abs() < 1e-12 {
        return None;
    }
    let (uu, vv) = (u.dot(u), v.dot(v));
    let c = pt(v.y * uu - u.y * vv, u.x * vv - v.x * uu) / k;
    Some((a + c, c.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beziers_become_close_arcs() {
        for p in [
            [pt(0.0, 0.0), pt(0.0, 50.0), pt(80.0, 50.0), pt(80.0, 0.0)],
            [pt(0.0, 0.0), pt(60.0, 0.0), pt(0.0, 60.0), pt(60.0, 60.0)],
            [pt(0.0, 0.0), pt(100.0, 60.0), pt(-20.0, 60.0), pt(80.0, 0.0)],
        ] {
            let b = Curve::Bezier { p };
            let parts = arcs(&b);
            assert!(parts.len() < 60, "{}", parts.len());
            assert!(parts[0].start().near(p[0], 1e-6) && parts[parts.len() - 1].end().near(p[3], 1e-6));
            assert!(parts.windows(2).all(|w| w[0].end().near(w[1].start(), 1e-6)));
            for i in 0..=200 {
                let q = b.at(f64::from(i) / 200.0);
                assert!(parts.iter().any(|c| c.nearest(q).1 < TOL * 1.3), "{p:?} at {i}");
            }
        }
    }

    #[test]
    fn arcs_written_as_beziers_are_found_again() {
        let arc = Curve::Arc { c: pt(30.0, -5.0), r: 40.0, start: 1.0, sweep: -1.5 };
        assert!(matches!(round(arc.to_beziers()[0]), Curve::Arc { r, .. } if (r - 40.0).abs() < 0.02));
        let wave = Curve::Bezier { p: [pt(0.0, 0.0), pt(10.0, 0.0), pt(20.0, 10.0), pt(30.0, 10.0)] };
        assert_eq!(round(wave), wave);
    }

    #[test]
    fn loose_lines_are_joined() {
        let c = [Curve::line(pt(10.0, 0.0), pt(10.0, 10.0)), Curve::line(pt(0.0, 0.0), pt(10.0, 0.0)), Curve::line(pt(0.0, 0.0), pt(10.0, 10.0))];
        let ch = chains(&c, 0.001);
        assert_eq!(ch.len(), 1);
        assert!(is_loop(&ch[0], 0.001));
    }
}
