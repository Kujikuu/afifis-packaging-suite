//! HPGL export and import, for plotters and older sample cutters.

use crate::fit::chains;
use crate::flat::{as_curves, bounds, Group};
use crate::sink::Sink;
use crate::Imported;
use std::fmt::Write;
use tayya_geom::{arc_from_three_points, pt, Curve, Xf, P2};
use tayya_model::style::*;
use tayya_model::{Geom, Process, StyleId};

/// Plotter units in a millimetre.
const UNITS: f64 = 40.0;

const PENS: [(StyleId, u32); 7] = [(CUTTING, 1), (CREASING, 2), (PERFORATING, 3), (HALF_CUTTING, 4), (CUT_CREASE, 5), (PLOTTING, 6), (DIMENSIONS, 7)];

fn pen(g: &Group) -> u32 {
    let style = match g.process {
        _ if g.is_artwork => PLOTTING,
        Process::Cut => CUTTING,
        Process::Crease => CREASING,
        Process::Perforate => PERFORATING,
        Process::HalfCut => HALF_CUTTING,
        Process::CutCrease => CUT_CREASE,
        Process::Auxiliary if g.style == DIMENSIONS => DIMENSIONS,
        Process::Plot => PLOTTING,
        _ => return 8,
    };
    PENS.iter().find(|p| p.0 == style).map_or(8, |p| p.1)
}

/// The drawing is moved so that its lower left corner is at (0, 0), because plotters can't go below that.
pub fn write(groups: &[Group]) -> Vec<u8> {
    let b = bounds(groups, false);
    let unit = |p: P2| (((p.x - b.min.x) * UNITS).round() as i64, ((p.y - b.min.y) * UNITS).round() as i64);
    let mut s = String::from("IN;PA;\n");
    let mut order: Vec<&Group> = groups.iter().collect();
    // Creases before cuts, so that the board still lies firm.
    order.sort_by_key(|g| std::cmp::Reverse(pen(g)));
    for g in order {
        let curves = as_curves(&g.items);
        if curves.is_empty() {
            continue;
        }
        let _ = writeln!(s, "SP{};", pen(g));
        for chain in chains(&curves, 0.01) {
            let (x, y) = unit(chain[0].start());
            let _ = write!(s, "PU{x},{y};PD;");
            for c in &chain {
                match *c {
                    Curve::Arc { c: center, sweep, .. } if stays_true(c, unit) => {
                        let (x, y) = unit(center);
                        let _ = write!(s, "AA{x},{y},{:.4},1;", sweep.to_degrees());
                        // The arc's end is rounded by the plotter, so say once more where it is.
                        if !c.is_closed() {
                            let (x, y) = unit(c.end());
                            let _ = write!(s, "PA{x},{y};");
                        }
                    }
                    _ => {
                        for p in &c.flatten(0.01)[1..] {
                            let (x, y) = unit(*p);
                            let _ = write!(s, "PA{x},{y};");
                        }
                    }
                }
            }
            s.push_str("PU;\n");
        }
    }
    s.push_str("SP0;PU0,0;\n");
    s.into_bytes()
}

/// Whether an arc keeps its place when its centre and its start move to whole plotter units. The arcs that
/// don't are drawn with short lines instead.
fn stays_true(arc: &Curve, unit: impl Fn(P2) -> (i64, i64)) -> bool {
    let Curve::Arc { c, r, .. } = *arc else { return false };
    let exact = |p: P2| {
        let ((x, y), (cx, cy)) = (unit(p), unit(c));
        ((x - cx) as f64 / UNITS).hypot((y - cy) as f64 / UNITS)
    };
    (exact(arc.start()) - r).abs() < 0.012 && (exact(arc.end()) - r).abs() < 0.012
}

struct Plotter {
    at: P2,
    down: bool,
    relative: bool,
    style: StyleId,
    /// From the numbers in the file to plotter units.
    scale: Xf,
    corners: [P2; 2],
    sink: Sink,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let mut p = Plotter {
        at: pt(0.0, 0.0),
        down: false,
        relative: false,
        style: CUTTING,
        scale: Xf::ID,
        corners: [pt(0.0, 0.0), pt(10160.0, 7620.0)],
        sink: Sink::default(),
    };
    let commands = commands(data);
    if !commands.iter().any(|c| matches!(&c.0, b"PU" | b"PD" | b"PA" | b"PR" | b"PE" | b"AA")) {
        return Err("This isn't a readable HPGL file: it has no pen movements".into());
    }
    for (name, args) in &commands {
        p.run(name, args);
        if p.sink.full {
            break;
        }
    }
    let k = scale.unwrap_or(1.0 / UNITS);
    p.sink.finish(&Xf::scale(k, k))
}

