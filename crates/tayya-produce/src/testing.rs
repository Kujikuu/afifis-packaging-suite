//! Real boxes from the library, for the tests of every module.

use crate::blank::{blank, Blank};
use tayya_geom::poly::{overlaps, Poly};
use tayya_geom::{pt, Curve};
use tayya_library::{designs, materials, open_design, Board};
use tayya_model::{project::DefCache, style, Object, Placed, Project, Sheet};

/// A library design by its code, already worked out.
pub fn design(code: &str) -> (Project, Blank) {
    let d = designs().iter().find(|d| d.code == code).unwrap_or_else(|| panic!("no design {code}"));
    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
    let (p, id) = open_design(d, m);
    let ev = p.evaluate(id, &mut DefCache::default());
    let b = blank(&p, id, &ev.objects, &ev.panels);
    (p, b)
}

/// A plain cut shape.
pub fn cut_shape(id: u32, corners: &[(f64, f64)]) -> Blank {
    let n = corners.len();
    let at = |i: usize| pt(corners[i % n].0, corners[i % n].1);
    let lines: Vec<Object> = (0..n).map(|i| Object::curve(style::CUTTING, Curve::line(at(i), at(i + 1)))).collect();
    blank(&Project::default(), id, &lines, &[])
}

pub fn sheet(w: f64, h: f64, margin: f64) -> Sheet {
    Sheet { name: format!("{w} x {h}"), w, h, margins: [margin; 4], roll: None }
}

/// The outlines of everything on the sheet.
pub fn shapes(placed: &[Placed], blanks: &[Blank]) -> Vec<Vec<Poly>> {
    let find = |p: &Placed| blanks.iter().find(|b| b.id == p.source).unwrap();
    placed.iter().map(|p| find(p).outlines.iter().map(|o| crate::shape::move_poly(o, &p.place)).collect()).collect()
}

/// Stops the test when two boxes share any board or one leaves the sheet's inner area.
pub fn assert_clean(placed: &[Placed], blanks: &[Blank], sheet: &Sheet, what: &str) {
    let all = shapes(placed, blanks);
    for (i, a) in all.iter().enumerate() {
        for q in a.iter().flatten() {
            let (x, y) = (q.x - sheet.margins[1], q.y - sheet.margins[0]);
            assert!(x > -1e-3 && y > -1e-3 && x < sheet.inner_w() + 1e-3 && y < sheet.inner_h() + 1e-3, "{what}: box {i} is outside at {q:?}");
        }
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            for (p, q) in a.iter().flat_map(|p| b.iter().map(move |q| (p, q))) {
                let solid = |p: &Poly| [crate::shape::solid(p.clone())];
                let shared: f64 = tayya_geom::poly::intersection(&solid(p), &solid(q)).iter().map(|r| r.area()).sum();
                assert!(!overlaps(p, q), "{what}: boxes {i} and {j} share {shared} mm2 {:?} {:?}", placed[i], placed[j]);
            }
        }
    }
}

/// Smallest distance between any two boxes.
pub fn closest(placed: &[Placed], blanks: &[Blank]) -> f64 {
    let all = shapes(placed, blanks);
    let mut best = f64::INFINITY;
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let near = crate::shape::shape_box(a).grow(30.0).touches(&crate::shape::shape_box(b));
            for (p, q) in a.iter().flat_map(|p| b.iter().map(move |q| (p, q))).filter(|_| near) {
                best = best.min(corner_distance(p, q)).min(corner_distance(q, p));
            }
        }
    }
    best
}

fn corner_distance(corners: &Poly, sides: &Poly) -> f64 {
    let n = sides.len();
    let to_sides = |q| (0..n).map(|i| Curve::line(sides[i], sides[(i + 1) % n]).nearest(q).1).fold(f64::INFINITY, f64::min);
    corners.iter().map(|q| to_sides(*q)).fold(f64::INFINITY, f64::min)
}

/// Every library design goes through the whole chain, and odd input doesn't stop the program.
mod whole_chain {
    use super::*;
    use crate::*;
    use rayon::prelude::*;
    use std::sync::atomic::AtomicBool;
    use tayya_model::{Cam, Counterplate, Layout, Material, Method, NcFormat, StrippingDie};

    const PLATE: Counterplate = Counterplate { source: 1, thickness: 0.5, channel_width: 0.0, edge_distance: 1.5, chamfer: 0.3 };
    const STRIP: StrippingDie = StrippingDie { source: 1, male_offset: 1.0, female_offset: 0.5 };

