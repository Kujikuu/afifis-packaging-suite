//! Which knives and creasing rules a die maker cuts and bends: every piece of steel with its
//! length, its bends in order, and where it is notched for the bridges.

use crate::die::standing;
use crate::lines::Rule;
use tayya_geom::{Curve, Xf, P2};
use tayya_model::{Dieboard, Object, Project, StyleId};

/// Ends nearer than this meet.
const TOUCH: f64 = 0.05;
/// Steel is not folded back further than this. A sharper corner is made of two pieces.
const SHARPEST: f64 = 120.0;
/// Where more than two rules meet, only those that run on this straight are one piece.
const RUNS_ON: f64 = 20.0;

/// One thing after the other along a piece of steel. A turn to the left is positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Straight(f64),
    Corner(f64),
    Arc {
        radius: f64,
        turn: f64,
    },
    /// A curve without one radius.
    Free {
        len: f64,
        turn: f64,
    },
}

/// Pieces of steel that are all the same.
#[derive(Clone, Debug)]
pub struct Steel {
    pub style: StyleId,
    pub name: String,
    pub pt: f64,
    pub count: usize,
    pub len: f64,
    pub closed: bool,
    pub steps: Vec<Step>,
    /// Middles of the bridges, from the start.
    pub bridges: Vec<f64>,
    /// As it is seen from above, with its first point at (0, 0).
    pub shape: Vec<Curve>,
}

impl Steel {
    pub fn bends(&self) -> usize {
        self.steps.iter().filter(|s| !matches!(s, Step::Straight(_))).count()
    }
}

/// All steel of a die, the longest pieces of each kind first. No piece is longer than `longest`,
/// unless it is one curve.
pub fn steel(project: &Project, die: &Dieboard, lines: &[Object], longest: f64) -> Vec<Steel> {
    let (rules, bridges) = standing(project, die, lines);
    let mut out: Vec<Steel> = Vec::new();
    for chain in chains(&rules).iter().flat_map(|c| pieces(&rules, c, longest)) {
        let one = piece(project, &rules, &bridges, &chain);
        let back: Vec<(usize, bool)> = chain.iter().rev().map(|(i, turned)| (*i, !turned)).collect();
        let other = piece(project, &rules, &bridges, &back);
        match out.iter_mut().find(|s| same(s, &one) || same(s, &other)) {
            Some(s) => s.count += 1,
            None => out.push(one),
        }
    }
    out.sort_by(|a, b| a.style.cmp(&b.style).then(b.len.total_cmp(&a.len)));
    out
}

/// First and last point of a rule, when it is walked along.
fn ends(r: &Rule, turned: bool) -> [P2; 2] {
    if turned {
        [r.curve.end(), r.curve.start()]
    } else {
        [r.curve.start(), r.curve.end()]
    }
}

/// Direction at the start of a rule and at its end, when it is walked along.
fn directions(r: &Rule, turned: bool) -> (P2, P2) {
    let c = if turned { r.curve.reversed() } else { r.curve };
    (c.tangent(0.0).unit(), c.tangent(1.0).unit())
}

fn degrees(from: P2, to: P2) -> f64 {
    from.cross(to).atan2(from.dot(to)).to_degrees()
}

