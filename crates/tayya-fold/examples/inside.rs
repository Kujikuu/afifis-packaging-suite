//! Measures the room inside folded boxes and lists those that are smaller or bigger than their sizes say:
//! `cargo run --release -p tayya-fold --example inside -- [filter] [board thickness]`
use std::collections::BTreeSet;
use tayya_fold::{
    math::{v3, V3},
    mesh::{build, Mesh, Setup},
    *,
};
use tayya_library::*;
use tayya_model::{project::DefCache, Material};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let only = a.get(1).cloned().unwrap_or_default();
    let thick: Option<f64> = a.get(2).and_then(|t| t.parse().ok());
    let (mut seen, mut off) = (0, 0);
    for d in designs().iter().filter(|d| d.code.starts_with(&only) && d.pieces == 1) {
        let mut m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
        if let (Some(t), true) = (thick, m.is_corrugated()) {
            m = Material { thickness: t, real_thickness: t, ..m };
        }
        let t = m.real_thickness;
        let (p, id) = open_design(d, m);
        let ev = p.evaluate(id, &mut DefCache::default());
        let mut s = Structure::build(&p, &ev.objects, t);
        s.describe(&ev);
        let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
        let mesh = build(&s, &Setup::new(&s, None), &state_at(&phases, total_time(&phases)), t, &BTreeSet::new());
        let main: Vec<(String, f64)> = p
            .params
            .rows
            .iter()
            .zip(&ev.rows)
            .filter(|(r, _)| r.group == "Main" && ["L", "A", "B", "W", "H"].contains(&r.name.as_str()))
            .filter_map(|(r, v)| Some((r.name.clone(), *v.as_ref().ok()?)))
            .collect();
        if main.len() != 3 {
            continue;
        }
        let Some(room) = room(&mesh) else { continue };
        seen += 1;
        // Each side belongs to the size that is nearest to it, all three together.
        let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
        let far = |o: &[usize; 3]| (0..3).filter(|&i| room[i].is_finite()).map(|i| (room[i] - main[o[i]].1).abs()).sum::<f64>();
        let best = orders.iter().min_by(|x, y| far(x).total_cmp(&far(y))).unwrap();
        let list: Vec<String> = (0..3)
            .filter(|&i| room[i].is_finite())
            .filter_map(|i| {
                let (n, want) = &main[best[i]];
                let by = room[i] - want;
                (by < -0.15 || by > 1.6 * t + 0.6).then(|| format!("{n} {want} is {:.1} ({by:+.1})", room[i]))
            })
            .collect();
        if !list.is_empty() {
            off += 1;
            println!("{} {}: {}", d.code, d.title, list.join(", "));
        }
    }
    println!("{seen} boxes, {off} are off");
}

/// Width, depth and height of the empty space around a point near the middle. Infinite where it is open.
fn room(m: &Mesh) -> Option<[f64; 3]> {
    let size = m.max - m.min;
    let mut out = [f64::INFINITY; 3];
    // A few points, because flaps can meet right in the middle.
    for (u, v, w) in [(0.46, 0.44, 0.47), (0.55, 0.42, 0.52), (0.42, 0.57, 0.45)] {
        let o = v3(m.min.x + size.x * u, m.min.y + size.y * v, m.min.z + size.z * w);
        for (axis, d) in [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)].into_iter().enumerate() {
            let hit = |d: V3| m.tris.iter().filter_map(|t| ray(o, d, &t.p)).fold(f64::INFINITY, f64::min);
            out[axis] = f64::min(out[axis], hit(d) + hit(v3(-d.x, -d.y, -d.z)));
        }
    }
    out.iter().any(|x| x.is_finite()).then_some(out)
}

fn ray(o: V3, d: V3, p: &[V3; 3]) -> Option<f64> {
    let (e, f) = (p[1] - p[0], p[2] - p[0]);
    let h = d.cross(f);
    let k = e.dot(h);
    if k.abs() < 1e-12 {
        return None;
    }
    let s = o - p[0];
    let u = s.dot(h) / k;
    let q = s.cross(e);
    let v = d.dot(q) / k;
    let t = f.dot(q) / k;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 1e-9).then_some(t)
}
