use crate::{pt, BBox, Xf, P2};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// One drawable curve. Parameter `t` always runs from 0 at the start to 1 at the end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Curve {
    Line {
        a: P2,
        b: P2,
    },
    /// `sweep` is signed: positive turns counter-clockwise. A full circle has a sweep of 2π.
    Arc {
        c: P2,
        r: f64,
        start: f64,
        sweep: f64,
    },
    Bezier {
        p: [P2; 4],
    },
}

/// Arc that starts at `a`, passes through `m` and ends at `b`. `None` when they are on one line.
pub fn arc_from_three_points(a: P2, m: P2, b: P2) -> Option<Curve> {
    let (u, v) = (m - a, b - a);
    let k = 2.0 * u.cross(v);
    if k.abs() < 1e-9 {
        return None;
    }
    let (uu, vv) = (u.dot(u), v.dot(v));
    let c = a + pt(v.y * uu - u.y * vv, u.x * vv - v.x * uu) / k;
    let start = (a - c).angle();
    let end = (b - c).angle();
    let sweep = if k > 0.0 { (end - start).rem_euclid(TAU) } else { -((start - end).rem_euclid(TAU)) };
    Some(Curve::Arc { c, r: a.dist(c), start, sweep })
}

impl Curve {
    pub fn line(a: P2, b: P2) -> Curve {
        Curve::Line { a, b }
    }
    pub fn circle(c: P2, r: f64) -> Curve {
        Curve::Arc { c, r, start: 0.0, sweep: TAU }
    }
    /// Arc around `c` from `a` to the direction of `b`, turning left when `ccw`.
    pub fn arc_center(c: P2, a: P2, b: P2, ccw: bool) -> Curve {
        let start = (a - c).angle();
        let end = (b - c).angle();
        let mut sweep = if ccw { (end - start).rem_euclid(TAU) } else { -((start - end).rem_euclid(TAU)) };
        if sweep.abs() < 1e-9 {
            sweep = if ccw { TAU } else { -TAU };
        }
        Curve::Arc { c, r: a.dist(c), start, sweep }
    }
    /// Four Bezier pieces that make an ellipse with half axes `rx`, `ry`, turned by `rot`.
    pub fn ellipse(c: P2, rx: f64, ry: f64, rot: f64) -> Vec<Curve> {
        let k = 0.552_284_749_8;
        let quad = [pt(1.0, 0.0), pt(1.0, k), pt(k, 1.0), pt(0.0, 1.0)];
        (0..4)
            .map(|i| Curve::Bezier {
                p: quad.map(|q| {
                    let q = q.rotated(i as f64 * PI / 2.0);
                    c + pt(q.x * rx, q.y * ry).rotated(rot)
                }),
            })
            .collect()
    }

