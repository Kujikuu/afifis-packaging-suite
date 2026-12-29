//! Folds real designs and measures the finished boxes.
use std::collections::BTreeSet;
use tayya_fold::{
    mesh::{build, places, Mesh, Setup},
    *,
};
use tayya_geom::pt;
use tayya_library::{designs, materials, open_design, Board};
use tayya_model::project::DefCache;

struct Folded {
    s: Structure,
    setup: Setup,
    phases: Vec<tayya_model::Phase>,
    t: f64,
    main: Vec<(String, f64)>,
}

fn fold(code: &str) -> Folded {
    let d = designs().iter().find(|d| d.code == code).unwrap();
    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
    let (p, id) = open_design(d, m.clone());
    let ev = p.evaluate(id, &mut DefCache::default());
    let mut s = Structure::build(&p, &ev.objects, m.real_thickness);
    s.describe(&ev);
    let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
    let setup = Setup::new(&s, None);
    let main = p.params.rows.iter().zip(&ev.rows).filter(|r| r.0.group == "Main").map(|(r, v)| (r.name.clone(), *v.as_ref().unwrap())).collect();
    Folded { s, setup, phases, t: m.real_thickness, main }
}

impl Folded {
    fn at(&self, part: f64) -> Mesh {
        build(&self.s, &self.setup, &state_at(&self.phases, total_time(&self.phases) * part), self.t, &BTreeSet::new())
    }
    /// Sides of the box around the folded board, smallest first.
    fn sides(&self) -> [f64; 3] {
        let m = self.at(1.0);
        let d = m.max - m.min;
        let mut s = [d.x, d.y, d.z];
        s.sort_by(f64::total_cmp);
        s
    }
}

/// The finished box is as big as its three main sizes, plus the board itself.
fn has_its_size(code: &str, layers: f64) {
    let f = fold(code);
    let mut want: Vec<f64> = f.main.iter().map(|r| r.1).collect();
    want.sort_by(f64::total_cmp);
    for (got, want) in f.sides().iter().zip(&want) {
        assert!((-f.t * 2.0..f.t * layers + 0.5).contains(&(got - want)), "{code}: {:?} for {want:?}, {:?}", f.sides(), f.main);
    }
}

#[test]
fn closed_boxes_have_their_size() {
    for code in ["A20.20.03.03", "A20.20.03.01", "A55.20.01.03", "A60.20.00.03", "FEFCO 0201"] {
        has_its_size(code, 6.0);
    }
}

#[test]
fn folding_keeps_every_panel_as_it_is() {
    // Distances inside a panel stay the same at any moment, and a hinge never tears.
    for code in ["A20.20.03.03", "FEFCO 0427", "B10.01.00.00", "DS 102", "DS 203"] {
        let f = fold(code);
        for part in [0.0, 0.3, 0.7, 1.0] {
            let angles = state_at(&f.phases, total_time(&f.phases) * part);
            let p = places(&f.s, &f.setup, &angles, f.t);
            for (i, panel) in f.s.panels.iter().enumerate() {
                let o = &panel.region.outer;
                for k in 1..o.len() {
                    let flat = o[0].dist(o[k]);
                    let folded = (p[i].at(o[k], 0.0) - p[i].at(o[0], 0.0)).len();
                    assert!((flat - folded).abs() < 1e-6);
                }
            }
        }
    }
}

#[test]
fn a_flat_board_is_flat() {
    let f = fold("FEFCO 0427");
    let m = f.at(0.0);
    let d = m.max - m.min;
    assert!(d.x.min(d.y).min(d.z) < f.t + 1e-6);
}

