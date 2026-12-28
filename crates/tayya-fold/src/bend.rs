//! Panels that curve because their fold line is curved, as in a pillow box.
//!
//! Board bends around straight lines only. On a panel with a curved crease these lines run
//! beside its two side edges, so they all meet in one point, the tip: the panel becomes part of a
//! cone. Side edges that never meet give a cylinder, which is a cone with its tip far away.
//!
//! When the crease stays in one plane, the panel on its other side is the mirror image of the
//! first in that plane. This fixes the shape. Seen from the tip, a line that reaches the crease
//! after `r` millimetres leaves the plane at the angle whose sine is `d / r`, and `d` follows from
//! how far the box is folded.

use crate::math::{v3, Pose, V3};
use crate::structure::{Hinge, Structure};
use tayya_geom::{pt, P2};

/// Pieces that a curve is divided into.
const PARTS: usize = 28;
/// The steepest that the board may rise. At 1 it would stand upright.
const STEEPEST: f64 = 0.97;
/// Distance to the tip when the lines of a panel are parallel.
const FAR: f64 = 1e6;

/// The shape that one curved fold gives to a panel.
#[derive(Clone, Debug)]
struct Roll {
    /// Where the bending lines meet, on the sheet and in space.
    tip: P2,
    top: V3,
    /// Direction of the first line on the sheet. The others follow, `turn` apart.
    first: P2,
    turn: f64,
    /// Direction of every line in space.
    lines: Vec<V3>,
    /// Distance from the tip to the crease on every line.
    crease: Vec<f64>,
    /// Depth in the board at which the fold turns.
    level: f64,
}

/// How a panel curves: by one curved fold, or between two.
#[derive(Clone, Debug)]
pub struct Bend {
    one: Roll,
    two: Option<Roll>,
}

/// The angle that a fold line can take. Deep curves can't fold as far as straight lines.
pub fn possible(h: &Hinge, deg: f64) -> f64 {
    if h.curve.is_empty() {
        return deg;
    }
    let (u, len) = ((h.q - h.p).unit(), h.p.dist(h.q));
    let steps = h.curve.windows(2).map(|w| ((w[1] - w[0]).dot(u).max(1e-9), u.cross(w[1] - w[0]).abs()));
    let mut slopes: Vec<(f64, f64)> = steps.map(|(along, up)| (up / along, along)).collect();
    slopes.sort_by(|a, b| b.0.total_cmp(&a.0));
    // The very ends of an arc are the steepest. They are too short to hold the fold back.
    let mut short = len * 0.1;
    let slope = slopes.iter().find(|s| {
        short -= s.1;
        short < 0.0
    });
    let most = 2.0 * (STEEPEST / slope.map_or(0.0, |s| s.0).max(1e-6)).atan().to_degrees();
    deg.clamp(-most, most)
}

/// Direction of the edge or fold line that leaves the panel's border at `corner`, beside the crease.
fn side_edge(s: &Structure, panel: usize, h: &Hinge, corner: P2) -> Option<P2> {
    let on_crease = |p: P2| h.curve.iter().any(|c| c.near(p, 1e-4));
    let ends = s.panels[panel].border.iter().flat_map(|b| [(b.0, b.1), (b.1, b.0)]);
    let next = ends.filter(|(a, b)| a.near(corner, 1e-4) && !on_crease(*b)).map(|(_, b)| b).next()?;
    let (d, along) = ((next - corner).unit(), (h.q - h.p).unit());
    // Short pieces and edges that nearly follow the crease say nothing about the bending.
    (next.dist(corner) > h.p.dist(h.q) * 0.25 && d.dot(along).abs() < 0.7).then_some(d)
}

