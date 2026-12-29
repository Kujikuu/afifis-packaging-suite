//! Folds designs and saves one picture with all of them: `cargo run --example boxes -- out.png [filter] [time 0..1]`
//! Without a time, each one is as open as in the library.
use std::collections::BTreeSet;
use tayya_fold::{
    mesh::{build, Setup},
    *,
};
use tayya_library::*;
use tayya_model::{project::DefCache, Camera, Shading};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let only = a.get(2).cloned().unwrap_or_default();
    let when: Option<f64> = a.get(3).and_then(|t| t.parse().ok());
    let list: Vec<_> = designs().iter().filter(|d| matches(&d.code, &only)).collect();
    let cols = (list.len() as f64).sqrt().ceil() as usize;
    let cell = if list.len() == 1 {
        900
    } else if list.len() < 5 {
        600
    } else {
        260
    };
    let mut out = image::RgbaImage::from_pixel((cols * cell) as u32, (list.len().div_ceil(cols) * cell) as u32, image::Rgba([240, 241, 243, 255]));
    for (i, d) in list.iter().enumerate() {
        let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
        let (p, id) = open_design(d, m.clone());
        let ev = p.evaluate(id, &mut DefCache::default());
        let s = Structure::build(&p, &ev.objects, m.real_thickness);
        let mut s = s;
        s.describe(&ev);
        let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
        let setup = Setup::new(&s, None);
        let at = |part: f64| state_at(&phases, total_time(&phases) * part);
        let whole = build(&s, &setup, &at(1.0), m.real_thickness, &BTreeSet::new());
        let when = when.unwrap_or_else(|| photo::telling(&s, &setup, &at(1.0), &whole));
        let mesh = build(&s, &setup, &at(when), m.real_thickness, &BTreeSet::new());
        let t0 = std::time::Instant::now();
        let r = (mesh.max - mesh.min).len() / 2.0;
        let view = View::new(&Camera::default(), (mesh.min + mesh.max) * 0.5, r, cell as f64, cell as f64);
        let f = render(
            &Scene {
                mesh: &mesh,
                view,
                shading: Shading::SolidWired,
                artwork: None,
                front: m.front,
                back: m.back,
                flute: m.is_corrugated().then_some(m.real_thickness * 2.0),
                background: Some([240, 241, 243]),
                floor: true,
                highlight: None,
                quality: 2,
            },
            cell,
            cell,
        );
        println!(
            "{} panels {} hinges {} pieces {} tris {} {:?} {:?}",
            d.code,
            s.panels.len(),
            s.hinges.len(),
            s.pieces,
            mesh.tris.len(),
            t0.elapsed(),
            s.problems
        );
        let img = image::RgbaImage::from_raw(cell as u32, cell as u32, f.rgba).unwrap();
        image::imageops::replace(&mut out, &img, ((i % cols) * cell) as i64, ((i / cols) * cell) as i64);
    }
    out.save(&a[1]).unwrap();
}

/// `^` in front means that the code starts with the rest. Commas part several.
fn matches(code: &str, only: &str) -> bool {
    only.split(',').any(|o| o.strip_prefix('^').map_or(code.contains(o), |s| code.starts_with(s)))
}
