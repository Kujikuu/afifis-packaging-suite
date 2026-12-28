//! Every rule only once. Neighbours on a sheet often share a cut, and a panel edge can be
//! drawn in several pieces; a die needs one rule there and a machine must cut it one time.

use std::collections::HashMap;
use std::f64::consts::TAU;
use tayya_geom::{pt, Curve, P2};
use tayya_model::{Object, Process, Project, StyleId};

/// Lines nearer than this lie on top of each other.
const TOL: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub style: StyleId,
    pub curve: Curve,
}

/// A stretch from `lo` to `hi`, in mm along a line or in radians around a circle.
type Span = (f64, f64);

/// All lines that lie on one endless line.
struct Row {
    from: P2,
    dir: P2,
    spans: Vec<(StyleId, Span)>,
}

/// Joins everything whose process is wanted. Doubles go, touching pieces of one style on one
/// line become a single rule, and where a cut covers a crease only the cut stays.
pub fn join(project: &Project, objects: &[Object], wanted: impl Fn(Process) -> bool) -> Vec<Rule> {
    let process = |s: StyleId| project.style(s).process;
    let (mut lines, mut arcs, mut out) = (Vec::new(), Vec::new(), Vec::new());
    for o in objects.iter().filter(|o| !o.hidden && wanted(process(o.style))) {
        match o.as_curve() {
            Some(Curve::Line { a, b }) if a.dist(*b) > TOL => lines.push((o.style, *a, *b)),
            Some(c @ Curve::Arc { .. }) if c.len() > TOL => arcs.push((o.style, *c)),
            Some(c @ Curve::Bezier { .. }) => {
                let known = |r: &Rule| r.style == o.style && (same_bezier(&r.curve, c) || same_bezier(&r.curve.reversed(), c));
                if !out.iter().any(known) {
                    out.push(Rule { style: o.style, curve: *c });
                }
            }
            _ => {}
        }
    }
    out.extend(join_arcs(&arcs));
    for row in rows(lines) {
        let at = |s: f64| row.from + row.dir * s;
        out.extend(join_row(&row.spans, process).into_iter().map(|(style, (lo, hi))| Rule { style, curve: Curve::line(at(lo), at(hi)) }));
    }
    out
}

fn same_bezier(a: &Curve, b: &Curve) -> bool {
    match (a, b) {
        (Curve::Bezier { p }, Curve::Bezier { p: q }) => p.iter().zip(q).all(|(u, v)| u.near(*v, TOL)),
        _ => false,
    }
}

/// Sorts loose lines into rows. Long lines come first because they give the best direction.
fn rows(mut lines: Vec<(StyleId, P2, P2)>) -> Vec<Row> {
    lines.sort_by(|a, b| b.1.dist(b.2).total_cmp(&a.1.dist(a.2)));
    let mut rows: Vec<Row> = Vec::new();
    for (style, a, b) in lines {
        let on = |r: &Row| (a - r.from).cross(r.dir).abs() < TOL && (b - r.from).cross(r.dir).abs() < TOL;
        let i = rows.iter().position(on).unwrap_or_else(|| {
            rows.push(Row { from: a, dir: (b - a).unit(), spans: vec![] });
            rows.len() - 1
        });
        let r = &mut rows[i];
        let (s, e) = ((a - r.from).dot(r.dir), (b - r.from).dot(r.dir));
        r.spans.push((style, (s.min(e), s.max(e))));
    }
    rows
}

/// Which rule wins when two lie on top of each other. Lower is stronger.
fn strength(p: Process) -> usize {
    use Process::{Crease, Cut, CutCrease, HalfCut, Perforate};
    [Cut, Perforate, CutCrease, HalfCut, Crease].iter().position(|q| *q == p).unwrap_or(9)
}

fn join_row(spans: &[(StyleId, Span)], process: impl Fn(StyleId) -> Process) -> Vec<(StyleId, Span)> {
    let mut styles: Vec<StyleId> = spans.iter().map(|s| s.0).collect();
    styles.sort_by_key(|s| (strength(process(*s)), *s));
    styles.dedup();
    let mut taken: Vec<Span> = Vec::new();
    let mut out = Vec::new();
    for style in styles {
        let mut free = merge(spans.iter().filter(|s| s.0 == style).map(|s| s.1).collect(), TOL);
        if process(style).is_structural() {
            free = subtract(free, &taken);
            taken.extend(&free);
        }
        out.extend(free.into_iter().map(|s| (style, s)));
    }
    out
}