    pub fn at(&self, t: f64) -> P2 {
        match *self {
            Curve::Line { a, b } => a.lerp(b, t),
            Curve::Arc { c, r, start, sweep } => c + P2::polar(r, start + sweep * t),
            Curve::Bezier { p } => {
                let u = 1.0 - t;
                p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
            }
        }
    }
    pub fn start(&self) -> P2 {
        self.at(0.0)
    }
    pub fn end(&self) -> P2 {
        self.at(1.0)
    }
    pub fn mid(&self) -> P2 {
        self.at(0.5)
    }
    /// Unit direction of travel at `t`.
    pub fn tangent(&self, t: f64) -> P2 {
        match *self {
            Curve::Line { a, b } => (b - a).unit(),
            Curve::Arc { start, sweep, .. } => P2::polar(1.0, start + sweep * t).left() * sweep.signum(),
            Curve::Bezier { p } => {
                let u = 1.0 - t;
                let d = (p[1] - p[0]) * (3.0 * u * u) + (p[2] - p[1]) * (6.0 * u * t) + (p[3] - p[2]) * (3.0 * t * t);
                if d.len() > 1e-9 {
                    d.unit()
                } else {
                    (p[3] - p[0]).unit()
                }
            }
        }
    }
    pub fn len(&self) -> f64 {
        match *self {
            Curve::Line { a, b } => a.dist(b),
            Curve::Arc { r, sweep, .. } => r * sweep.abs(),
            Curve::Bezier { .. } => {
                let n = 32;
                (0..n).map(|i| self.at(i as f64 / n as f64).dist(self.at((i + 1) as f64 / n as f64))).sum()
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() < 1e-6
    }
    pub fn is_closed(&self) -> bool {
        matches!(self, Curve::Arc { sweep, .. } if sweep.abs() > TAU - 1e-6)
    }
    pub fn reversed(&self) -> Curve {
        match *self {
            Curve::Line { a, b } => Curve::Line { a: b, b: a },
            Curve::Arc { c, r, start, sweep } => Curve::Arc { c, r, start: start + sweep, sweep: -sweep },
            Curve::Bezier { p } => Curve::Bezier { p: [p[3], p[2], p[1], p[0]] },
        }
    }
    /// The piece between two parameters.
    pub fn sub(&self, t0: f64, t1: f64) -> Curve {
        match *self {
            Curve::Line { .. } => Curve::Line { a: self.at(t0), b: self.at(t1) },
            Curve::Arc { c, r, start, sweep } => Curve::Arc { c, r, start: start + sweep * t0, sweep: sweep * (t1 - t0) },
            Curve::Bezier { p } => {
                let right = split_bezier(p, t0).1;
                let k = if t0 < 1.0 { (t1 - t0) / (1.0 - t0) } else { 1.0 };
                Curve::Bezier { p: split_bezier(right, k).0 }
            }
        }
    }
    /// Cuts the curve at every parameter in `ts` and returns the pieces in order.
    pub fn split_at(&self, ts: &[f64]) -> Vec<Curve> {
        let mut cuts: Vec<f64> = ts.iter().copied().filter(|t| *t > 1e-9 && *t < 1.0 - 1e-9).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() * self.len() < 1e-6);
        let mut out = Vec::new();
        let mut last = 0.0;
        for t in cuts.into_iter().chain([1.0]) {
            out.push(self.sub(last, t));
            last = t;
        }
        out
    }
    pub fn bbox(&self) -> BBox {
        match *self {
            Curve::Line { a, b } => BBox::of([a, b]),
            Curve::Arc { c, r, start, sweep } => {
                let mut b = BBox::of([self.start(), self.end()]);
                for q in 0..4 {
                    let ang = q as f64 * PI / 2.0;
                    if angle_param(start, sweep, ang).is_some() {
                        b.add(c + P2::polar(r, ang));
                    }
                }
                b
            }
            Curve::Bezier { .. } => BBox::of(self.flatten(0.05)),
        }
    }
    pub fn transform(&self, m: &Xf) -> Curve {
        match *self {
            Curve::Line { a, b } => Curve::Line { a: m.apply(a), b: m.apply(b) },
            Curve::Bezier { p } => Curve::Bezier { p: p.map(|q| m.apply(q)) },
            Curve::Arc { c, r, sweep, .. } => {
                let nc = m.apply(c);
                let start = (m.apply(self.start()) - nc).angle();
                Curve::Arc { c: nc, r: r * m.scale_factor(), start, sweep: if m.flips() { -sweep } else { sweep } }
            }
        }
    }
    /// Like `transform`, but turns arcs into Bezier pieces when the scaling is uneven.
    pub fn transform_any(&self, m: &Xf) -> Vec<Curve> {
        if m.keeps_shape() || !matches!(self, Curve::Arc { .. }) {
            vec![self.transform(m)]
        } else {
            self.to_beziers().iter().map(|b| b.transform(m)).collect()
        }
    }
    pub fn to_beziers(&self) -> Vec<Curve> {
        match *self {
            Curve::Bezier { .. } => vec![*self],
            Curve::Line { a, b } => vec![Curve::Bezier { p: [a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b] }],
            Curve::Arc { c, r, start, sweep } => {
                let n = (sweep.abs() / (PI / 2.0)).ceil().max(1.0) as usize;
                let step = sweep / n as f64;
                let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
                (0..n)
                    .map(|i| {
                        let (a0, a1) = (start + step * i as f64, start + step * (i + 1) as f64);
                        let (p0, p3) = (c + P2::polar(r, a0), c + P2::polar(r, a1));
                        Curve::Bezier { p: [p0, p0 + P2::polar(k, a0).left(), p3 - P2::polar(k, a1).left(), p3] }
                    })
                    .collect()
            }
        }
    }
    /// Points along the curve that stay within `tol` of it. Includes both ends.
    pub fn flatten(&self, tol: f64) -> Vec<P2> {
        let n = match *self {
            Curve::Line { .. } => 1,
            Curve::Arc { r, sweep, .. } => {
                let step = 2.0 * (1.0 - (tol / r.max(tol)).min(1.0)).acos();
                (sweep.abs() / step.max(0.02)).ceil().clamp(2.0, 512.0) as usize
            }
            Curve::Bezier { p } => {
                let bend = (p[0] - p[1] * 2.0 + p[2]).len().max((p[1] - p[2] * 2.0 + p[3]).len());
                ((0.75 * bend / tol).sqrt().ceil()).clamp(1.0, 256.0) as usize
            }
        };
        (0..=n).map(|i| self.at(i as f64 / n as f64)).collect()
    }
    /// Closest place on the curve: its parameter and how far it is.
    pub fn nearest(&self, q: P2) -> (f64, f64) {
        match *self {
            Curve::Line { a, b } => {
                let d = b - a;
                let t = if d.dot(d) < 1e-18 { 0.0 } else { ((q - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) };
                (t, q.dist(self.at(t)))
            }
            Curve::Arc { c, r, start, sweep } => {
                if let Some(t) = angle_param(start, sweep, (q - c).angle()) {
                    (t, (q.dist(c) - r).abs())
                } else {
                    let (d0, d1) = (q.dist(self.start()), q.dist(self.end()));
                    if d0 <= d1 {
                        (0.0, d0)
                    } else {
                        (1.0, d1)
                    }
                }
            }
            Curve::Bezier { .. } => {
                let n = 40;
                let mut best = (0.0, f64::INFINITY);
                for i in 0..=n {
                    let t = i as f64 / n as f64;
                    let d = q.dist(self.at(t));
                    if d < best.1 {
                        best = (t, d);
                    }
                }
                let mut step = 1.0 / n as f64;
                for _ in 0..30 {
                    step *= 0.5;
                    for t in [best.0 - step, best.0 + step] {
                        let t = t.clamp(0.0, 1.0);
                        let d = q.dist(self.at(t));
                        if d < best.1 {
                            best = (t, d);
                        }
                    }
                }
                best
            }
        }
    }
    /// Every crossing with another curve as (parameter here, parameter there, point).
    pub fn intersect(&self, other: &Curve) -> Vec<(f64, f64, P2)> {
        self.intersect_extended(other, false)
    }
    /// With `extend`, lines go on forever and arcs become whole circles, which is what
    /// Extend, Fillet and Trim to cross point need. Parameters can then be outside 0..1.
    pub fn intersect_extended(&self, other: &Curve, extend: bool) -> Vec<(f64, f64, P2)> {
        let mut out = Vec::new();
        match (*self, *other) {
            (Curve::Line { a, b }, Curve::Line { a: c, b: d }) => {
                let (u, v) = (b - a, d - c);
                let k = u.cross(v);
                if k.abs() > 1e-12 * u.len() * v.len() {
                    let t = (c - a).cross(v) / k;
                    let s = (c - a).cross(u) / k;
                    push(self, other, t, s, a.lerp(b, t), extend, &mut out);
                }
            }
            (Curve::Line { a, b }, Curve::Arc { c, r, .. }) => {
                let d = b - a;
                let (qa, qb, qc) = (d.dot(d), 2.0 * d.dot(a - c), (a - c).dot(a - c) - r * r);
                let disc = qb * qb - 4.0 * qa * qc;
                if qa > 1e-18 && disc > -1e-7 * qa * r {
                    let s = disc.max(0.0).sqrt();
                    for t in [(-qb - s) / (2.0 * qa), (-qb + s) / (2.0 * qa)] {
                        let p = a.lerp(b, t);
                        push(self, other, t, arc_param_extended(other, p), p, extend, &mut out);
                    }
                }
            }
            (Curve::Arc { .. }, Curve::Line { .. }) => {
                out = other.intersect_extended(self, extend).into_iter().map(|(s, t, p)| (t, s, p)).collect();
            }
            (Curve::Arc { c: c1, r: r1, .. }, Curve::Arc { c: c2, r: r2, .. }) => {
                let v = c2 - c1;
                let d = v.len();
                if d > 1e-9 && d <= r1 + r2 + 1e-7 && d >= (r1 - r2).abs() - 1e-7 {
                    let x = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
                    let h = (r1 * r1 - x * x).max(0.0).sqrt();
                    let m = c1 + v.unit() * x;
                    for s in [1.0, -1.0] {
                        let p = m + v.unit().left() * (h * s);
                        push(self, other, arc_param_extended(self, p), arc_param_extended(other, p), p, extend, &mut out);
                    }
                }
            }
            _ => {
                // Something is a Bezier: walk both as fine polylines, then refine.
                let (pa, pb) = (self.flatten(0.02), other.flatten(0.02));
                let (na, nb) = ((pa.len() - 1) as f64, (pb.len() - 1) as f64);
                for i in 0..pa.len() - 1 {
                    let la = Curve::line(pa[i], pa[i + 1]);
                    let ba = la.bbox().grow(1e-9);
                    for j in 0..pb.len() - 1 {
                        let lb = Curve::line(pb[j], pb[j + 1]);
                        if !ba.touches(&lb.bbox()) {
                            continue;
                        }
                        for (t, s, p) in la.intersect(&lb) {
                            out.push(((i as f64 + t) / na, (j as f64 + s) / nb, p));
                        }
                    }
                }
            }
        }
        out.dedup_by(|a, b| a.2.near(b.2, 1e-6));
        out
    }
    /// The curve shifted sideways. Positive moves to the left of its direction.
    pub fn offset(&self, d: f64) -> Option<Curve> {
        match *self {
            Curve::Line { a, b } => {
                let n = (b - a).unit().left() * d;
                Some(Curve::Line { a: a + n, b: b + n })
            }
            Curve::Arc { c, r, start, sweep } => {
                let nr = r - d * sweep.signum();
                (nr > 1e-6).then_some(Curve::Arc { c, r: nr, start, sweep })
            }
            Curve::Bezier { p } => {
                let n0 = self.tangent(0.0).left() * d;
                let n1 = self.tangent(1.0).left() * d;
                Some(Curve::Bezier { p: [p[0] + n0, p[1] + n0, p[2] + n1, p[3] + n1] })
            }
        }
    }
    /// Moves the nearer end so that the curve reaches `t` (which may be outside 0..1).
    pub fn with_end(&self, at_end: bool, t: f64) -> Curve {
        if at_end {
            self.sub_extended(0.0, t)
        } else {
            self.sub_extended(t, 1.0)
        }
    }
    fn sub_extended(&self, t0: f64, t1: f64) -> Curve {
        match *self {
            Curve::Bezier { .. } => self.sub(t0.clamp(0.0, 1.0), t1.clamp(0.0, 1.0)),
            _ => self.sub(t0, t1),
        }
    }
}

fn split_bezier(p: [P2; 4], t: f64) -> ([P2; 4], [P2; 4]) {
    let (a, b, c) = (p[0].lerp(p[1], t), p[1].lerp(p[2], t), p[2].lerp(p[3], t));
    let (d, e) = (a.lerp(b, t), b.lerp(c, t));
    let m = d.lerp(e, t);
    ([p[0], a, d, m], [m, e, c, p[3]])
}

/// Where angle `ang` falls on an arc, as 0..1, or `None` when the arc doesn't reach it.
fn angle_param(start: f64, sweep: f64, ang: f64) -> Option<f64> {
    let off = if sweep >= 0.0 { (ang - start).rem_euclid(TAU) } else { (start - ang).rem_euclid(TAU) };
    let s = sweep.abs();
    if off <= s + 1e-9 {
        Some((off / s).min(1.0))
    } else if TAU - off < 1e-9 {
        Some(0.0)
    } else {
        None
    }
}

/// Parameter of a point on the arc's full circle. Beyond the arc it goes under 0 or over 1,
/// whichever end is nearer.
fn arc_param_extended(arc: &Curve, p: P2) -> f64 {
    let Curve::Arc { c, start, sweep, .. } = *arc else { return 0.0 };
    let ang = (p - c).angle();
    if let Some(t) = angle_param(start, sweep, ang) {
        return t;
    }
    let off = if sweep >= 0.0 { (ang - start).rem_euclid(TAU) } else { (start - ang).rem_euclid(TAU) };
    let s = sweep.abs();
    if off - s <= TAU - off {
        off / s
    } else {
        -(TAU - off) / s
    }
}

fn push(a: &Curve, b: &Curve, t: f64, s: f64, p: P2, extend: bool, out: &mut Vec<(f64, f64, P2)>) {
    let (ea, eb) = (1e-6 / a.len().max(1e-9), 1e-6 / b.len().max(1e-9));
    let inside = |v: f64, e: f64| v >= -e && v <= 1.0 + e;
    if extend {
        out.push((t, s, p));
    } else if inside(t, ea) && inside(s, eb) {
        out.push((t.clamp(0.0, 1.0), s.clamp(0.0, 1.0), p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_point_arc_passes_through_its_points() {
        let (a, m, b) = (pt(0.0, 0.0), pt(5.0, 5.0), pt(10.0, 0.0));
        let arc = arc_from_three_points(a, m, b).unwrap();
        assert!(arc.start().near(a, 1e-9) && arc.end().near(b, 1e-9));
        assert!(arc.nearest(m).1 < 1e-9);
        let arc = arc_from_three_points(b, m, a).unwrap();
        assert!(arc.start().near(b, 1e-9) && arc.end().near(a, 1e-9) && arc.nearest(m).1 < 1e-9);
    }

    #[test]
    fn line_and_circle_cross_twice() {
        let hits = Curve::line(pt(-10.0, 0.0), pt(10.0, 0.0)).intersect(&Curve::circle(pt(0.0, 0.0), 5.0));
        assert_eq!(hits.len(), 2);
        assert!((hits[0].2.x.abs() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn mirror_turns_arcs_the_other_way_and_keeps_ends() {
        let arc = Curve::Arc { c: pt(3.0, 4.0), r: 2.0, start: 0.3, sweep: 1.1 };
        let m = Xf::mirror(pt(0.0, 0.0), pt(1.0, 2.0));
        let out = arc.transform(&m);
        assert!(out.start().near(m.apply(arc.start()), 1e-9));
        assert!(out.end().near(m.apply(arc.end()), 1e-9));
        assert!(out.mid().near(m.apply(arc.mid()), 1e-9));
    }

    #[test]
    fn splitting_keeps_the_length() {
        for c in [
            Curve::line(pt(0.0, 0.0), pt(7.0, 3.0)),
            Curve::Arc { c: pt(0.0, 0.0), r: 9.0, start: 0.2, sweep: -2.0 },
            Curve::Bezier { p: [pt(0.0, 0.0), pt(0.0, 10.0), pt(10.0, 10.0), pt(10.0, 0.0)] },
        ] {
            let sum: f64 = c.split_at(&[0.25, 0.7]).iter().map(Curve::len).sum();
            assert!((sum - c.len()).abs() < 0.02, "{sum} {}", c.len());
        }
    }

    #[test]
    fn inverse_transform_goes_back() {
        let m = Xf::rotate(0.7).then(Xf::scale(2.0, 3.0)).then(Xf::translate(pt(5.0, -2.0)));
        let p = pt(1.5, 2.5);
        assert!(m.inverse().apply(m.apply(p)).near(p, 1e-9));
    }
}
