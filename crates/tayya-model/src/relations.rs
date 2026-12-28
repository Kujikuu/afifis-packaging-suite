//! Relations between hand-drawn objects (parallel, tangent, a distance with a formula...)
//! and the solver that moves the objects until all of them hold.

use crate::expr::Values;
use crate::object::{Geom, ObjId, Object};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tayya_geom::{pt, Curve, P2};

/// A named point of an object.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Spot {
    Start(ObjId),
    End(ObjId),
    Center(ObjId),
}

impl Spot {
    pub fn object(self) -> ObjId {
        match self {
            Spot::Start(o) | Spot::End(o) | Spot::Center(o) => o,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Relation {
    Coincident(Spot, Spot),
    Fixed(Spot, P2),
    OnObject(Spot, ObjId),
    Horizontal(ObjId),
    Vertical(ObjId),
    Parallel(ObjId, ObjId),
    Perpendicular(ObjId, ObjId),
    Equal(ObjId, ObjId),
    Tangent(ObjId, ObjId),
    Concentric(ObjId, ObjId),
    Length(ObjId, String),
    Radius(ObjId, String),
    Angle(ObjId, ObjId, String),
    /// Between two points: straight, horizontal or vertical.
    Distance {
        a: Spot,
        b: Spot,
        axis: Axis,
        expr: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    Free,
    X,
    Y,
}

impl Relation {
    pub fn label(&self) -> String {
        match self {
            Relation::Coincident(..) => "Coincident".into(),
            Relation::Fixed(..) => "Fixed point".into(),
            Relation::OnObject(..) => "Point on object".into(),
            Relation::Horizontal(_) => "Horizontal".into(),
            Relation::Vertical(_) => "Vertical".into(),
            Relation::Parallel(..) => "Parallel".into(),
            Relation::Perpendicular(..) => "Perpendicular".into(),
            Relation::Equal(..) => "Equal".into(),
            Relation::Tangent(..) => "Tangent".into(),
            Relation::Concentric(..) => "Concentric".into(),
            Relation::Length(_, e) => format!("Length = {e}"),
            Relation::Radius(_, e) => format!("Radius = {e}"),
            Relation::Angle(_, _, e) => format!("Angle = {e}"),
            Relation::Distance { axis, expr, .. } => match axis {
                Axis::Free => format!("Distance = {expr}"),
                Axis::X => format!("Horizontal distance = {expr}"),
                Axis::Y => format!("Vertical distance = {expr}"),
            },
        }
    }
    pub fn objects(&self) -> Vec<ObjId> {
        match self {
            Relation::Coincident(a, b) | Relation::Distance { a, b, .. } => vec![a.object(), b.object()],
            Relation::Fixed(a, _) => vec![a.object()],
            Relation::OnObject(a, o) => vec![a.object(), *o],
            Relation::Horizontal(a) | Relation::Vertical(a) | Relation::Length(a, _) | Relation::Radius(a, _) => vec![*a],
            Relation::Parallel(a, b)
            | Relation::Perpendicular(a, b)
            | Relation::Equal(a, b)
            | Relation::Tangent(a, b)
            | Relation::Concentric(a, b)
            | Relation::Angle(a, b, _) => vec![*a, *b],
        }
    }
    /// The formula, for relations that have one.
    pub fn expr_mut(&mut self) -> Option<&mut String> {
        match self {
            Relation::Length(_, e) | Relation::Radius(_, e) | Relation::Angle(_, _, e) => Some(e),
            Relation::Distance { expr, .. } => Some(expr),
            _ => None,
        }
    }
}

/// Unknowns of one object inside the long list of numbers the solver works on.
struct Slots {
    at: BTreeMap<ObjId, (usize, Curve)>,
}

impl Slots {
    fn curve(&self, id: ObjId, x: &[f64]) -> Option<Curve> {
        let (i, c) = self.at.get(&id)?;
        let v = &x[*i..];
        Some(match c {
            Curve::Line { .. } => Curve::line(pt(v[0], v[1]), pt(v[2], v[3])),
            Curve::Arc { sweep, .. } if c.is_closed() => Curve::Arc { c: pt(v[0], v[1]), r: v[2].abs(), start: 0.0, sweep: *sweep },
            // Angles are kept as lengths along the arc, so all unknowns are of one size.
            Curve::Arc { r, .. } => Curve::Arc { c: pt(v[0], v[1]), r: v[2].abs(), start: v[3] / r, sweep: v[4] / r },
            Curve::Bezier { .. } => Curve::Bezier { p: [pt(v[0], v[1]), pt(v[2], v[3]), pt(v[4], v[5]), pt(v[6], v[7])] },
        })
    }
    fn spot(&self, s: Spot, x: &[f64]) -> Option<P2> {
        let c = self.curve(s.object(), x)?;
        Some(match (s, c) {
            (Spot::Start(_), _) => c.start(),
            (Spot::End(_), _) => c.end(),
            (Spot::Center(_), Curve::Arc { c, .. }) => c,
            (Spot::Center(_), _) => c.mid(),
        })
    }
}

fn unknowns(c: &Curve) -> Vec<f64> {
    match *c {
        Curve::Line { a, b } => vec![a.x, a.y, b.x, b.y],
        Curve::Arc { c: m, r, .. } if c.is_closed() => vec![m.x, m.y, r],
        Curve::Arc { c, r, start, sweep } => vec![c.x, c.y, r, start * r, sweep * r],
        Curve::Bezier { p } => p.iter().flat_map(|q| [q.x, q.y]).collect(),
    }
}

/// Moves the objects so that the relations hold. Returns what could not be met.
pub fn solve(objects: &mut [Object], relations: &[Relation], values: &Values) -> Vec<String> {
    let mut problems = Vec::new();
    // Work the formulas out first.
    let mut goals: Vec<(&Relation, f64)> = Vec::new();
    for r in relations {
        let text = match r {
            Relation::Length(_, e) | Relation::Radius(_, e) | Relation::Angle(_, _, e) => e,
            Relation::Distance { expr, .. } => expr,
            _ => {
                goals.push((r, 0.0));
                continue;
            }
        };
        match crate::expr::eval(text, values) {
            Ok(v) => goals.push((r, v)),
            Err(e) => problems.push(format!("{}: {e}", r.label())),
        }
    }
    let mut slots = Slots { at: BTreeMap::new() };
    let mut x: Vec<f64> = Vec::new();
    for o in objects.iter() {
        if !goals.iter().any(|(r, _)| r.objects().contains(&o.id)) {
            continue;
        }
        if let Some(c) = o.as_curve() {
            slots.at.insert(o.id, (x.len(), *c));
            x.extend(unknowns(c));
        }
    }
    if x.is_empty() {
        return problems;
    }
    let residuals = |x: &[f64]| -> Vec<f64> {
        let mut out = Vec::new();
        for (r, goal) in &goals {
            residual(r, *goal, &slots, x, &mut out);
        }
        out
    };
    let norm = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let mut r = residuals(&x);
    let mut damping = 1e-3;
    for _ in 0..80 {
        let now = norm(&r);
        if now < 1e-18 {
            break;
        }
        let (n, m) = (x.len(), r.len());
        let mut jac = vec![0.0; n * m];
        for k in 0..n {
            let h = 1e-6;
            let mut y = x.clone();
            y[k] += h;
            for (i, v) in residuals(&y).iter().enumerate() {
                jac[i * n + k] = (v - r[i]) / h;
            }
        }
        let mut better = false;
        for _ in 0..8 {
            // (JᵀJ + damping) step = -Jᵀr
            let mut a = vec![0.0; n * n];
            let mut b = vec![0.0; n];
            for i in 0..m {
                let row = &jac[i * n..(i + 1) * n];
                for p in 0..n {
                    if row[p] == 0.0 {
                        continue;
                    }
                    b[p] -= row[p] * r[i];
                    for q in 0..n {
                        a[p * n + q] += row[p] * row[q];
                    }
                }
            }
            for p in 0..n {
                a[p * n + p] += damping;
            }
            let Some(step) = linear_solve(a, b) else { break };
            let y: Vec<f64> = x.iter().zip(&step).map(|(a, b)| a + b).collect();
            let ry = residuals(&y);
            if norm(&ry) < now {
                x = y;
                r = ry;
                damping = (damping * 0.1).max(1e-12);
                better = true;
                break;
            }
            damping *= 10.0;
        }
        if !better {
            break;
        }
    }
    if norm(&r).sqrt() > 1e-3 {
        problems.push("The relations contradict each other, so some of them don't hold".into());
    }
    for o in objects.iter_mut() {
        if let (Some(c), Geom::Curve(g)) = (slots.curve(o.id, &x), &mut o.geom) {
            *g = c;
        }
    }
    problems
}

fn residual(r: &Relation, goal: f64, s: &Slots, x: &[f64], out: &mut Vec<f64>) {
    let line = |id: ObjId| s.curve(id, x).map(|c| c.end() - c.start());
    let arc = |id: ObjId| match s.curve(id, x) {
        Some(Curve::Arc { c, r, .. }) => Some((c, r)),
        _ => None,
    };
    let mut both = |a: Option<P2>, b: Option<P2>| {
        if let (Some(a), Some(b)) = (a, b) {
            out.extend([a.x - b.x, a.y - b.y]);
        }
    };
    match r {
        Relation::Coincident(a, b) => both(s.spot(*a, x), s.spot(*b, x)),
        Relation::Fixed(a, p) => both(s.spot(*a, x), Some(*p)),
        Relation::Concentric(a, b) => both(arc(*a).map(|v| v.0), arc(*b).map(|v| v.0)),
        Relation::OnObject(a, o) => {
            if let (Some(p), Some(c)) = (s.spot(*a, x), s.curve(*o, x)) {
                out.push(match c {
                    Curve::Line { a, b } => (p - a).cross((b - a).unit()),
                    Curve::Arc { c, r, .. } => p.dist(c) - r,
                    Curve::Bezier { .. } => c.nearest(p).1,
                });
            }
        }
        Relation::Horizontal(a) => out.extend(line(*a).map(|v| v.y)),
        Relation::Vertical(a) => out.extend(line(*a).map(|v| v.x)),
        Relation::Parallel(a, b) => {
            if let (Some(u), Some(v)) = (line(*a), line(*b)) {
                out.push(u.unit().cross(v.unit()) * 50.0);
            }
        }
        Relation::Perpendicular(a, b) => {
            if let (Some(u), Some(v)) = (line(*a), line(*b)) {
                out.push(u.unit().dot(v.unit()) * 50.0);
            }
        }
        Relation::Equal(a, b) => match (arc(*a), arc(*b)) {
            (Some(p), Some(q)) => out.push(p.1 - q.1),
            _ => {
                if let (Some(u), Some(v)) = (line(*a), line(*b)) {
                    out.push(u.len() - v.len());
                }
            }
        },
        Relation::Tangent(a, b) => match (arc(*a), arc(*b)) {
            (Some((c1, r1)), Some((c2, r2))) => {
                // Touching from outside or from inside, whichever is nearer now.
                let d = c1.dist(c2);
                let (o, i) = (d - r1 - r2, d - (r1 - r2).abs());
                out.push(if o.abs() < i.abs() { o } else { i });
            }
            (Some((c, r)), None) | (None, Some((c, r))) => {
                let l = if arc(*a).is_some() { *b } else { *a };
                if let Some(l) = s.curve(l, x) {
                    let d = (c - l.start()).cross((l.end() - l.start()).unit());
                    out.push(d.abs() - r);
                }
            }
            _ => {}
        },
        Relation::Length(a, _) => out.extend(s.curve(*a, x).map(|c| c.len() - goal)),
        Relation::Radius(a, _) => out.extend(arc(*a).map(|v| v.1 - goal)),
        Relation::Angle(a, b, _) => {
            if let (Some(u), Some(v)) = (line(*a), line(*b)) {
                // Lines have no direction here: 30 and 150 degrees apart look the same.
                let now = u.cross(v).atan2(u.dot(v)).to_degrees();
                let near = [goal, -goal, 180.0 - goal, goal - 180.0].into_iter().min_by(|p, q| (now - p).abs().total_cmp(&(now - q).abs()));
                out.push((now - near.unwrap_or(goal)).to_radians() * 50.0);
            }
        }
        Relation::Distance { a, b, axis, .. } => {
            if let (Some(p), Some(q)) = (s.spot(*a, x), s.spot(*b, x)) {
                let d = q - p;
                out.push(match axis {
                    Axis::Free => d.len() - goal,
                    Axis::X => d.x.abs() - goal,
                    Axis::Y => d.y.abs() - goal,
                });
            }
        }
    }
}

/// Gaussian elimination with pivoting.
fn linear_solve(mut a: Vec<f64>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i * n + k].abs().total_cmp(&a[j * n + k].abs()))?;
        if a[p * n + k].abs() < 1e-300 {
            return None;
        }
        if p != k {
            for c in 0..n {
                a.swap(k * n + c, p * n + c);
            }
            b.swap(k, p);
        }
        for i in k + 1..n {
            let f = a[i * n + k] / a[k * n + k];
            if f != 0.0 {
                for c in k..n {
                    a[i * n + c] -= f * a[k * n + c];
                }
                b[i] -= f * b[k];
            }
        }
    }
    for k in (0..n).rev() {
        let sum: f64 = (k + 1..n).map(|c| a[k * n + c] * b[c]).sum();
        b[k] = (b[k] - sum) / a[k * n + k];
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::CUTTING;

    fn obj(id: ObjId, c: Curve) -> Object {
        Object { id, ..Object::curve(CUTTING, c) }
    }

    #[test]
    fn a_crooked_square_becomes_a_rectangle_of_the_given_size() {
        let p = [pt(0.0, 0.0), pt(40.0, 3.0), pt(43.0, 38.0), pt(-2.0, 35.0)];
        let mut o: Vec<Object> = (0..4).map(|i| obj(i as u64 + 1, Curve::line(p[i], p[(i + 1) % 4]))).collect();
        let mut rel: Vec<Relation> = (1..=4).map(|i| Relation::Coincident(Spot::End(i), Spot::Start(i % 4 + 1))).collect();
        rel.extend([
            Relation::Fixed(Spot::Start(1), pt(0.0, 0.0)),
            Relation::Horizontal(1),
            Relation::Vertical(2),
            Relation::Parallel(1, 3),
            Relation::Perpendicular(3, 4),
            Relation::Length(1, "A*2".into()),
            Relation::Distance { a: Spot::Start(2), b: Spot::End(2), axis: Axis::Y, expr: "A".into() },
        ]);
        let mut v = Values::default();
        v.vars.insert("A".into(), 30.0);
        assert!(solve(&mut o, &rel, &v).is_empty());
        let c = *o[2].as_curve().unwrap();
        assert!(c.start().near(pt(60.0, 30.0), 1e-3), "{c:?}");
        assert!(c.end().near(pt(0.0, 30.0), 1e-3), "{c:?}");
    }

    #[test]
    fn a_line_becomes_tangent_to_a_circle() {
        let mut o = vec![obj(1, Curve::circle(pt(0.0, 0.0), 10.0)), obj(2, Curve::line(pt(-20.0, 12.0), pt(20.0, 14.0)))];
        let rel = [Relation::Tangent(1, 2), Relation::Radius(1, "15".into()), Relation::Horizontal(2)];
        assert!(solve(&mut o, &rel, &Values::default()).is_empty());
        let Curve::Arc { c, r, .. } = *o[0].as_curve().unwrap() else { panic!() };
        assert!((r - 15.0).abs() < 1e-4);
        assert!(((o[1].as_curve().unwrap().start().y - c.y).abs() - 15.0).abs() < 1e-3);
    }

    #[test]
    fn contradictions_are_reported() {
        let mut o = vec![obj(1, Curve::line(pt(0.0, 0.0), pt(10.0, 0.0)))];
        let rel = [Relation::Length(1, "20".into()), Relation::Length(1, "30".into())];
        assert_eq!(solve(&mut o, &rel, &Values::default()).len(), 1);
    }
}
