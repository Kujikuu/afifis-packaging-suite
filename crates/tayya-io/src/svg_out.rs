//! SVG export in millimetres, with one layer for each style.

use crate::fit::{chains, is_loop};
use crate::flat::{bounds, cross, number, unique, Group, Item};
use crate::text::{FONT_SIZE, LINE_STEP};
use crate::{picture, Options};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fmt::Write;
use tayya_geom::{Curve, Xf, P2};
use tayya_model::Picture;

pub fn write(groups: &[Group], o: &Options) -> Vec<u8> {
    let b = bounds(groups, true);
    let (w, h) = (number(b.w(), 4), number(b.h(), 4));
    // Y goes down in this format.
    let m = Xf { a: 1.0, b: 0.0, c: 0.0, d: -1.0, e: -b.min.x, f: b.max.y };
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" \
         version=\"1.1\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">"
    );
    if !o.title.is_empty() {
        let _ = writeln!(s, "<title>{}</title>", escape(&o.title));
    }
    let ids = unique(groups.iter().map(|g| id_of(&g.name)));
    for (g, id) in groups.iter().zip(ids) {
        group(&mut s, g, &id.replace(' ', "_"), &m);
    }
    s.push_str("</svg>\n");
    s.into_bytes()
}

pub fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn id_of(name: &str) -> String {
    let id: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    if id.starts_with(|c: char| c.is_alphabetic()) {
        id
    } else {
        format!("_{id}")
    }
}

fn group(s: &mut String, g: &Group, id: &str, m: &Xf) {
    let name = escape(&g.name);
    let [r, gr, b] = g.color;
    let color = format!("#{r:02x}{gr:02x}{b:02x}");
    let _ = write!(
        s,
        "<g id=\"{id}\" data-name=\"{name}\" inkscape:groupmode=\"layer\" inkscape:label=\"{name}\" fill=\"none\" stroke=\"{color}\" \
         stroke-width=\"{}\" stroke-linejoin=\"round\"",
        number(g.width, 4)
    );
    if !g.dash.is_empty() {
        let d: Vec<String> = g.dash.iter().map(|v| number(*v, 4)).collect();
        let _ = write!(s, " stroke-dasharray=\"{}\"", d.join(" "));
    }
    s.push_str(if g.is_back { " style=\"display:none\">\n" } else { ">\n" });
    let mut lines: Vec<Curve> = Vec::new();
    for i in &g.items {
        match i {
            Item::Line(c) => lines.push(*c),
            Item::Point(p) => lines.extend(cross(*p)),
            Item::Fill(loops) => {
                let d: Vec<String> = loops.iter().map(|l| path(l, true, m)).collect();
                let _ = writeln!(s, "<path d=\"{}\" fill=\"{color}\" stroke=\"none\"/>", d.join(""));
            }
            Item::Text { at, height, angle, text: words, centered } => {
                for (row, line) in words.lines().enumerate() {
                    let p = m.apply(*at - P2::polar(1.0, *angle).left() * (row as f64 * height * LINE_STEP));
                    let turn = if angle.abs() > 1e-9 {
                        format!(" transform=\"rotate({} {} {})\"", number(-angle.to_degrees(), 4), number(p.x, 4), number(p.y, 4))
                    } else {
                        String::new()
                    };
                    let _ = writeln!(
                        s,
                        "<text x=\"{}\" y=\"{}\"{turn}{} font-family=\"Geist, Arial, Helvetica, sans-serif\" font-size=\"{}\" fill=\"{color}\" stroke=\"none\" xml:space=\"preserve\">{}</text>",
                        number(p.x, 4), number(p.y, 4), if *centered { " text-anchor=\"middle\"" } else { "" }, number(height * FONT_SIZE, 4), escape(&line)
                    );
                }
            }
            Item::Picture(p) => image(s, p, m),
        }
    }
    for chain in chains(&lines, 1e-4) {
        let _ = writeln!(s, "<path d=\"{}\"/>", path(&chain, is_loop(&chain, 1e-4), m));
    }
    s.push_str("</g>\n");
}

fn image(s: &mut String, p: &Picture, m: &Xf) {
    // The picture's own box is one unit wide and high with its top at y = 0.
    let t = Xf { a: 1.0, b: 0.0, c: 0.0, d: -1.0, e: 0.0, f: 1.0 }.then(p.place).then(*m);
    let _ = writeln!(
        s,
        "<image width=\"1\" height=\"1\" preserveAspectRatio=\"none\" transform=\"matrix({} {} {} {} {} {})\" xlink:href=\"data:{};base64,{}\"/>",
        t.a,
        t.b,
        t.c,
        t.d,
        t.e,
        t.f,
        picture::mime(&p.file),
        STANDARD.encode(p.file.as_slice())
    );
}

/// Path data for curves that follow each other.
fn path(chain: &[Curve], closed: bool, m: &Xf) -> String {
    let xy = |p: P2| {
        let q = m.apply(p);
        format!("{} {}", number(q.x, 5), number(q.y, 5))
    };
    let mut d = format!("M{}", xy(chain[0].start()));
    for c in chain {
        match *c {
            Curve::Line { b, .. } => d += &format!("L{}", xy(b)),
            Curve::Bezier { p } => d += &format!("C{} {} {}", xy(p[1]), xy(p[2]), xy(p[3])),
            Curve::Arc { r, sweep, .. } => {
                // Half turns at most, so the two flags can never be read the wrong way.
                let n = if sweep.abs() > std::f64::consts::PI * 0.99 { 2 } else { 1 };
                for i in 0..n {
                    let end = c.at(f64::from(i + 1) / f64::from(n));
                    d += &format!("A{} {} 0 0 {} {}", number(r, 5), number(r, 5), u8::from(sweep < 0.0), xy(end));
                }
            }
        }
    }
    if closed {
        d.push('Z');
    }
    d
}
