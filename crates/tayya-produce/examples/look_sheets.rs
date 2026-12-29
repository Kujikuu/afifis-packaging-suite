//! Draws production results as SVG, to look them over: `cargo run --example look_sheets layout A20.20.03.01 > a.svg`
//! The first word is one of: layout, nest, die, male, female, plate, cam.

use std::sync::atomic::AtomicBool;
use tayya_library::*;
use tayya_model::{project::DefCache, *};
use tayya_produce::*;

fn load(code: &str, id: u32) -> (Project, Blank) {
    let d = designs().iter().find(|d| d.code == code).expect("no such design");
    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).expect("a board");
    let (p, one) = open_design(d, m);
    let ev = p.evaluate(one, &mut DefCache::default());
    let b = Blank { id, ..blank(&p, one, &ev.objects, &ev.panels) };
    (p, b)
}

fn svg(p: &Project, objects: &[Object]) {
    let b = objects.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox())).grow(10.0);
    println!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}' width='1600'>", b.min.x, -b.max.y, b.w(), b.h());
    println!("<rect x='{}' y='{}' width='100%' height='100%' fill='white'/>", b.min.x, -b.max.y);
    for o in objects {
        let s = p.style(o.style);
        let color = format!("rgb({},{},{})", s.color[0], s.color[1], s.color[2]);
        let dash = if s.pattern.is_empty() { String::new() } else { " stroke-dasharray='4 2'".into() };
        let line = |pts: &[tayya_geom::P2]| pts.iter().map(|q| format!("{:.3},{:.3}", q.x, -q.y)).collect::<Vec<_>>().join(" ");
        match &o.geom {
            Geom::Curve(c) => println!("<polyline points='{}' fill='none' stroke='{color}' stroke-width='0.7'{dash}/>", line(&c.flatten(0.05))),
            Geom::Hatch { outline, .. } => println!("<polygon points='{}' fill='#9ab' fill-opacity='0.5'/>", line(outline)),
            Geom::Text { at, height, text, .. } => println!("<text x='{}' y='{}' font-size='{height}'>{text}</text>", at.x, -at.y),
            _ => {}
        }
    }
    println!("</svg>");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let codes: Vec<&str> = args[1..].iter().map(String::as_str).collect();
    let all: Vec<(Project, Blank)> = codes.iter().enumerate().map(|(i, c)| load(c, i as u32 + 1)).collect();
    let (p, blanks) = (&all[0].0, all.iter().map(|a| a.1.clone()).collect::<Vec<_>>());
    let sheet = sheets().into_iter().find(|s| s.name == if codes[0].starts_with('F') { "1200 x 1600" } else { "700 x 1000" }).expect("a sheet");
    let now = std::time::Instant::now();
    let (placed, waste) = if args[0] == "nest" {
        // How many of each box.
        let count = std::env::var("COUNT").ok().and_then(|c| c.parse().ok()).unwrap_or(10);
        let wanted: Vec<(DrawingId, u32)> = blanks.iter().map(|b| (b.id, count)).collect();
        let n = nest(&blanks, &wanted, &sheet, 4.0, true, &AtomicBool::new(false));
        eprintln!("{:?} waste {:?}", n.sheets.iter().map(Vec::len).collect::<Vec<_>>(), n.waste);
        (n.sheets[0].clone(), n.waste[0])
    } else {
        let c = automatic(&blanks[0], std::slice::from_ref(&sheet), (4.0, 4.0), true).remove(0);
        eprintln!("{} ups, {:?}, turned {}", c.ups, c.pattern, c.turned);
        (c.placed, c.waste)
    };
    eprintln!("waste {:.1}% in {:?}", waste * 100.0, now.elapsed());
    let layout = Layout { sheet, gap_x: 4.0, gap_y: 4.0, method: Method::Manual, source: 1, placed, run: 1000, marks: false };
    let objects = layout_objects(&layout, &blanks).0;
    match args[0].as_str() {
        "die" => {
            let now = std::time::Instant::now();
            let w = dieboard(p, &dieboard_defaults(1), &objects);
            eprintln!("die in {:?}, waste rubber {:.0} mm2, {:?} {:?}", now.elapsed(), w.rubber_area, w.rules, w.problems);
            svg(p, &w.objects)
        }
        "male" | "female" => {
            let w = stripping(p, &StrippingDie { source: 1, male_offset: 1.0, female_offset: 0.5 }, &objects);
            eprintln!("{} pieces of waste {:?}", w.waste_pieces, w.problems);
            let tools = if args[0] == "male" { w.male } else { w.female };
            svg(p, &[objects, tools].concat())
        }
        "plate" => {
            let d = Counterplate { source: 1, thickness: 0.5, channel_width: 0.0, edge_distance: 1.5, chamfer: 0.3 };
            let w = counterplate(p, &d, &Material::default(), &objects);
            eprintln!("{} channels, not waste {:?}", w.channels, w.problems);
            svg(p, &w.objects)
        }
        "cam" => {
            let cam = Cam { source: 1, tools: default_tools(p), format: NcFormat::Hpgl, repeat: 1, origin: tayya_geom::pt(0.0, 0.0) };
            let now = std::time::Instant::now();
            let w = plan(p, &cam, &objects);
            eprintln!("{:.0} mm down, {:.0} mm up, {:.0} s, not waste, in {:?}", w.cut_len, w.travel, w.seconds, now.elapsed());
            let paths = w.passes.iter().flat_map(|p| &p.paths);
            let up: Vec<_> = paths
                .clone()
                .zip(paths.skip(1))
                .map(|(a, b)| Object::curve(style::ANNOTATION, tayya_geom::Curve::line(a[a.len() - 1].end(), b[0].start())))
                .collect();
            svg(p, &[objects, up].concat())
        }
        _ => svg(p, &objects),
    }
}
