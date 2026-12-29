//! Folds boxes and checks that goods of the size that was asked for go in, and that lids go over their boxes.

use std::collections::BTreeSet;
use tayya_fold::{
    math::{v3, V3},
    mesh::{build, Mesh, Setup, Tri},
    *,
};
use tayya_library::*;
use tayya_model::{project::DefCache, Material};

struct Folded {
    s: Structure,
    mesh: Mesh,
    /// The main sizes, by name.
    sizes: Vec<(String, f64)>,
}

fn fold(d: &Design, t: f64) -> Folded {
    let board = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
    let (p, id) = open_design(d, Material { thickness: t, real_thickness: t, ..board });
    let ev = p.evaluate(id, &mut DefCache::default());
    let mut s = Structure::build(&p, &ev.objects, t);
    s.describe(&ev);
    let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
    let mesh = build(&s, &Setup::new(&s, None), &state_at(&phases, total_time(&phases)), t, &BTreeSet::new());
    let main = p.params.rows.iter().zip(&ev.rows).filter(|(r, _)| r.group == "Main");
    let sizes = main.filter_map(|(r, v)| Some((r.name.clone(), *v.as_ref().ok()?))).collect();
    Folded { s, mesh, sizes }
}

impl Folded {
    fn tris(&self, piece: usize) -> impl Iterator<Item = &Tri> {
        self.mesh.tris.iter().filter(move |t| self.s.panels.get(t.panel).is_some_and(|p| p.piece == piece))
    }

    fn outside(&self, piece: usize) -> (V3, V3) {
        self.tris(piece).flat_map(|t| t.p).fold((v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9)), |r, p| {
            (v3(r.0.x.min(p.x), r.0.y.min(p.y), r.0.z.min(p.z)), v3(r.1.x.max(p.x), r.1.y.max(p.y), r.1.z.max(p.z)))
        })
    }

    /// Length and width of the free space, half way up the walls.
    ///
    /// The picture shows the board outside its creases. A real fold goes around the middle of the board, so
    /// a real plain wall stands half a board farther in, and the inner one of two walls half a board farther out.
    fn room(&self, piece: usize, t: f64) -> [f64; 2] {
        let (lo, hi) = self.outside(piece);
        let o = v3(lo.x + (hi.x - lo.x) * 0.47, lo.y + (hi.y - lo.y) * 0.46, lo.z + (hi.z - lo.z) * 0.45);
        let hit = |d: V3| {
            let near = self.tris(piece).filter_map(|r| Some((ray(o, d, &r.p)?, r.panel))).min_by(|a, b| a.0.total_cmp(&b.0));
            near.map_or(f64::INFINITY, |(far, panel)| far + if self.s.panels[panel].name.starts_with("Inner") { t / 2.0 } else { -t / 2.0 })
        };
        [hit(v3(1.0, 0.0, 0.0)) + hit(v3(-1.0, 0.0, 0.0)), hit(v3(0.0, 1.0, 0.0)) + hit(v3(0.0, -1.0, 0.0))]
    }
}

/// How far away a ray meets a triangle.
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

#[test]
fn goods_fit_into_trays_and_mailers() {
    let mut wrong = vec![];
    let mut seen = 0;
    let trays = |d: &&Design| d.pieces == 1 && (d.code.starts_with("FEFCO 04") || d.code.starts_with("FEFCO 07") || d.code.starts_with("CR 1"));
    // Cells and posts divide the room, and hollow ends are measured with what they hold.
    let parted = ["FEFCO 0715", "FEFCO 0716", "FEFCO 0446", "FEFCO 0402", "FEFCO 0443", "FEFCO 0460"];
    for d in designs().iter().filter(trays).filter(|d| !parted.contains(&d.code.as_str())) {
        for t in [1.6, 4.0] {
            let f = fold(d, t);
            let size = |n: &str| f.sizes.iter().find(|s| s.0 == n).map(|s| s.1);
            let (Some(l), Some(b)) = (size("L"), size("B")) else { continue };
            let room = f.room(0, t);
            if room.iter().any(|r| !r.is_finite()) {
                continue;
            }
            // A box can stand either way round.
            let short = |a: f64, b: f64| (room[0] - a).min(room[1] - b);
            let free = short(l, b).max(short(b, l));
            seen += 1;
            if free < -0.1 {
                wrong.push(format!("{} {} at {t} mm: {l} x {b} doesn't go into {:.1} x {:.1}", d.code, d.title, room[0], room[1]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {seen}\n{}", wrong.len(), wrong.join("\n"));
    assert!(seen > 100, "only {seen}");
}

#[test]
fn lids_go_over_their_boxes() {
    let mut wrong = vec![];
    let mut seen = 0;
    // The drawer goes into its sleeve from the side.
    for d in designs().iter().filter(|d| {
        d.pieces == 2 && !d.title.contains("in a sleeve") && (d.code.starts_with("FEFCO 03") || d.code.starts_with("TR 2") || d.code.starts_with("CR 3"))
    }) {
        let thick: &[f64] = if d.board == Board::Corrugated { &[1.6, 4.0, 7.0] } else { &[0.4] };
        for &t in thick {
            let f = fold(d, t);
            let wide = |k: usize| {
                let (lo, hi) = f.outside(k);
                [hi.x - lo.x, hi.y - lo.y]
            };
            let (lid, base) = if wide(0)[0] > wide(1)[0] { (0, 1) } else { (1, 0) };
            let room = f.room(lid, t);
            seen += 1;
            // Outside, too, the picture is half a board too wide on each side.
            let free = [room[0] - wide(base)[0] + t, room[1] - wide(base)[1] + t];
            if free.iter().any(|x| *x < 0.2 && x.is_finite()) {
                wrong.push(format!("{} {} at {t} mm: {:+.1} {:+.1}", d.code, d.title, free[0], free[1]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {seen}\n{}", wrong.len(), wrong.join("\n"));
    assert!(seen > 40, "only {seen}");
}