#[test]
fn every_design_folds_without_problems() {
    // Cards, most inserts and the board of a pallet are flat sheets.
    const FLAT: [&str; 13] = ["ST 106", "IN 330", "IN 331", "IN 332", "IN 333", "IN 334", "IN 335", "FD 194", "CT 130", "CT 131", "CT 134", "CT 136", "CT 142"];
    let flat = |code: &str| code.starts_with("FEFCO 09") || code.starts_with("F80") || FLAT.contains(&code);
    let mut wrong = vec![];
    for d in designs() {
        let f = fold(&d.code);
        if !f.s.problems.is_empty() {
            wrong.push(format!("{}: {:?}", d.code, f.s.problems));
        }
        if f.s.hinges.is_empty() && !flat(&d.code) {
            wrong.push(format!("{} has nothing to fold", d.code));
        }
        let m = f.at(1.0);
        assert!(m.tris.iter().all(|t| t.p.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())), "{}", d.code);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_glb_file_holds_together() {
    let f = fold("A20.20.03.03");
    let data = tayya_fold::export::glb(&f.s, &f.setup, &f.phases, f.t, [250; 3], [220; 3], None, None, "Box");
    let word = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&data[..4], b"glTF");
    assert_eq!((word(4), word(8)), (2, data.len()));
    let json: serde_json::Value = serde_json::from_slice(&data[20..20 + word(12)]).unwrap();
    let bin = word(20 + word(12));
    assert_eq!(json["buffers"][0]["byteLength"].as_u64().unwrap() as usize, bin);
    for v in json["bufferViews"].as_array().unwrap() {
        assert!(v["byteOffset"].as_u64().unwrap_or(0) + v["byteLength"].as_u64().unwrap() <= bin as u64);
    }
    // Every panel is a part of its own, and the folding comes along.
    assert_eq!(json["meshes"].as_array().unwrap().len(), f.s.panels.len());
    assert_eq!(json["animations"].as_array().unwrap().len(), 1);
}