/// Splits the file into two-letter commands with their raw arguments.
fn commands(data: &[u8]) -> Vec<([u8; 2], &[u8])> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut label_end = 3u8;
    while i + 1 < data.len() {
        // Printer language in front of the drawing: ESC, a letter pair, numbers, then a capital letter.
        if data[i] == 27 {
            i += 1;
            while i < data.len() && !data[i].is_ascii_uppercase() && data[i] != b'@' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !data[i].is_ascii_alphabetic() || !data[i + 1].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let name = [data[i].to_ascii_uppercase(), data[i + 1].to_ascii_uppercase()];
        i += 2;
        let start = i;
        match &name {
            b"LB" => {
                while i < data.len() && data[i] != label_end {
                    i += 1;
                }
            }
            b"DT" => {
                if let Some(c) = data.get(i).filter(|c| **c != b';') {
                    label_end = *c;
                    i += 1;
                }
            }
            b"PE" => {
                while i < data.len() && data[i] != b';' {
                    i += 1;
                }
            }
            _ => {
                while i < data.len() && !data[i].is_ascii_alphabetic() && data[i] != b';' && data[i] != 27 {
                    i += 1;
                }
            }
        }
        out.push((name, &data[start..i]));
    }
    out
}

/// A minus sign can stand between two numbers without a comma.
fn numbers(args: &[u8]) -> Vec<f64> {
    let mut parts = vec![String::new()];
    for c in args {
        if matches!(c, b'-' | b'+') || !(c.is_ascii_digit() || *c == b'.') {
            parts.push(String::new());
        }
        if let (Some(p), b'0'..=b'9' | b'.' | b'-') = (parts.last_mut(), c) {
            p.push(*c as char);
        }
    }
    parts.iter().filter_map(|p| p.parse().ok()).collect()
}

impl Plotter {
    fn run(&mut self, name: &[u8; 2], args: &[u8]) {
        let v = numbers(args);
        let pairs: Vec<P2> = v.as_chunks::<2>().0.iter().map(|c| pt(c[0], c[1])).collect();
        match name {
            b"IN" | b"DF" => {
                (self.relative, self.scale) = (false, Xf::ID);
                if name == b"IN" {
                    (self.at, self.down) = (pt(0.0, 0.0), false);
                }
            }
            b"PU" | b"PD" => {
                self.down = name == b"PD";
                self.go(&pairs);
            }
            b"PA" | b"PR" => {
                self.relative = name == b"PR";
                self.go(&pairs);
            }
            b"SP" => {
                let n = v.first().map_or(0, |n| *n as u32);
                self.style = PENS.iter().find(|p| p.1 == n).map_or(if n == 0 { self.style } else { PLOTTING }, |p| p.0);
            }
            b"IP" => {
                if let [a, b] = pairs[..] {
                    self.corners = [a, b];
                }
            }
            b"SC" => self.user_scale(&v),
            b"AA" | b"AR" if v.len() >= 3 => {
                let c = if name == b"AA" { pairs[0] } else { self.at + pairs[0] };
                let from = self.at - c;
                self.arc(Curve::Arc { c, r: from.len(), start: from.angle(), sweep: v[2].clamp(-360.0, 360.0).to_radians() });
            }
            b"AT" | b"RT" if pairs.len() >= 2 => {
                let base = if name == b"AT" { pt(0.0, 0.0) } else { self.at };
                let (m, e) = (base + pairs[0], base + pairs[1]);
                self.arc(arc_from_three_points(self.at, m, e).unwrap_or(Curve::line(self.at, e)));
            }
            b"BZ" | b"BR" => {
                for q in pairs.as_chunks::<3>().0 {
                    let base = if name == b"BZ" { pt(0.0, 0.0) } else { self.at };
                    self.arc(Curve::Bezier { p: [self.at, base + q[0], base + q[1], base + q[2]] });
                }
            }
            b"CI" if !v.is_empty() => self.draw(Curve::circle(self.at, v[0].abs())),
            b"EA" | b"ER" if !pairs.is_empty() => {
                let (a, b) = (self.at, if name == b"EA" { pairs[0] } else { self.at + pairs[0] });
                let p = [a, pt(b.x, a.y), b, pt(a.x, b.y)];
                (0..4).for_each(|i| self.draw(Curve::line(p[i], p[(i + 1) % 4])));
            }
            b"PE" => self.encoded(args),
            b"LB" => self.sink.skip("text"),
            b"RA" | b"RR" | b"FP" | b"WG" => self.sink.skip("filled area"),
            _ => {}
        }
    }

