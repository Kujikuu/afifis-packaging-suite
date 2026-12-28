//! Takes a studio picture of a design: `cargo run -p tayya-fold --example photo -- out.png "FEFCO 0427" [size] [rays] [plain|matte|gloss]`
use std::collections::BTreeSet;
use tayya_fold::{
    mesh::{build, Setup},
    photo::*,
    *,
};
use tayya_library::*;
use tayya_model::{project::DefCache, Camera};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: usize = a.get(3).and_then(|t| t.parse().ok()).unwrap_or(700);
    let rays: usize = a.get(4).and_then(|t| t.parse().ok()).unwrap_or(48);
    let finish = match a.get(5).map(String::as_str) {
        Some("gloss") => Finish::Gloss,
        Some("matte") => Finish::Matte,
        _ => Finish::Plain,
    };
    let d = designs().iter().find(|d| d.code == a[2]).expect("no such design");
    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
    let (p, id) = open_design(d, m.clone());
    let ev = p.evaluate(id, &mut DefCache::default());
    let mut s = Structure::build(&p, &ev.objects, m.real_thickness);
    s.describe(&ev);
    let phases = auto_phases(&s, &|i| s.panels[i].name.clone());
    let setup = Setup::new(&s, None);
    let when: f64 = a.get(6).and_then(|t| t.parse().ok()).unwrap_or(1.0);
    let mut mesh = build(&s, &setup, &state_at(&phases, total_time(&phases) * when), m.real_thickness, &BTreeSet::new());
    if let Some(t) = a.get(8).and_then(|t| t.parse().ok()) {
        let a = opened(&s, &setup, &state_at(&phases, total_time(&phases)), &mesh, t).expect("nothing to open");
        mesh = build(&s, &setup, &a, m.real_thickness, &BTreeSet::new());
    }
    settle(&mut mesh, &parts_of(&s, &setup));
    let t = std::time::Instant::now();
    let subject = Subject {
        mesh: side_by_side(&vec![(&mesh, 0.0); a.get(7).and_then(|n| n.parse().ok()).unwrap_or(1)], &Camera::default()),
        artwork: None,
        front: m.front,
        back: m.back,
        flute: m.is_corrugated().then_some(m.real_thickness * 2.0),
    };
    let studio = Studio { background: Some([238, 236, 232]), finish, lamp: Lamp::Soft };
    let f = photo(&subject, &studio, &Camera::default(), (size, size), rays, &false.into(), &|_| {}).unwrap();
    println!("{} triangles, {:?}", mesh.tris.len(), t.elapsed());
    image::RgbaImage::from_raw(size as u32, size as u32, f.rgba).unwrap().save(&a[1]).unwrap();
}
