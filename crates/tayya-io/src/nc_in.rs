//! Reads machine files with G-code, so that a job can be checked or drawn again.

use crate::guess::{from_name, Look};
use crate::sink::Sink;
use crate::Imported;
use tayya_geom::{pt, Curve, Xf, P2};
use tayya_model::StyleId;

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let text = String::from_utf8_lossy(data);
    let mut sink = Sink::default();
    let (mut at, mut unit, mut absolute) = (pt(0.0, 0.0), 1.0, true);
    // 0 moves, 1 cuts straight, 2 and 3 cut arcs.
    let mut motion = 0;
    let mut style: Option<StyleId> = None;
    let mut known = false;
    for line in text.lines() {
        // Remarks name the tool in many files.
        for remark in line.split('(').skip(1).filter_map(|r| r.split(')').next()).chain(line.split(';').skip(1)) {
            style = from_name(remark).or(style);
        }
        let mut code = String::new();
        let mut inside = false;
        for c in line.split(';').next().unwrap_or("").chars() {
            match c {
                '(' => inside = true,
                ')' => inside = false,
                _ if !inside && !c.is_whitespace() => code.push(c.to_ascii_uppercase()),
                _ => {}
            }
        }
        let words = split(&code);
        let get = |l: char| words.iter().find(|w| w.0 == l).map(|w| w.1);
        for w in words.iter().filter(|w| w.0 == 'G') {
            known = true;
            match w.1 as i32 {
                n @ 0..=3 => motion = n,
                20 => unit = 25.4,
                21 => unit = 1.0,
                90 if w.1 == 90.0 => absolute = true,
                91 if w.1 == 91.0 => absolute = false,
                _ => {}
            }
        }
        if get('X').is_none() && get('Y').is_none() && !(motion > 1 && get('I').or(get('J')).is_some()) {
            continue;
        }
        let axis = |v: Option<f64>, now: f64| v.map_or(now, |v| if absolute { v * unit } else { now + v * unit });
        let to = pt(axis(get('X'), at.x), axis(get('Y'), at.y));
        let ccw = motion == 3;
        let curve = match motion {
            0 => None,
            1 => Some(Curve::line(at, to)),
            _ => arc(at, to, ccw, get('I').map(|v| v * unit), get('J').map(|v| v * unit), get('R').map(|v| v * unit)),
        };
        if let Some(c) = curve {
            match style {
                Some(s) => sink.styled(s, tayya_model::Geom::Curve(c)),
                None => sink.curve(&Look::default(), c),
            }
        }
        at = to;
    }
    if !known {
        return Err("There is no G-code in this file".into());
    }
    let k = scale.unwrap_or(1.0);
    sink.finish(&Xf::scale(k, k))
}

fn arc(a: P2, b: P2, ccw: bool, i: Option<f64>, j: Option<f64>, r: Option<f64>) -> Option<Curve> {
    if let Some(r) = r {
        let half = a.dist(b) / 2.0;
        if half < 1e-9 {
            return None;
        }
        // The middle lies beside the line between the ends. A radius below nothing asks for the long way round.
        let away = (r * r - half * half).max(0.0).sqrt() * if ccw == (r > 0.0) { 1.0 } else { -1.0 };
        let u = (b - a).unit();
        return Some(Curve::arc_center(a.lerp(b, 0.5) + pt(-u.y, u.x) * away, a, b, ccw));
    }
    let c = a + pt(i.unwrap_or(0.0), j.unwrap_or(0.0));
    if a.near(b, 1e-6) {
        let start = (a - c).y.atan2((a - c).x);
        return Some(Curve::Arc { c, r: a.dist(c), start, sweep: if ccw { std::f64::consts::TAU } else { -std::f64::consts::TAU } });
    }
    Some(Curve::arc_center(c, a, b, ccw))
}

/// Letters with the number behind each.
fn split(code: &str) -> Vec<(char, f64)> {
    let mut out = Vec::new();
    let mut rest = code;
    while let Some(l) = rest.chars().next() {
        rest = &rest[l.len_utf8()..];
        let n = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(rest.len());
        if let Ok(v) = rest[..n].parse() {
            out.push((l, v));
        }
        rest = &rest[n..];
    }
    out
}