    fn draw(&mut self, c: Curve) {
        for c in c.transform_any(&self.scale) {
            self.sink.styled(self.style, Geom::Curve(c));
        }
    }
    fn arc(&mut self, c: Curve) {
        if self.down {
            self.draw(c);
        }
        self.at = c.end();
    }
    fn go(&mut self, points: &[P2]) {
        for p in points {
            let to = if self.relative { self.at + *p } else { *p };
            if self.down && !to.near(self.at, 1e-9) {
                self.draw(Curve::line(self.at, to));
            }
            self.at = to;
        }
    }

    /// User numbers are spread over the box between the two corner points.
    fn user_scale(&mut self, v: &[f64]) {
        let back = self.scale.apply(self.at);
        self.scale = Xf::ID;
        if let [x0, x1, y0, y1, ..] = *v {
            let [a, b] = self.corners;
            let (kx, ky) = ((b.x - a.x) / (x1 - x0), (b.y - a.y) / (y1 - y0));
            if kx.is_finite() && ky.is_finite() && kx * ky != 0.0 {
                self.scale = Xf { a: kx, b: 0.0, c: 0.0, d: ky, e: a.x - x0 * kx, f: a.y - y0 * ky };
            }
        }
        self.at = self.scale.inverse().apply(back);
    }

    /// Packed movements, as printer drivers write them: numbers in base 64 with their sign in the lowest bit.
    fn encoded(&mut self, args: &[u8]) {
        let (mut value, mut shift, mut fraction, mut base) = (0i64, 0u32, 0i64, 64i64);
        let (mut up, mut absolute) = (false, false);
        // What the number being read is for: a coordinate, a pen or the count of fraction bits.
        let mut want = b'n';
        let mut x: Option<f64> = None;
        let mut factor = 1i64;
        for &c in args {
            match c {
                b'7' => (base, factor) = (32, 1),
                b':' | b'>' => (want, value, factor) = (c, 0, 1),
                b'<' => up = true,
                b'=' => absolute = true,
                33..=126 | 161..=254 => {
                    let low = i64::from(c & 127) - 63;
                    // The last digit of a number comes from a higher range of letters.
                    let (digit, last) = match (base, c) {
                        (64, 63..=126) => (low, false),
                        (64, 191..=254) => (low, true),
                        (32, 63..=94) => (low, false),
                        (32, 95..=126) => (low - 32, true),
                        _ => continue,
                    };
                    value = value.saturating_add(digit.saturating_mul(factor));
                    factor = factor.saturating_mul(base);
                    shift += 1;
                    if !last && shift < 12 {
                        continue;
                    }
                    let n = if value & 1 == 1 { -(value >> 1) } else { value >> 1 };
                    (value, factor, shift) = (0, 1, 0);
                    match want {
                        b':' => self.run(b"SP", n.to_string().as_bytes()),
                        b'>' => fraction = n.clamp(-20, 20),
                        _ => {
                            let v = n as f64 * 0.5f64.powi(fraction as i32);
                            let Some(px) = x.take() else {
                                x = Some(v);
                                continue;
                            };
                            let to = if absolute { pt(px, v) } else { self.at + pt(px, v) };
                            if !up {
                                self.draw(Curve::line(self.at, to));
                            }
                            self.at = to;
                            (up, absolute) = (false, false);
                        }
                    }
                    want = b'n';
                }
                _ => {}
            }
        }
        // The pen is down after this command.
        self.down = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_without_commas() {
        assert_eq!(numbers(b"10-20 30,+4.5"), [10.0, -20.0, 30.0, 4.5]);
        assert_eq!(numbers("é1,x".as_bytes()), [1.0]);
    }
}
