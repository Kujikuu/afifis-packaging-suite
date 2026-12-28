//! Draws every design into one SVG, to look the library over: `cargo run --example sheet > all.svg`
use tayya_library::*;
use tayya_model::{
    project::{outline, DefCache},
    Geom,
};

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let list: Vec<_> = designs().iter().filter(|d| matches(&d.code, &only)).collect();
    let cols = (list.len() as f64).sqrt().ceil().max(1.0) as usize;
    let cell = if list.len() == 1 { 1000.0 } else { 260.0 };
    println!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{0}' height='{1}'><rect width='100%' height='100%' fill='white'/>",
        cell * cols as f64,
        cell * list.len().div_ceil(cols) as f64
    );
    for (i, d) in list.iter().enumerate() {
        let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
        let (p, id) = open_design(d, m);
        let ev = p.evaluate(id, &mut DefCache::default());
        let b = ev.bbox();
        let k = (cell - 40.0) / b.w().max(b.h());
        let (ox, oy) = ((i % cols) as f64 * cell + 20.0, (i / cols) as f64 * cell + cell - 20.0);
        println!("<text x='{ox}' y='{}' font-size='11' font-family='Inter'>{} {}</text>", oy + 14.0, d.code, ev.problems.join(";").replace('<', ""));
        for o in &ev.objects {
            let Geom::Curve(c) = &o.geom else { continue };
            let pts: Vec<String> = c.flatten(0.1).iter().map(|q| format!("{:.2},{:.2}", ox + (q.x - b.min.x) * k, oy - (q.y - b.min.y) * k)).collect();
            let s = p.style(o.style);
            println!("<polyline points='{}' fill='none' stroke='rgb({},{},{})' stroke-width='1'/>", pts.join(" "), s.color[0], s.color[1], s.color[2]);
        }
        if list.len() == 1 {
            eprintln!("outlines {:?}", outline(&p, &ev.objects).iter().map(|o| (o.len(), tayya_geom::poly::bbox(o))).collect::<Vec<_>>());
        }
    }
    println!("</svg>");
}

/// `^` in front means that the code starts with the rest. Commas part several.
fn matches(code: &str, only: &str) -> bool {
    only.split(',').any(|o| o.strip_prefix('^').map_or(code.contains(o), |s| code.starts_with(s)))
}