/// Joins spans that overlap or touch.
fn merge(mut v: Vec<Span>, tol: f64) -> Vec<Span> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::new();
    for s in v {
        match out.last_mut() {
            Some(last) if s.0 <= last.1 + tol => last.1 = last.1.max(s.1),
            _ => out.push(s),
        }
    }
    out
}

fn subtract(mut free: Vec<Span>, taken: &[Span]) -> Vec<Span> {
    for &(lo, hi) in taken {
        free = free.into_iter().flat_map(|(a, b)| [(a, b.min(lo)), (a.max(hi), b)].into_iter().filter(|s| s.1 - s.0 > TOL)).collect();
    }
    free
}

fn join_arcs(arcs: &[(StyleId, Curve)]) -> Vec<Rule> {
    let mut circles: Vec<(StyleId, P2, f64, Vec<Span>)> = Vec::new();
    for (style, a) in arcs {
        let Curve::Arc { c, r, start, sweep } = *a else {
            continue;
        };
        let lo = (if sweep < 0.0 { start + sweep } else { start }).rem_euclid(TAU);
        let span = (lo, lo + sweep.abs());
        match circles.iter_mut().find(|k| k.0 == *style && k.1.near(c, TOL) && (k.2 - r).abs() < TOL) {
            Some(k) => k.3.push(span),
            None => circles.push((*style, c, r, vec![span])),
        }
    }
    circles
        .into_iter()
        .flat_map(|(style, c, r, spans)| {
            merge_around(spans, TOL / r).into_iter().map(move |(lo, hi)| Rule { style, curve: Curve::Arc { c, r, start: lo, sweep: hi - lo } })
        })
        .collect()
}

/// Like `merge`, but the end of the full turn meets its start.
fn merge_around(spans: Vec<Span>, tol: f64) -> Vec<Span> {
    let mut v = merge(spans, tol);
    while v.len() > 1 && v[v.len() - 1].1 - TAU >= v[0].0 - tol {
        let first = v.remove(0);
        let end = v.len() - 1;
        v[end].1 = v[end].1.max(first.1 + TAU);
    }
    if let [(lo, hi)] = v[..] {
        if hi - lo >= TAU - tol {
            return vec![(lo, lo + TAU)];
        }
    }
    v
}

/// Joins curves end to end into paths, going straight on where several meet. Curves of
/// different styles are never mixed. Returns indices with `true` when a curve runs backwards.
pub fn chains(rules: &[Rule]) -> Vec<Vec<(usize, bool)>> {
    let mut nodes = Nodes::default();
    let ends: Vec<[usize; 2]> = rules.iter().map(|r| [nodes.get(r.curve.start()), nodes.get(r.curve.end())]).collect();
    let mut at: HashMap<(StyleId, usize), Vec<usize>> = HashMap::new();
    for (i, r) in rules.iter().enumerate() {
        for n in ends[i] {
            at.entry((r.style, n)).or_default().push(i);
        }
    }
    let odd = |i: usize| ends[i].iter().any(|n| at[&(rules[i].style, *n)].len() % 2 == 1);
    let mut used = vec![false; rules.len()];
    let mut out = Vec::new();
    // Paths that start at a loose end come out longer than those that start in the middle.
    let order = (0..rules.len()).filter(|&i| odd(i)).chain((0..rules.len()).filter(|&i| !odd(i)));
    for first in order {
        if used[first] {
            continue;
        }
        used[first] = true;
        let style = rules[first].style;
        let back = at[&(style, ends[first][0])].len().is_multiple_of(2) && at[&(style, ends[first][1])].len() % 2 == 1;
        let mut path = vec![(first, back)];
        loop {
            let (last, back) = path[path.len() - 1];
            let tip = ends[last][usize::from(!back)];
            let dir = heading(&rules[last].curve, back, true);
            let onward = |i: usize| {
                let back = ends[i][0] != tip;
                (heading(&rules[i].curve, back, false).dot(dir), back)
            };
            let next = at[&(style, tip)].iter().copied().filter(|&i| !used[i]).max_by(|&i, &j| onward(i).0.total_cmp(&onward(j).0));
            let Some(i) = next else { break };
            used[i] = true;
            path.push((i, onward(i).1));
        }
        out.push(path);
    }
    out
}

