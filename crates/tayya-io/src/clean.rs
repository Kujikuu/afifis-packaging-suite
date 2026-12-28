//! Cleans up imported lines: closes small gaps, removes doubles, and turns chains of tiny
//! pieces back into the straight lines and arcs they once were.

use crate::fit::circle_through;
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;
use tayya_geom::{arc_from_three_points, Curve, P2};
use tayya_model::{Geom, Object, StyleId};

/// An arc needs at least this many pieces, so that real corners stay corners.
const MIN_ARC_PIECES: usize = 3;

/// Joins bits of straight lines and arcs that many programs write as hundreds of tiny
/// segments. `tol` is how far a line may move, in mm.
pub fn clean_up(objects: Vec<Object>, tol: f64) -> Vec<Object> {
    let tol = if tol.is_finite() { tol.clamp(1e-4, 5.0) } else { 0.05 };
    let (curves, mut rest): (Vec<Object>, Vec<Object>) = objects.into_iter().partition(|o| o.as_curve().is_some() && !o.hidden);
    let mut nodes = Nodes::new(tol);
    // Longer lines first, so that they stay in place and small pieces come to them.
    let mut order: Vec<usize> = (0..curves.len()).collect();
    order.sort_by(|a, b| curves[*b].as_curve().map_or(0.0, Curve::len).total_cmp(&curves[*a].as_curve().map_or(0.0, Curve::len)));
    let mut ends = vec![(0, 0); curves.len()];
    for i in order {
        if let Some(c) = curves[i].as_curve() {
            ends[i] = (nodes.get(c.start()), nodes.get(c.end()));
        }
    }
    let mut pieces: Vec<Piece> = Vec::new();
    let mut seen = HashSet::new();
    for (o, (a, b)) in curves.into_iter().zip(ends) {
        let Some(c) = o.as_curve() else { continue };
        let closed = c.is_closed();
        if a == b && !closed && c.len() <= tol * 3.0 {
            continue;
        }
        let curve = if closed { *c } else { with_ends(c, nodes.at[a], nodes.at[b]) };
        let m = if closed { nodes.get(c.start() + (c.mid() - c.start()) * 0.5) } else { nodes.get(curve.mid()) };
        if seen.insert((o.style, a.min(b), a.max(b), m)) {
            pieces.push(Piece { object: o, curve, a, b });
        }
    }
    for run in runs(&pieces) {
        let first = &pieces[run[0].0].object;
        let chain: Vec<Curve> = run.iter().map(|(i, forward)| if *forward { pieces[*i].curve } else { pieces[*i].curve.reversed() }).collect();
        rest.extend(simplify(&chain, tol).into_iter().map(|c| Object { geom: Geom::Curve(c), ..first.clone() }));
    }
    rest
}

struct Piece {
    object: Object,
    curve: Curve,
    a: usize,
    b: usize,
}

/// Places where lines end. Ends closer than `tol` share one node.
struct Nodes {
    tol: f64,
    at: Vec<P2>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Nodes {
    fn new(tol: f64) -> Nodes {
        Nodes { tol, at: vec![], cells: HashMap::new() }
    }
    fn get(&mut self, p: P2) -> usize {
        let (x, y) = ((p.x / self.tol).floor() as i64, (p.y / self.tol).floor() as i64);
        let near = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .copied()
            .min_by(|a, b| self.at[*a].dist(p).total_cmp(&self.at[*b].dist(p)));
        if let Some(i) = near.filter(|i| self.at[*i].dist(p) <= self.tol) {
            return i;
        }
        self.at.push(p);
        self.cells.entry((x, y)).or_default().push(self.at.len() - 1);
        self.at.len() - 1
    }
}

/// The same curve with its ends moved a little.
fn with_ends(c: &Curve, a: P2, b: P2) -> Curve {
    if c.start().near(a, 1e-9) && c.end().near(b, 1e-9) {
        return *c;
    }
    match *c {
        Curve::Line { .. } => Curve::line(a, b),
        Curve::Arc { .. } => arc_from_three_points(a, c.mid(), b).unwrap_or(Curve::line(a, b)),
        Curve::Bezier { p } => Curve::Bezier { p: [a, p[1] + (a - p[0]), p[2] + (b - p[3]), b] },
    }
}

/// Lines of one style that follow each other with nothing else joining in between.
/// Each entry is a piece and whether it is walked from `a` to `b`.
fn runs(pieces: &[Piece]) -> Vec<Vec<(usize, bool)>> {
    let mut at: HashMap<(StyleId, usize), Vec<usize>> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        for n in [p.a, p.b] {
            at.entry((p.object.style, n)).or_default().push(i);
        }
    }
    let mut used = vec![false; pieces.len()];
    let walk = |mut i: usize, mut node: usize, used: &mut Vec<bool>| {
        let mut out = Vec::new();
        loop {
            let here = &at[&(pieces[i].object.style, node)];
            let [a, b] = here[..] else { return out };
            i = if a == i { b } else { a };
            if used[i] {
                return out;
            }
            used[i] = true;
            let forward = pieces[i].a == node;
            out.push((i, forward));
            node = if forward { pieces[i].b } else { pieces[i].a };
        }
    };
    let mut out = Vec::new();
    for i in 0..pieces.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let after = walk(i, pieces[i].b, &mut used);
        let mut run: Vec<(usize, bool)> = walk(i, pieces[i].a, &mut used).into_iter().rev().map(|(k, f)| (k, !f)).collect();
        run.push((i, true));
        run.extend(after);
        out.push(run);
    }
    out
}

