//! Folds designs and lists panels that go through each other or share the same place:
//! `cargo run --example clash -- [filter] [resize]`. With `resize`, every main size is also made
//! smaller and bigger. Tabs in slits don't count, because they cross close to a cut line.
use std::collections::BTreeSet;
use tayya_fold::{
    math::{v3, V3},
    mesh::{build, Mesh, Setup},
    *,
};
use tayya_geom::{pt, Curve, P2};
use tayya_library::*;
use tayya_model::{
    project::{outline, DefCache},
    Material, Process, Project,
};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let only = a.get(1).cloned().unwrap_or_default();
    let resize = a.get(2).is_some_and(|x| x == "resize");
    for d in designs().iter().filter(|d| matches(&d.code, &only)) {
        let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
        let (p, id) = open_design(d, m.clone());
        for l in check(&p, id, m.real_thickness, d.pieces) {
            println!("{}: {l}", d.code);
        }
        if !resize {
            continue;
        }
        if d.board == Board::Corrugated {
            // The usual boards are thicker than the one that the pictures show.
            let thick = Material { real_thickness: 3.0, thickness: 3.0, ..m.clone() };
            let (p, id) = open_design(d, thick);
            for l in check(&p, id, 3.0, d.pieces) {
                println!("{} at 3 mm: {l}", d.code);
            }
        }
        for (i, r) in p.params.rows.iter().enumerate().filter(|(_, r)| r.group == "Main" && !matches!(r.name.as_str(), "N" | "NC" | "NR")) {
            let Ok(v) = r.expr.parse::<f64>() else { continue };
            for k in [0.7, 1.6] {
                let mut q = p.clone();
                q.params.rows[i].expr = (v * k).to_string();
                for l in check(&q, id, m.real_thickness, d.pieces) {
                    println!("{} {} x{k}: {l}", d.code, r.name);
                }
            }
        }
    }
}

fn check(p: &Project, id: tayya_model::DrawingId, t: f64, pieces: usize) -> Vec<String> {
    let ev = p.evaluate(id, &mut DefCache::default());
    let mut out: Vec<String> = ev.problems.clone();
    let n = outline(p, &ev.objects).len();
    if n != pieces {
        out.push(format!("{n} pieces instead of {pieces}"));
    }
    let mut s = Structure::build(p, &ev.objects, t);
    s.describe(&ev);
    out.extend(s.problems.clone());
    let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
    let mesh = build(&s, &Setup::new(&s, None), &state_at(&phases, total_time(&phases)), t, &BTreeSet::new());
    let cuts: Vec<(P2, P2)> = ev
        .objects
        .iter()
        .filter(|o| p.style(o.style).process == Process::Cut)
        .filter_map(|o| o.as_curve())
        .flat_map(|c| c.flatten(0.2).windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>())
        .collect();
    out.extend(crossing(p, &ev.objects));
    let joined: BTreeSet<(usize, usize)> = s.hinges.iter().map(|h| (h.a.min(h.b), h.a.max(h.b))).collect();
    let mut list: Vec<(f64, String)> = Vec::new();
    for i in 0..s.panels.len() {
        for j in i + 1..s.panels.len() {
            if joined.contains(&(i, j)) || mesh.places[i].bend.is_some() || mesh.places[j].bend.is_some() {
                continue;
            }
            if let Some((depth, kind)) = meet(&s, &mesh, i, j, t, &cuts) {
                list.push((depth, format!("{kind} {:.1}: {} / {}", depth, s.panels[i].name, s.panels[j].name)));
            }
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.extend(list.into_iter().take(6).map(|l| l.1));
    out
}

/// Cut lines that run across other lines: flaps that lie on each other on the sheet.
fn crossing(p: &Project, objects: &[tayya_model::Object]) -> Option<String> {
    let lines: Vec<(P2, P2, bool)> = objects
        .iter()
        .filter(|o| p.style(o.style).process == Process::Cut || p.style(o.style).process.is_fold())
        .filter_map(|o| Some((o.as_curve()?, p.style(o.style).process == Process::Cut)))
        .flat_map(|(c, cut)| c.flatten(0.1).windows(2).map(|w| (w[0], w[1], cut)).collect::<Vec<_>>())
        .collect();
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            if !(a.2 || b.2) || a.0.x.max(a.1.x) < b.0.x.min(b.1.x) || b.0.x.max(b.1.x) < a.0.x.min(a.1.x) {
                continue;
            }
            // Distances of the ends of each line to the other one.
            let side = |l: &(P2, P2, bool), q: P2| (l.1 - l.0).unit().cross(q - l.0);
            let across = |l: &(P2, P2, bool), m: &(P2, P2, bool)| side(l, m.0).min(side(l, m.1)) < -0.3 && side(l, m.0).max(side(l, m.1)) > 0.3;
            if across(a, b) && across(b, a) {
                return Some(format!("lines cross at {:.0} {:.0}", a.0.lerp(a.1, 0.5).x, a.0.lerp(a.1, 0.5).y));
            }
        }
    }
    None
}