/// Direction of travel when leaving (`end`) or entering a curve.
fn heading(c: &Curve, back: bool, end: bool) -> P2 {
    let t = c.tangent(if end != back { 1.0 } else { 0.0 });
    if back {
        -t
    } else {
        t
    }
}

/// Numbers for places, so that ends a hair apart count as one.
#[derive(Default)]
struct Nodes {
    grid: HashMap<(i64, i64), Vec<(P2, usize)>>,
    count: usize,
}

impl Nodes {
    fn get(&mut self, p: P2) -> usize {
        let key = |q: P2| ((q.x / 0.1).floor() as i64, (q.y / 0.1).floor() as i64);
        for d in [pt(0.0, 0.0), pt(0.1, 0.0), pt(-0.1, 0.0), pt(0.0, 0.1), pt(0.0, -0.1), pt(0.1, 0.1), pt(-0.1, 0.1), pt(0.1, -0.1), pt(-0.1, -0.1)] {
            if let Some((_, n)) = self.grid.get(&key(p + d)).into_iter().flatten().find(|(q, _)| q.dist(p) < TOL) {
                return *n;
            }
        }
        self.grid.entry(key(p)).or_default().push((p, self.count));
        self.count += 1;
        self.count - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_model::style::{CREASING, CUTTING};

    fn line(style: StyleId, a: (f64, f64), b: (f64, f64)) -> Object {
        Object::curve(style, Curve::line(pt(a.0, a.1), pt(b.0, b.1)))
    }

    #[test]
    fn a_shared_cut_is_kept_once_and_pieces_grow_together() {
        let v = [
            line(CUTTING, (0.0, 0.0), (100.0, 0.0)),
            line(CUTTING, (80.0, 0.0), (20.0, 0.0)),
            line(CUTTING, (100.0, 0.0), (150.0, 0.0)),
            line(CUTTING, (160.0, 0.0), (170.0, 0.0)),
        ];
        let mut len: Vec<f64> = join(&Project::default(), &v, Process::is_structural).iter().map(|r| r.curve.len()).collect();
        len.sort_by(f64::total_cmp);
        assert_eq!(len.len(), 2);
        assert!((len[0] - 10.0).abs() < 1e-9 && (len[1] - 150.0).abs() < 1e-9);
    }

    #[test]
    fn a_cut_takes_the_place_of_a_crease_below_it() {
        let v = [line(CREASING, (0.0, 0.0), (0.0, 100.0)), line(CUTTING, (0.0, 40.0), (0.0, 60.0))];
        let r = join(&Project::default(), &v, Process::is_structural);
        let sum = |s| r.iter().filter(|r| r.style == s).map(|r| r.curve.len()).sum::<f64>();
        assert!((sum(CUTTING) - 20.0).abs() < 1e-9 && (sum(CREASING) - 80.0).abs() < 1e-9);
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn arcs_close_into_a_circle() {
        let arc = |start: f64, sweep: f64| Object::curve(CUTTING, Curve::Arc { c: pt(5.0, 5.0), r: 4.0, start, sweep });
        let r = join(&Project::default(), &[arc(1.0, 3.0), arc(1.0, -2.0), arc(4.0, TAU - 5.0)], Process::is_structural);
        assert_eq!(r.len(), 1);
        assert!(r[0].curve.is_closed());
    }

    #[test]
    fn four_sides_make_one_path() {
        let v = [
            line(CUTTING, (0.0, 0.0), (10.0, 0.0)),
            line(CUTTING, (10.0, 10.0), (10.0, 0.0)),
            line(CUTTING, (0.0, 0.0), (0.0, 10.0)),
            line(CUTTING, (10.0, 10.0), (0.0, 10.0)),
        ];
        let r = join(&Project::default(), &v, Process::is_structural);
        let c = chains(&r);
        assert_eq!((c.len(), c[0].len()), (1, 4));
    }
}