fn simplify(chain: &[Curve], tol: f64) -> Vec<Curve> {
    let n = chain.len();
    let is_loop = n > 1 && chain[0].start().near(chain[n - 1].end(), 1e-9);
    if is_loop {
        if let Some(c) = whole_circle(chain, tol) {
            return vec![c];
        }
    }
    // Start a closed line at a corner, so that no arc is cut in two by an unlucky start.
    let first = if is_loop { sharpest_corner(chain) } else { 0 };
    let chain: Vec<Curve> = chain[first..].iter().chain(&chain[..first]).copied().collect();
    let mut out: Vec<Curve> = Vec::new();
    let mut i = 0;
    while i < n {
        // An arc as flat as a line is a line.
        let arc = longest(i, n, |j| fit_arc(&chain[i..j], tol)).filter(|(_, c)| c.mid().dist(c.start().lerp(c.end(), 0.5)) > tol * 2.0);
        let line = longest(i, n, |j| fit_line(&chain[i..j], tol));
        let (j, c) = match (arc, line) {
            (Some(a), Some(l)) => {
                if a.0 > l.0 {
                    a
                } else {
                    l
                }
            }
            (Some(x), None) | (None, Some(x)) => x,
            (None, None) => (i + 1, chain[i]),
        };
        out.push(c);
        i = j;
    }
    out
}

/// The furthest end that still fits. Steps get bigger while it goes well, so long chains stay quick.
fn longest(i: usize, n: usize, fit: impl Fn(usize) -> Option<Curve>) -> Option<(usize, Curve)> {
    let mut best = None;
    let mut reach = i + 1;
    // An arc needs a few pieces before it can fit at all.
    for j in i + 2..=(i + MIN_ARC_PIECES).min(n) {
        if let Some(c) = fit(j) {
            best = Some((j, c));
            reach = j;
        }
    }
    best.as_ref()?;
    let mut step = 1;
    while step > 0 {
        let j = (reach + step).min(n);
        match fit(j).filter(|_| j > reach) {
            Some(c) => {
                best = Some((j, c));
                reach = j;
                step *= 2;
            }
            None => step /= 2,
        }
    }
    best
}

fn fit_line(part: &[Curve], tol: f64) -> Option<Curve> {
    let (a, b) = (part[0].start(), part[part.len() - 1].end());
    let whole = Curve::line(a, b);
    let u = whole.tangent(0.0);
    // Stay well inside the tolerance, or the first bits of a round corner would be swallowed.
    let tight = tol.min(0.01);
    let ok = part.iter().all(|c| match c {
        Curve::Line { a: p, b: q } => whole.nearest(*p).1 <= tight && whole.nearest(*q).1 <= tight && (*q - *p).dot(u) > 0.0,
        _ => false,
    });
    ok.then_some(whole)
}

fn fit_arc(part: &[Curve], tol: f64) -> Option<Curve> {
    let whole_arcs = part.iter().all(|c| matches!(c, Curve::Arc { .. }));
    if part.iter().any(|c| matches!(c, Curve::Bezier { .. })) || (part.len() < MIN_ARC_PIECES && !whole_arcs) {
        return None;
    }
    let (a, b) = (part[0].start(), part[part.len() - 1].end());
    let half = &part[part.len() / 2];
    let m = if part.len() % 2 == 1 && matches!(half, Curve::Arc { .. }) { half.mid() } else { half.start() };
    let arc = arc_from_three_points(a, m, b)?;
    let Curve::Arc { c, r, sweep, .. } = arc else { return None };
    let turn = sweep.signum();
    let on = |p: P2| (p.dist(c) - r).abs() <= tol;
    let fits = part.iter().all(|q| {
        let (s, e) = (q.start(), q.end());
        let same_way = (s - c).cross(e - c) * turn > 0.0 || matches!(q, Curve::Arc { sweep, .. } if sweep * turn > 0.0);
        // The ends lie on the circle; the middle of a straight bit may be a little inside it.
        s.dist(c).max(1e-9) > 0.0 && on(s) && on(e) && on(q.mid()) && same_way
    });
    let length: f64 = part.iter().map(Curve::len).sum();
    (fits && (arc.len() - length).abs() < length * 0.05 + tol).then_some(arc)
}

