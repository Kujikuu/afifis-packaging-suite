//! The studio picture: colours that stay true, lids that close, boxes that open.
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use tayya_fold::{
    mesh::{build, Setup},
    photo::*,
    sequence::{auto_phases, state_at, total_time, Angles},
    Mesh, Structure,
};
use tayya_library::*;
use tayya_model::{project::DefCache, Camera, Material};

struct Made {
    s: Structure,
    setup: Setup,
    closed: Angles,
    mesh: Mesh,
    m: Material,
}

fn made(code: &str) -> Made {
    let d = designs().iter().find(|d| d.code == code).unwrap();
    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
    let (p, id) = open_design(d, m.clone());
    let ev = p.evaluate(id, &mut DefCache::default());
    let mut s = Structure::build(&p, &ev.objects, m.real_thickness);
    s.describe(&ev);
    let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
    let setup = Setup::new(&s, None);
    let closed = state_at(&phases, total_time(&phases));
    let mesh = build(&s, &setup, &closed, m.real_thickness, &BTreeSet::new());
    Made { s, setup, closed, mesh, m }
}

fn picture(x: &Made, background: Option<[u8; 3]>, finish: Finish) -> tayya_fold::Frame {
    let cam = Camera::default();
    let subject = Subject { mesh: side_by_side(&[(&x.mesh, 0.0)], &cam), artwork: None, front: [40, 90, 200], back: x.m.back, flute: None };
    photo(&subject, &Studio { background, finish, lamp: Lamp::Soft }, &cam, (120, 100), 12, &AtomicBool::new(false), &|_| {}).unwrap()
}

#[test]
fn the_background_has_the_colour_that_was_asked_for() {
    let x = made("A20.20.03.03");
    for bg in [[255, 255, 255], [214, 205, 192], [48, 48, 50]] {
        let f = picture(&x, Some(bg), Finish::Gloss);
        // The upper left corner is far from the box and its shadow.
        for i in 0..3 {
            assert!((i32::from(f.rgba[i]) - i32::from(bg[i])).abs() <= 6, "{:?} {bg:?}", &f.rgba[..3]);
        }
        // The middle is the box: blue, and not black or burnt out.
        let at = (50 * 120 + 62) * 4;
        let [r, g, b] = [f.rgba[at], f.rgba[at + 1], f.rgba[at + 2]];
        assert!(b > g && g > r && b > 90 && b < 250, "{r} {g} {b}");
    }
    let clear = picture(&x, None, Finish::Plain);
    assert!(clear.rgba[3] < 12 && clear.rgba[(50 * 120 + 62) * 4 + 3] == 255);
}

#[test]
fn a_picture_that_is_stopped_gives_nothing() {
    let x = made("A20.20.03.03");
    let subject = Subject { mesh: x.mesh.clone(), artwork: None, front: [255; 3], back: [255; 3], flute: None };
    let studio = Studio { background: None, finish: Finish::Plain, lamp: Lamp::Clear };
    assert!(photo(&subject, &studio, &Camera::default(), (60, 60), 4, &AtomicBool::new(true), &|_| {}).is_none());
}

#[test]
fn lids_come_down_on_their_boxes() {
    for (code, high) in [("TR 201", 1.25), ("FEFCO 0300", 1.25), ("RB 101", 1.25), ("RB 102", 1.25), ("F10.82.00.00", 1.5)] {
        let mut x = made(code);
        let piece_of = parts_of(&x.s, &x.setup);
        let before = x.mesh.max.z - x.mesh.min.z;
        let parts = pieces(&x.mesh, &piece_of);
        let tallest = parts.iter().map(|p| p.max.z - p.min.z).fold(0.0, f64::max);
        settle(&mut x.mesh, &piece_of);
        let after = x.mesh.max.z - x.mesh.min.z;
        assert!(parts.len() == 2 && after < before * 0.85 && after < tallest * high && after >= tallest - 0.1, "{code}: {before} {after} {tallest}");
    }
}

#[test]
fn boxes_with_a_lid_open_and_bags_do_not() {
    for code in ["A55.20.01.03", "FEFCO 0427", "FEFCO 0201", "TR 100", "B20.02.00.55", "FEFCO 0426", "RB 120", "CR 330", "FEFCO 0711"] {
        let x = made(code);
        let open = opened(&x.s, &x.setup, &x.closed, &x.mesh, 0.0).unwrap_or_else(|| panic!("{code} doesn't open"));
        let mesh = build(&x.s, &x.setup, &open, x.m.real_thickness, &BTreeSet::new());
        // An open lid stands up, and the bottom stays closed.
        assert!(mesh.max.z - mesh.min.z > (x.mesh.max.z - x.mesh.min.z) * 1.15, "{code}");
        assert!((mesh.min.z - x.mesh.min.z).abs() < 2.0, "{code}");
    }
    let bag = made("BG 101");
    assert!(opened(&bag.s, &bag.setup, &bag.closed, &bag.mesh, 0.0).is_none());
}