/// The point where the bending lines of both panels beside a curved fold meet.
fn tip(s: &Structure, h: &Hinge) -> P2 {
    let (mid, u) = (h.p.lerp(h.q, 0.5), (h.q - h.p).unit());
    let far = |d: P2| mid + d * FAR;
    let mut panels = [h.a, h.b];
    panels.sort_by(|a, b| s.panels[*b].area.total_cmp(&s.panels[*a].area));
    for panel in panels {
        let (Some(a), Some(b)) = (side_edge(s, panel, h, h.p), side_edge(s, panel, h, h.q)) else { continue };
        let c = a.cross(b);
        if c.abs() < 1e-4 {
            return far((a + b).unit());
        }
        let tip = h.p + a * ((h.q - h.p).cross(b) / c);
        // A panel can't reach over the tip.
        let out = (mid - tip).unit();
        let clear = [h.a, h.b].iter().all(|k| s.panels[*k].region.outer.iter().all(|p| (*p - tip).dot(out) > mid.dist(tip) * 0.1));
        if clear {
            return tip;
        }
    }
    far(pt(-u.y, u.x))
}

impl Roll {
    /// Shape of the panel on the right of the fold (`h.a`), or on the left.
    fn of(s: &Structure, h: &Hinge, deg: f64, t: f64, left: bool) -> Roll {
        let deg = possible(h, deg);
        let tip = tip(s, h);
        let first = (h.p - tip).unit();
        let whole = first.cross((h.q - tip).unit()).asin();
        let turn = whole / PARTS as f64;

        let points: Vec<(f64, f64)> = h.curve.iter().map(|c| (first.cross((*c - tip).unit()).asin() / turn, c.dist(tip))).collect();
        let crease: Vec<f64> = (0..=PARTS)
            .map(|i| {
                let k = points.partition_point(|p| p.0 < i as f64).clamp(1, points.len() - 1);
                let (a, b) = (points[k - 1], points[k]);
                // A straight piece is even in one over the distance.
                let f = ((i as f64 - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
                1.0 / (1.0 / a.1 + (1.0 / b.1 - 1.0 / a.1) * f)
            })
            .collect();

        // Find the `d` that turns the panel by half of the fold.
        let half = deg.abs().to_radians() / 2.0;
        let (mut low, mut high) = (0.0, crease.iter().fold(f64::MAX, |m, r| m.min(*r)) * 0.9999);
        for _ in 0..60 {
            let d = (low + high) / 2.0;
            if frame(&from_tip(&crease, d, turn.abs())).2.z.clamp(-1.0, 1.0).acos() < half {
                low = d;
            } else {
                high = d;
            }
        }
        let lines = from_tip(&crease, low, turn.abs());
        let (x, y, up) = frame(&lines);
        let mut lines: Vec<V3> = lines.iter().map(|e| v3(e.dot(x), e.dot(y), e.dot(up))).collect();

        // The part of the crease that lies on the left goes up when the left panel folds up.
        let u = (h.q - h.p).unit();
        let at = |i: usize| tip + first.rotated(turn * i as f64) * crease[i];
        let side: f64 = (0..=PARTS).map(|i| u.cross(at(i) - h.p) * lines[i].z).sum();
        if (side >= 0.0) != ((deg >= 0.0) == left) {
            lines.iter_mut().for_each(|e| e.z = -e.z);
        }

        // The ends of the crease come closer. Its middle and its direction stay.
        let ends = [lines[0] * crease[0], lines[PARTS] * crease[PARTS]];
        let (ahead, beside) = {
            let mid = first.rotated(whole / 2.0);
            (mid, first.rotated(whole / 2.0 + turn.signum() * std::f64::consts::FRAC_PI_2))
        };
        let on_sheet = |v: V3| ahead * v.x + beside * v.y;
        let fix = on_sheet(ends[1] - ends[0]).unit();
        let (cos, sin) = (fix.dot(u), fix.cross(u));
        let lay = |v: V3| {
            let p = on_sheet(v);
            v3(p.x * cos - p.y * sin, p.x * sin + p.y * cos, v.z)
        };
        let level = if deg >= 0.0 { -t } else { 0.0 };
        let mid = h.p.lerp(h.q, 0.5);
        let top = v3(mid.x, mid.y, level) - lay((ends[0] + ends[1]) * 0.5);
        Roll { tip, top, first, turn, lines: lines.into_iter().map(lay).collect(), crease, level }
    }

    /// Height of the curve, to compare one shape with another.
    fn height(&self) -> f64 {
        (0..=PARTS).map(|i| (self.lines[i].z * self.crease[i]).abs()).fold(0.0, f64::max)
    }

    /// On which line a point of the sheet is, counted in parts.
    fn line(&self, p: P2) -> f64 {
        let d = p - self.tip;
        self.first.cross(d).atan2(self.first.dot(d)) / self.turn
    }

    fn crease_at(&self, line: f64) -> f64 {
        let i = (line.max(0.0) as usize).min(PARTS - 1);
        self.crease[i] + (self.crease[i + 1] - self.crease[i]) * (line - i as f64).clamp(0.0, 1.0)
    }

    /// Direction from the tip to a point of the bent panel, and the direction across it.
    fn directions(&self, p: P2) -> (V3, V3) {
        let across = |i: usize| (self.lines[(i + 1).min(PARTS)] - self.lines[i.saturating_sub(1)]).unit();
        let at = self.line(p);
        if at <= 0.0 || at >= PARTS as f64 {
            // Board outside of the fold goes on straight.
            let (i, over) = if at <= 0.0 { (0, at) } else { (PARTS, at - PARTS as f64) };
            let (e, a) = (self.lines[i], across(i));
            let turn = over * self.turn.abs();
            return ((e * turn.cos() + a * turn.sin()).unit(), (a * turn.cos() - e * turn.sin()).unit());
        }
        let i = (at as usize).min(PARTS - 1);
        let f = at - i as f64;
        let mix = |a: V3, b: V3| (a * (1.0 - f) + b * f).unit();
        (mix(self.lines[i], self.lines[i + 1]), mix(across(i), across(i + 1)))
    }

    fn normal(&self, p: P2) -> V3 {
        let (e, a) = self.directions(p);
        e.cross(a).unit() * self.turn.signum()
    }

    fn at(&self, p: V3) -> V3 {
        let flat = pt(p.x, p.y);
        self.top + self.directions(flat).0 * flat.dist(self.tip) + self.normal(flat) * (p.z - self.level)
    }

    /// The shape of a flap that is folded back at one end of the crease. It lies on the panel
    /// behind, which curves like this one.
    fn folded_back(&self, h: &Hinge) -> Option<Roll> {
        let mid = h.p.lerp(h.q, 0.5);
        let line = self.line(mid);
        let along = (h.q - h.p).unit().cross((mid - self.tip).unit()).abs() < 0.3;
        if !along || (line - PARTS as f64 / 2.0).abs() < PARTS as f64 * 0.25 {
            return None;
        }
        let from_end = line > PARTS as f64 / 2.0;
        // Mirror the lines in the upright plane through the fold.
        let own = |i: usize| if from_end { PARTS - i } else { i };
        let fold = self.lines[own(0)];
        let side = v3(-fold.y, fold.x, 0.0).unit();
        let mirrored = |e: V3| e - side * (2.0 * e.dot(side));
        let (first, turn) = if from_end { (self.first.rotated(self.turn * PARTS as f64), self.turn) } else { (self.first, -self.turn) };
        Some(Roll {
            first,
            turn,
            lines: (0..=PARTS).map(|i| mirrored(self.lines[own(i)])).collect(),
            crease: (0..=PARTS).map(|i| self.crease[own(i)]).collect(),
            ..self.clone()
        })
    }

    /// Divides a triangle or a line where the board bends.
    fn slice(&self, shape: &[P2]) -> Vec<Vec<P2>> {
        let mut out = Vec::new();
        let mut rest = shape.to_vec();
        for i in 0..=PARTS {
            let line = self.first.rotated(self.turn * i as f64);
            let beyond = |p: P2| line.cross(p - self.tip) * self.turn.signum();
            let (mut low, mut high) = (Vec::new(), Vec::new());
            let n = rest.len();
            for k in 0..n {
                let (p, q) = (rest[k], rest[(k + 1) % n]);
                let (a, b) = (beyond(p), beyond(q));
                if a <= 1e-7 {
                    low.push(p);
                }
                if a >= -1e-7 {
                    high.push(p);
                }
                // A line has one side only.
                if a * b < 0.0 && a.abs() > 1e-7 && b.abs() > 1e-7 && (n > 2 || k == 0) {
                    let m = p.lerp(q, a / (a - b));
                    low.push(m);
                    high.push(m);
                }
            }
            if n == 2 {
                // Keep the direction of the line.
                let order = |v: &mut Vec<P2>| v.sort_by(|x, y| x.dist(shape[0]).total_cmp(&y.dist(shape[0])));
                order(&mut low);
                order(&mut high);
            }
            if low.len() >= shape.len().min(3) {
                out.push(low);
            }
            rest = high;
            if rest.len() < shape.len().min(3) {
                return out;
            }
        }
        out.push(rest);
        // Lines that run backwards were cut from the far end first.
        if shape.len() == 2 {
            out.sort_by(|a, b| a[0].dist(shape[0]).total_cmp(&b[0].dist(shape[0])));
        }
        out
    }
}

/// Direction of every line from the tip, when each ends `d` above a plane through the tip.
/// Neighbouring lines keep the angle that they have on the sheet.
fn from_tip(crease: &[f64], d: f64, turn: f64) -> Vec<V3> {
    let wanted: Vec<f64> = crease.iter().map(|r| (d / r).asin()).collect();
    // Board can't rise faster than it is long. What is missing at the end is spread out.
    let mut rise = vec![wanted[0]];
    for w in wanted.windows(2) {
        rise.push(rise[rise.len() - 1] + (w[1] - w[0]).clamp(-turn * STEEPEST, turn * STEEPEST));
    }
    let missing = wanted[wanted.len() - 1] - rise[rise.len() - 1];
    let mut round = 0.0;
    (0..rise.len())
        .map(|i| {
            if i > 0 {
                let up = rise[i] - rise[i - 1];
                round += (turn * turn - up * up).sqrt() / ((rise[i] + rise[i - 1]) / 2.0).cos();
            }
            let up = rise[i] + missing * i as f64 / PARTS as f64;
            v3(up.cos() * round.cos(), up.cos() * round.sin(), up.sin())
        })
        .collect()
}

/// Axes of the plane through the first and last line: ahead, across, and up.
fn frame(lines: &[V3]) -> (V3, V3, V3) {
    let (a, b) = (lines[0], lines[lines.len() - 1]);
    let (x, y) = ((a + b).unit(), (b - a).unit());
    (x, y, x.cross(y))
}

impl Bend {
    /// Bend of a panel by its own curved folds. The two strongest ones decide.
    fn own(s: &Structure, panel: usize, angle: &dyn Fn(&Hinge) -> f64, t: f64) -> Option<Bend> {
        let mine = s.hinges.iter().filter(|h| !h.curve.is_empty() && (h.a == panel || h.b == panel));
        let mut rolls: Vec<Roll> = mine.map(|h| Roll::of(s, h, angle(h), t, h.b == panel)).collect();
        rolls.sort_by(|a, b| b.height().total_cmp(&a.height()));
        let mut rolls = rolls.into_iter();
        let one = rolls.next().filter(|r| r.height() > 1e-6)?;
        Some(Bend { one, two: rolls.next() })
    }

    fn folded_back(&self, h: &Hinge) -> Option<Bend> {
        let two = self.two.as_ref().map(|r| r.folded_back(h));
        Some(Bend { one: self.one.folded_back(h)?, two: two.flatten() })
    }

    /// How much the second fold decides at a point: nothing on the first fold, all on the second.
    fn share(&self, two: &Roll, p: P2) -> f64 {
        let away = |r: &Roll| (p.dist(r.tip) - r.crease_at(r.line(p))).abs();
        let (a, b) = (away(&self.one), away(two));
        if a + b < 1e-6 {
            return 0.5;
        }
        a / (a + b)
    }

    /// Moves a point of the flat panel, with its depth in the board as `z`, to the bent one.
    pub fn at(&self, p: V3) -> V3 {
        let one = self.one.at(p);
        self.two.as_ref().map_or(one, |two| one + (two.at(p) - one) * self.share(two, pt(p.x, p.y)))
    }

    /// Direction of the printed side.
    pub fn normal(&self, p: P2) -> V3 {
        let one = self.one.normal(p);
        self.two.as_ref().map_or(one, |two| (one + (two.normal(p) - one) * self.share(two, p)).unit())
    }

    /// Divides a triangle or a line where the board bends.
    pub fn slice(&self, shape: &[P2]) -> Vec<Vec<P2>> {
        let parts = self.one.slice(shape);
        match &self.two {
            Some(two) if two.tip.dist(self.one.tip) > 1.0 => parts.iter().flat_map(|p| two.slice(p)).collect(),
            _ => parts,
        }
    }

    /// Takes a fold line of the flat panel to its place on the bent one.
    pub fn carry(&self, h: &Hinge, z: f64) -> Pose {
        let at = |p: P2| self.at(v3(p.x, p.y, z));
        let (p, q, mid) = (at(h.p), at(h.q), h.p.lerp(h.q, 0.5));
        let (was, is) = ((h.q - h.p).unit(), pt(q.x - p.x, q.y - p.y).unit());
        let flat = v3(mid.x, mid.y, z);
        let turn = Pose::turn(flat, v3(0.0, 0.0, 1.0), was.cross(is).atan2(was.dot(is)));
        Pose::shift(at(mid) - flat).then_inner(&turn)
    }
}

/// Where a panel is and how it curves.
#[derive(Clone, Debug)]
pub struct Place {
    pub pose: Pose,
    pub bend: Option<Bend>,
}

impl Place {
    /// A point of the sheet, `z` above the printed side.
    pub fn at(&self, p: P2, z: f64) -> V3 {
        let flat = v3(p.x, p.y, z);
        self.pose.at(self.bend.as_ref().map_or(flat, |b| b.at(flat)))
    }
    pub fn normal(&self, p: P2) -> V3 {
        self.bend.as_ref().map_or(self.pose.z, |b| self.pose.dir(b.normal(p)))
    }
    pub fn slice(&self, shape: &[P2]) -> Vec<Vec<P2>> {
        self.bend.as_ref().map_or_else(|| vec![shape.to_vec()], |b| b.slice(shape))
    }
}

/// Bend of every panel, parents before children. `links` are (panel, hinge, parent).
pub fn bends(s: &Structure, root: usize, links: &[(usize, usize, usize)], angle: &dyn Fn(&Hinge) -> f64, t: f64, out: &mut [Option<Bend>]) {
    if s.hinges.iter().all(|h| h.curve.is_empty()) {
        return;
    }
    let has_curve = |i: usize| s.hinges.iter().any(|h| (h.a == i || h.b == i) && !h.curve.is_empty());
    out[root] = Bend::own(s, root, angle, t);
    for &(child, h, parent) in links {
        let h = &s.hinges[h];
        out[child] = match &out[parent] {
            _ if has_curve(child) => Bend::own(s, child, angle, t),
            // Lines that only mark the board leave it in one piece.
            Some(b) if angle(h).abs() < 0.01 => Some(b.clone()),
            Some(b) if angle(h).abs() > 150.0 => b.folded_back(h),
            _ => None,
        };
    }
}