/// Every panel of every library design has a name that no other panel of the box has.
#[test]
fn panels_have_their_trade_names() {
    let mut wrong = vec![];
    for d in tayya_library::designs() {
        let (p, id) = tayya_library::open_design(d, Default::default());
        let ev = p.evaluate(id, &mut Default::default());
        let mut s = Structure::build(&p, &ev.objects, 0.4);
        s.describe(&ev);
        let mut names: Vec<&str> = s.panels.iter().map(|x| x.name.as_str()).collect();
        let guessed: Vec<&&str> = names.iter().filter(|n| n.starts_with("Panel") || n.starts_with("Flap")).collect();
        if !guessed.is_empty() {
            wrong.push(format!("{}: {guessed:?}", d.code));
        }
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        if names.len() != all {
            wrong.push(format!("{}: a name comes twice", d.code));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A curved fold stays closed: both panels meet along all of it, and nothing stretches.
#[test]
fn curved_folds_stay_closed() {
    for code in ["F70.01.00.00", "CV 102", "CV 103", "CV 105", "CV 106"] {
        let f = fold(code);
        for part in [0.3, 0.6, 1.0] {
            let p = places(&f.s, &f.setup, &state_at(&f.phases, total_time(&f.phases) * part), f.t);
            let curved: Vec<_> = f.s.hinges.iter().filter(|h| !h.curve.is_empty()).collect();
            assert!(curved.len() >= 2);
            // Straight folds stay straight, and go where both of their panels go.
            for h in f.s.hinges.iter().filter(|h| h.curve.is_empty() && h.info.angle < 90.0 || h.info.angle > 170.0) {
                for k in 0..=10 {
                    let q = h.p.lerp(h.q, k as f64 / 10.0);
                    let gap = (p[h.a].at(q, -f.t) - p[h.b].at(q, -f.t)).len();
                    assert!(gap < 0.6, "{code} at {part}: a side fold is {gap:.3} open");
                }
            }
            for h in curved {
                for q in &h.curve {
                    let (a, b) = (p[h.a].at(*q, -f.t), p[h.b].at(*q, -f.t));
                    // Panels that go inside are moved in by the board.
                    assert!((a - b).len() < 0.4 + h.info.inset * f.t * 1.5, "{code} at {part}: {:.3} apart", (a - b).len());
                }
                // Lengths measured along the board stay what they are on the sheet.
                let line = |k: usize| h.p.lerp(h.q, k as f64 / 200.0);
                let len: f64 = (0..200).map(|k| (p[h.a].at(line(k + 1), -f.t) - p[h.a].at(line(k), -f.t)).len()).sum();
                assert!((len / h.p.dist(h.q) - 1.0).abs() < 0.004, "{code}: {len}");
            }
        }
        assert!(f.at(1.0).max.y - f.at(1.0).min.y > 15.0, "{code} stays flat");
    }
}

/// The sides of a scoop slope, and its two walls still meet along them when it is folded.
#[test]
fn sloping_walls_meet_at_their_sides() {
    let f = fold("CV 105");
    let p = places(&f.s, &f.setup, &state_at(&f.phases, total_time(&f.phases)), f.t);
    let wall = |name: &str| f.s.panels.iter().position(|p| p.name == name).unwrap();
    let (back, front) = (wall("Back"), wall("Front"));
    let (l, k, h) = (80.0, 20.0, 150.0);
    for y in [0.0, 30.0, 60.0, 90.0, 105.0] {
        for x in [-k * y / h, l + k * y / h] {
            let (a, b) = (p[back].at(pt(x, y), 0.0), p[front].at(pt(x, -y), 0.0));
            assert!((a - b).len() < 2.5 * f.t, "{:.2} apart at {y}", (a - b).len());
        }
    }
    let (a, b) = (p[back].at(pt(l / 2.0, 0.0), 0.0), p[front].at(pt(l / 2.0, 0.0), 0.0));
    assert!((a - b).len() > 15.0, "the scoop stays flat");
}

/// Every moment of the folding has the same triangles, so that a web page can blend them.
#[test]
fn a_web_page_gets_even_moments() {
    let f = fold("FEFCO 0427");
    let at = |k: f64| tayya_fold::mesh::build_in_parts(&f.s, &f.setup, &state_at(&f.phases, total_time(&f.phases) * k), f.t, &BTreeSet::new(), Some(3));
    let list: Vec<Mesh> = [0.0, 0.2, 0.5, 0.8, 1.0].map(at).into();
    assert!(list.iter().all(|m| m.tris.len() == list[0].tris.len() && m.wires.len() == list[0].wires.len()));
    let words = tayya_fold::web::Words {
        play: "تشغيل".into(),
        pause: "وقفة".into(),
        views: ["Corner", "Front", "Back", "Top"].map(String::from),
        see_through: "See-through".into(),
        button: [10, 20, 30],
        logo: "",
    };
    let page = tayya_fold::web::page(&list, 4.0, [200; 3], [180; 3], None, &Default::default(), "A <b> & c", &words).unwrap();
    // To look at the page itself: TAYYA_PAGE=page.html cargo test -p tayya-fold web_page
    if let Ok(file) = std::env::var("TAYYA_PAGE") {
        std::fs::write(file, &page).unwrap();
    }
    assert!(!page.contains("DATA_HERE") && !page.contains("NAME_HERE") && page.contains("<title>A &lt;b> &amp; c</title>") && !page.contains("_HERE"));
}

#[test]
fn glue_finds_what_it_sticks_to() {
    let mut loose = vec![];
    let mut found = 0;
    for d in designs() {
        let f = fold(&d.code);
        let glue = |n: &str| n.contains("glue") || n.contains("seal flap");
        let marks: Vec<_> = f.s.panels.iter().filter(|p| glue(&p.name.to_lowercase())).map(|p| p.region.clone()).collect();
        if marks.is_empty() {
            continue;
        }
        let closed = state_at(&f.phases, total_time(&f.phases) + 1.0);
        for g in tayya_fold::glue::glued(&f.s, &f.setup, &closed, f.t, &marks, 2.0) {
            found += 1;
            assert!(g.area() < f.s.panels[g.on.panel].area, "{}", d.code);
            if g.to.is_empty() {
                loose.push(format!("{} {} {}", d.code, d.title, f.s.panels[g.on.panel].name));
            }
        }
    }
    // Round boxes are not looked at, and a few flaps stand free until the box is filled.
    assert!(found > 1600 && loose.len() < 80, "{found} places, {} without a partner: {loose:#?}", loose.len());
}