/// Which end goes on into which other end. An end is a rule and whether it is its last point.
fn partners(rules: &[Rule]) -> Vec<[Option<(usize, bool)>; 2]> {
    let all: Vec<(usize, bool)> = (0..rules.len()).filter(|i| !rules[*i].curve.is_closed()).flat_map(|i| [(i, false), (i, true)]).collect();
    let at = |e: (usize, bool)| ends(&rules[e.0], e.1)[0];
    // Leaving the corner along the rule.
    let away = |e: (usize, bool)| directions(&rules[e.0], e.1).0;
    let mut pairs = Vec::new();
    for (k, &a) in all.iter().enumerate() {
        let meets = |b: &(usize, bool)| rules[b.0].style == rules[a.0].style && at(*b).near(at(a), TOUCH);
        let here = all.iter().filter(|b| meets(b)).count();
        for &b in all[k + 1..].iter().filter(|b| meets(b)) {
            let turn = degrees(-away(a), away(b)).abs();
            if turn <= if here == 2 { SHARPEST } else { RUNS_ON } {
                pairs.push((turn, a, b));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![[None; 2]; rules.len()];
    for (_, a, b) in pairs {
        if a != b && out[a.0][usize::from(a.1)].is_none() && out[b.0][usize::from(b.1)].is_none() {
            out[a.0][usize::from(a.1)] = Some(b);
            out[b.0][usize::from(b.1)] = Some(a);
        }
    }
    out
}

/// Rules that are one piece of steel, in order. `true` when a rule is walked from its end.
fn chains(rules: &[Rule]) -> Vec<Vec<(usize, bool)>> {
    let next = partners(rules);
    let mut used = vec![false; rules.len()];
    let mut out = Vec::new();
    // Open ones start at a loose end. What is left after that goes round.
    for open in [true, false] {
        for i in 0..rules.len() {
            let start = [false, true].into_iter().find(|t| !open || next[i][usize::from(*t)].is_none());
            let (false, Some(turned)) = (used[i], start) else { continue };
            let mut chain = Vec::new();
            let mut now = Some((i, turned));
            while let Some((k, turned)) = now.filter(|n| !used[n.0]) {
                used[k] = true;
                chain.push((k, turned));
                now = next[k][usize::from(!turned)];
            }
            out.push(chain);
        }
    }
    out
}

/// Cuts a chain that is too long, always between two rules.
fn pieces(rules: &[Rule], chain: &[(usize, bool)], longest: f64) -> Vec<Vec<(usize, bool)>> {
    let mut out: Vec<Vec<(usize, bool)>> = vec![vec![]];
    let mut len = 0.0;
    for &(i, turned) in chain {
        let more = rules[i].curve.len();
        if len + more > longest && len > 0.0 {
            out.push(vec![]);
            len = 0.0;
        }
        len += more;
        out.last_mut().into_iter().for_each(|p| p.push((i, turned)));
    }
    out
}

fn piece(project: &Project, rules: &[Rule], bridges: &[Vec<f64>], chain: &[(usize, bool)]) -> Steel {
    let style = project.style(rules[chain[0].0].style);
    let start = ends(&rules[chain[0].0], chain[0].1)[0];
    let last = chain[chain.len() - 1];
    let closed = rules[chain[0].0].curve.is_closed() || (chain.len() > 1 && ends(&rules[last.0], last.1)[1].near(start, TOUCH));
    let mut s = Steel {
        style: rules[chain[0].0].style,
        name: style.name.clone(),
        pt: style.rule_pt,
        count: 1,
        len: 0.0,
        closed,
        steps: vec![],
        bridges: vec![],
        shape: vec![],
    };
    let mut before: Option<P2> = None;
    for &(i, turned) in chain {
        let c = if turned { rules[i].curve.reversed() } else { rules[i].curve };
        let (first, end) = directions(&rules[i], turned);
        let corner = before.map_or(0.0, |b| degrees(b, first));
        if corner.abs() > 0.5 {
            s.steps.push(Step::Corner(corner));
        }
        let len = c.len();
        s.steps.push(match c {
            Curve::Line { .. } => Step::Straight(len),
            Curve::Arc { r, .. } => Step::Arc { radius: r, turn: (len / r).to_degrees() * side(&c) },
            Curve::Bezier { .. } => Step::Free { len, turn: degrees(first, end) },
        });
        let mut own: Vec<f64> = bridges[i].iter().map(|b| s.len + if turned { len - b } else { *b }).collect();
        own.sort_by(f64::total_cmp);
        s.bridges.extend(own);
        s.len += len;
        s.shape.push(c.transform(&Xf::translate(-start)));
        before = Some(end);
    }
    if let (true, Some(b)) = (closed, before) {
        let corner = degrees(b, directions(&rules[chain[0].0], chain[0].1).0);
        if corner.abs() > 0.5 {
            s.steps.push(Step::Corner(corner));
        }
    }
    s
}

/// 1 for an arc that turns to the left, -1 to the right.
fn side(c: &Curve) -> f64 {
    let (a, b) = (c.tangent(0.0), c.tangent(0.01));
    a.cross(b).signum()
}

/// Whether two pieces come out of the bender the same.
fn same(a: &Steel, b: &Steel) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() < 0.1;
    let step = |x: &Step, y: &Step| match (x, y) {
        (Step::Straight(x), Step::Straight(y)) | (Step::Corner(x), Step::Corner(y)) => near(*x, *y),
        (Step::Arc { radius: r, turn: x }, Step::Arc { radius: q, turn: y }) => near(*r, *q) && near(*x, *y),
        (Step::Free { len: l, turn: x }, Step::Free { len: m, turn: y }) => near(*l, *m) && near(*x, *y),
        _ => false,
    };
    a.style == b.style
        && a.closed == b.closed
        && a.steps.len() == b.steps.len()
        && a.bridges.len() == b.bridges.len()
        && a.steps.iter().zip(&b.steps).all(|(x, y)| step(x, y))
        && a.bridges.iter().zip(&b.bridges).all(|(x, y)| (x - y).abs() < 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::pt;
    use tayya_model::style::{CREASING, CUTTING};

    fn made(lines: &[(StyleId, Curve)], longest: f64) -> Vec<Steel> {
        let objects: Vec<Object> = lines.iter().enumerate().map(|(i, (s, c))| Object { id: i as u64 + 1, ..Object::curve(*s, *c) }).collect();
        let die = Dieboard { bridge_width: 0.0, stripping_knives: false, ..tayya_library::dieboard_defaults(1) };
        steel(&Project::default(), &die, &objects, longest)
    }

    #[test]
    fn a_bent_knife_is_one_piece_and_twins_are_counted() {
        // A flap with round corners, and the same one drawn the other way around next to it.
        let flap = |x: f64, flip: bool| {
            let mut v = vec![
                Curve::line(pt(x, 0.0), pt(x, 30.0)),
                Curve::arc_center(pt(x + 5.0, 30.0), pt(x, 30.0), pt(x + 5.0, 35.0), false),
                Curve::line(pt(x + 5.0, 35.0), pt(x + 60.0, 35.0)),
                Curve::line(pt(x + 60.0, 35.0), pt(x + 60.0, 0.0)),
            ];
            if flip {
                v = v.iter().rev().map(Curve::reversed).collect();
            }
            v
        };
        let mut lines: Vec<(StyleId, Curve)> = flap(0.0, false).into_iter().chain(flap(100.0, true)).map(|c| (CUTTING, c)).collect();
        lines.push((CREASING, Curve::line(pt(0.0, 0.0), pt(60.0, 0.0))));
        let s = made(&lines, 1000.0);
        assert_eq!(s.len(), 2, "{s:#?}");
        let (knife, crease) = if s[0].style == CUTTING { (&s[0], &s[1]) } else { (&s[1], &s[0]) };
        assert_eq!((knife.count, knife.bends(), crease.count, crease.bends()), (2, 2, 1, 0), "{knife:#?}");
        assert!((knife.len - (30.0 + 5.0 * std::f64::consts::FRAC_PI_2 + 55.0 + 35.0)).abs() < 1e-6);
        let corners: Vec<f64> = knife.steps.iter().filter_map(|s| if let Step::Corner(d) = s { Some(*d) } else { None }).collect();
        assert!(corners.len() == 1 && (corners[0].abs() - 90.0).abs() < 1e-6, "{corners:?}");
        assert!(knife.steps.iter().any(|s| matches!(s, Step::Arc { radius, turn } if (radius - 5.0).abs() < 1e-6 && (turn.abs() - 90.0).abs() < 1e-6)));
        // Shorter steel takes more pieces, and the total stays.
        let short = made(&lines, 60.0);
        assert!(short.iter().map(|s| s.count).sum::<usize>() > 3 && short.iter().all(|s| s.len <= 60.0));
        let total = |v: &[Steel]| v.iter().map(|s| s.len * s.count as f64).sum::<f64>();
        assert!((total(&s) - total(&short)).abs() < 1e-6);
    }

    #[test]
    fn rules_that_only_touch_stay_apart() {
        let v = [
            (CUTTING, Curve::line(pt(0.0, 0.0), pt(50.0, 0.0))),
            // A branch in the middle, and a corner that is too sharp to bend.
            (CUTTING, Curve::line(pt(25.0, 0.0), pt(25.0, 40.0))),
            (CUTTING, Curve::line(pt(50.0, 0.0), pt(5.0, 10.0))),
        ];
        assert_eq!(made(&v, 1000.0).iter().map(|s| s.count).sum::<usize>(), 3);
        // A window goes all the way round.
        let c = [pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 20.0), pt(0.0, 20.0)];
        let window: Vec<(StyleId, Curve)> = (0..4).map(|i| (CUTTING, Curve::line(c[i], c[(i + 1) % 4]))).collect();
        let s = made(&window, 1000.0);
        assert!(s.len() == 1 && s[0].closed && s[0].bends() == 4 && (s[0].len - 120.0).abs() < 1e-6, "{s:#?}");
    }
}