fn whole_circle(chain: &[Curve], tol: f64) -> Option<Curve> {
    let all_arcs = chain.iter().all(|c| matches!(c, Curve::Arc { .. }));
    let n = chain.len();
    if n < 8 && !all_arcs || chain.iter().any(|c| matches!(c, Curve::Bezier { .. })) {
        return None;
    }
    let points: Vec<P2> = chain.iter().flat_map(|c| [c.start(), c.mid()]).collect();
    let k = points.len();
    let (c, r) = circle_through(points[0], points[k / 6 * 2], points[k / 3 * 2])?;
    let turn: f64 = chain.iter().map(|q| if let Curve::Arc { sweep, .. } = q { *sweep } else { turn_around(c, q.start(), q.end()) }).sum();
    let fits = points.iter().all(|p| (p.dist(c) - r).abs() <= tol) && (turn.abs() - TAU).abs() < 0.01;
    fits.then_some(Curve::circle(c, r))
}

fn turn_around(c: P2, a: P2, b: P2) -> f64 {
    (a - c).cross(b - c).atan2((a - c).dot(b - c))
}

fn sharpest_corner(chain: &[Curve]) -> usize {
    let n = chain.len();
    let turn = |i: usize| chain[(i + n - 1) % n].tangent(1.0).dot(chain[i].tangent(0.0));
    (0..n).min_by(|a, b| turn(*a).total_cmp(&turn(*b))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::pt;
    use tayya_model::style::{CREASING, CUTTING};

    fn bits(c: &Curve, n: usize) -> Vec<Object> {
        (0..n).map(|i| Object::curve(CUTTING, Curve::line(c.at(i as f64 / n as f64), c.at((i + 1) as f64 / n as f64)))).collect()
    }

    #[test]
    fn a_rounded_corner_comes_back() {
        let arc = Curve::Arc { c: pt(90.0, 40.0), r: 10.0, start: 0.0, sweep: std::f64::consts::FRAC_PI_2 };
        let mut v = bits(&Curve::line(pt(100.0, 0.0), pt(100.0, 40.0)), 7);
        v.extend(bits(&arc, 30));
        v.extend(bits(&Curve::line(pt(90.0, 50.0), pt(0.0, 50.0)), 13));
        v.reverse();
        let out = clean_up(v, 0.05);
        assert_eq!(out.len(), 3, "{out:?}");
        let got = out.iter().find_map(|o| if let Some(Curve::Arc { c, r, .. }) = o.as_curve() { Some((*c, *r)) } else { None }).unwrap();
        assert!(got.0.near(pt(90.0, 40.0), 0.05) && (got.1 - 10.0).abs() < 0.05, "{got:?}");
    }

    #[test]
    fn a_circle_in_bits_is_one_circle() {
        let out = clean_up(bits(&Curve::circle(pt(5.0, 5.0), 12.0), 72), 0.05);
        assert_eq!(out.len(), 1);
        assert!(out[0].as_curve().unwrap().is_closed());
        let four: Vec<Object> =
            (0..4).map(|i| Object::curve(CUTTING, Curve::circle(pt(5.0, 5.0), 12.0).sub(f64::from(i) / 4.0, f64::from(i + 1) / 4.0))).collect();
        assert_eq!(clean_up(four, 0.05).len(), 1);
    }

    #[test]
    fn corners_and_junctions_stay() {
        let sq = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)];
        let mut v: Vec<Object> = (0..4).map(|i| Object::curve(CUTTING, Curve::line(sq[i], sq[(i + 1) % 4]))).collect();
        assert_eq!(clean_up(v.clone(), 0.05).len(), 4);
        // Other styles don't mix, doubles go away.
        v.push(v[0].clone());
        v.push(Object::curve(CREASING, Curve::line(pt(5.0, 0.0), pt(5.0, 10.0))));
        assert_eq!(clean_up(v, 0.05).len(), 5);
        // A hexagon isn't a circle.
        assert_eq!(clean_up(bits(&Curve::circle(pt(0.0, 0.0), 20.0), 6), 0.05).len(), 6);
    }

    #[test]
    fn small_gaps_are_closed() {
        let v = vec![Object::curve(CUTTING, Curve::line(pt(0.0, 0.0), pt(50.0, 0.0))), Object::curve(CUTTING, Curve::line(pt(50.02, 0.01), pt(50.0, 30.0)))];
        let out = clean_up(v, 0.05);
        let ends: Vec<P2> = out.iter().flat_map(|o| [o.as_curve().unwrap().start(), o.as_curve().unwrap().end()]).collect();
        assert_eq!(ends.iter().filter(|p| p.near(pt(50.0, 0.0), 0.03)).count(), 2);
        assert_eq!(ends[1], ends[2]);
    }

    #[test]
    fn odd_numbers_do_not_break_it() {
        assert!(clean_up(vec![], f64::NAN).is_empty());
        assert_eq!(clean_up(bits(&Curve::line(pt(0.0, 0.0), pt(1.0, 0.0)), 1), 0.0).len(), 1);
    }
}