/// How far a point is from every border and cut of a panel, or nothing when it is outside.
fn inside(s: &Structure, i: usize, q: P2, cuts: &[(P2, P2)]) -> Option<f64> {
    let p = &s.panels[i];
    if !p.region.contains(q) {
        return None;
    }
    let lines = p.border.iter().map(|b| (b.0, b.1)).chain(cuts.iter().copied());
    Some(lines.map(|(a, b)| if a.near(b, 1e-9) { a.dist(q) } else { Curve::line(a, b).nearest(q).1 }).fold(f64::INFINITY, f64::min))
}

fn meet(s: &Structure, m: &Mesh, i: usize, j: usize, t: f64, cuts: &[(P2, P2)]) -> Option<(f64, &'static str)> {
    let mid = -t / 2.0;
    let world = |k: usize| -> Vec<V3> { s.panels[k].region.outer.iter().map(|q| m.places[k].at(*q, mid)).collect() };
    let (a, b) = (world(i), world(j));
    let range = |v: &[V3], f: fn(&V3) -> f64| v.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |r, x| (r.0.min(x), r.1.max(x)));
    for f in [(|v: &V3| v.x) as fn(&V3) -> f64, |v| v.y, |v| v.z] {
        let (p, q) = (range(&a, f), range(&b, f));
        if p.0 > q.1 + 0.01 || q.0 > p.1 + 0.01 {
            return None;
        }
    }
    let (pa, pb) = (m.places[i].pose, m.places[j].pose);
    let local = |pose: &tayya_fold::math::Pose, w: V3| {
        let v = w - pose.o;
        pt(v.dot(pose.x), v.dot(pose.y))
    };
    let depth = |w: V3| Some(inside(s, i, local(&pa, w), cuts)?.min(inside(s, j, local(&pb, w), cuts)?));
    let (na, nb) = (pa.z, pb.z);
    let dir = na.cross(nb);
    if dir.len() > 0.03 {
        let u = dir.unit();
        // A point on both planes.
        let (da, db) = (na.dot(a[0]), nb.dot(b[0]));
        let c = na.dot(nb);
        let k = 1.0 - c * c;
        let o = na * ((da - c * db) / k) + nb * ((db - c * da) / k);
        let r = range(&a.iter().map(|w| v3((*w - o).dot(u), 0.0, 0.0)).collect::<Vec<_>>(), |v| v.x);
        let q = range(&b.iter().map(|w| v3((*w - o).dot(u), 0.0, 0.0)).collect::<Vec<_>>(), |v| v.x);
        let (lo, hi) = (r.0.max(q.0), r.1.min(q.1));
        if hi <= lo {
            return None;
        }
        let n = ((hi - lo) / 1.5).ceil().clamp(4.0, 200.0) as usize;
        let best = (0..=n).filter_map(|x| depth(o + u * (lo + (hi - lo) * x as f64 / n as f64))).fold(0.0, f64::max);
        return (best > 1.7 * t + 1.0).then_some((best, "through"));
    }
    if (na.dot(a[0]) - na.dot(b[0])).abs() > 0.4 * t {
        return None;
    }
    let bb = tayya_geom::BBox::of(s.panels[i].region.outer.iter().copied());
    let n = 24;
    let best = (0..n * n)
        .filter_map(|k| {
            let q = pt(bb.min.x + bb.w() * ((k % n) as f64 + 0.5) / n as f64, bb.min.y + bb.h() * ((k / n) as f64 + 0.5) / n as f64);
            depth(m.places[i].at(q, mid))
        })
        .fold(0.0, f64::max);
    (best > 1.7 * t + 1.0).then_some((best, "same place"))
}

/// `^` in front means that the code starts with the rest. Commas part several.
fn matches(code: &str, only: &str) -> bool {
    only.split(',').any(|o| o.strip_prefix('^').map_or(code.contains(o), |s| code.starts_with(s)))
}