    #[test]
    fn every_design_can_be_produced() {
        let sheets = tayya_library::sheets();
        // Collects what is wrong with every design before it fails.
        let wrong: Vec<&str> = designs().par_iter().filter(|d| std::panic::catch_unwind(|| one_design(d, &sheets)).is_err()).map(|d| d.code.as_str()).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    fn one_design(d: &tayya_library::Design, sheets: &[Sheet]) {
        let time = std::time::Instant::now();
        println!("start {}", d.code);
        let (p, b) = design(&d.code);
        let (carton, corrugated) = (4, 9);
        let mut sheet = sheets[if d.board == Board::Carton { carton } else { corrugated }].clone();
        if b.bbox.w().max(b.bbox.h()) + 50.0 > sheet.w.min(sheet.h) {
            // Displays need a sheet of their own.
            (sheet.w, sheet.h) = (sheet.w.max(b.bbox.w() + 60.0), sheet.h.max(b.bbox.h() + 60.0));
        }
        let sheet = &sheet;
        let Some(c) = automatic(&b, std::slice::from_ref(sheet), (5.0, 5.0), true).into_iter().next() else { panic!("{} fits nowhere", d.code) };
        assert_clean(&c.placed, std::slice::from_ref(&b), sheet, &d.code);
        println!("{:<14} {:>8} {:>3} ups, waste {:>4.1}%, {:?} turned {}", d.code, sheet.name, c.ups, c.waste * 100.0, c.pattern, c.turned);
        let l = Layout { sheet: c.sheet, gap_x: 5.0, gap_y: 5.0, method: Method::Manual, source: 1, placed: c.placed, run: 500, marks: false };
        let s = stats(&l, std::slice::from_ref(&b));
        assert!((s.waste - c.waste).abs() < 1e-9 && (s.cut_len - s.ups as f64 * b.cut_len).abs() < 1.0, "{}", d.code);
        let lines = layout_objects(&l, std::slice::from_ref(&b)).0;

        let found = parts(&p, &lines);
        assert_eq!(found.boxes.len(), s.ups * d.pieces, "{}", d.code);
        let mut die = tayya_library::dieboard_defaults(1);
        (die.board.w, die.board.h) = (sheet.w + 100.0, sheet.h + 100.0);
        let w = dieboard(&p, &die, &lines);
        assert!(w.problems.is_empty(), "{}: {:?}", d.code, w.problems);
        let steel: f64 = w.rules.iter().filter(|r| r.style != style::STRIPPING).map(|r| r.len).sum();
        assert!((steel - s.ups as f64 * (b.cut_len + b.crease_len + b.perf_len)).abs() < 0.001 * steel, "{}", d.code);
        let plate = counterplate(&p, &PLATE, &Material::default(), &lines);
        let one = counterplate(&p, &PLATE, &Material::default(), &b.objects);
        assert_eq!(plate.channels, one.channels * s.ups, "{}", d.code);
        stripping(&p, &STRIP, &lines);
        let cam = Cam { source: 1, tools: default_tools(&p), format: NcFormat::GCode, repeat: 1, origin: pt(0.0, 0.0) };
        let w = plan(&p, &cam, &b.objects);
        assert!(w.travel < w.cut_len, "{}", d.code);
        assert!(!gcode(&w, &cam).contains("NaN") && !hpgl(&w, &cam).contains("NaN"));
        if time.elapsed().as_secs() > 3 {
            println!("slow {} {:?}", d.code, time.elapsed());
        }
    }

    #[test]
    fn nothing_and_nonsense_give_empty_answers() {
        let p = Project::default();
        let b = blank(&p, 1, &[], &[]);
        assert_eq!((b.outlines.len(), b.area), (0, 0.0));
        let s = sheet(100.0, 100.0, 60.0);
        assert!(automatic(&b, &[Sheet::default(), s.clone()], (0.0, 0.0), true).is_empty());
        let box1 = cut_shape(1, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
        assert!(automatic(&box1, std::slice::from_ref(&s), (-5.0, -5.0), true).is_empty());
        assert!(nest(&[b.clone(), box1], &[(1, 5)], &s, -1.0, true, &AtomicBool::new(false)).sheets.is_empty());
        assert_eq!(dieboard(&p, &tayya_library::dieboard_defaults(1), &[]).problems.len(), 1);
        assert_eq!(counterplate(&p, &PLATE, &Material::default(), &[]).problems.len(), 1);
        assert_eq!(stripping(&p, &STRIP, &[]).waste_pieces, 0);
        let cam = Cam { source: 1, tools: default_tools(&p), format: NcFormat::Hpgl, repeat: 0, origin: pt(0.0, 0.0) };
        assert!(plan(&p, &cam, &[]).passes.is_empty());
        let l = Layout { sheet: s, gap_x: 0.0, gap_y: 0.0, method: Method::Manual, source: 1, placed: vec![], run: 5, marks: false };
        assert_eq!(stats(&l, &[b]).sheets, 0);
    }
}
