//! The list of knives and creasing rules for the die maker, on paper and for Excel.

use crate::lang::tr;
use crate::page::{Made, Sheet, EDGE};
use tayya_geom::{pt, BBox, Xf};
use tayya_model::expr::show;
use tayya_model::{style, DrawingKind, Layer, Object, Project};
use tayya_produce::{Steel, Step};

/// Longest piece of steel when nothing else is asked for, in mm.
pub const LONGEST: f64 = 750.0;

/// The steel of a dieboard, or of a sheet or a box with the usual bridges.
pub fn of(d: &mut crate::doc::Doc, id: u32, longest: f64) -> Result<Vec<Steel>, String> {
    let (die, source) = match d.project.drawing(id).map(|x| &x.kind) {
        Some(DrawingKind::Dieboard(b)) if b.rotary.is_some() => return Err("Rules of a rotary die are bent by its maker, from the drawing".into()),
        Some(DrawingKind::Dieboard(b)) => (b.clone(), b.source),
        _ => (tayya_library::dieboard_defaults(id), id),
    };
    let lines = d.derive(source);
    let list = tayya_produce::steel(&d.project, &die, &lines.objects, longest);
    if list.is_empty() {
        return Err("There are no cutting or creasing lines to make a die from".into());
    }
    Ok(list)
}

/// What a bender does, one step after the other.
fn steps(s: &Steel) -> String {
    let side = |deg: f64| if deg > 0.0 { "left" } else { "right" };
    let one = |x: &Step| match x {
        Step::Straight(len) => show(*len, 1),
        Step::Corner(deg) => format!("{}° {}", show(deg.abs(), 1), side(*deg)),
        Step::Arc { turn, radius } => format!("R{} {}° {}", show(*radius, 1), show(turn.abs(), 1), side(*turn)),
        Step::Free { len, turn } => format!("curve {} {}° {}", show(*len, 1), show(turn.abs(), 1), side(*turn)),
    };
    s.steps.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn bridges(s: &Steel) -> String {
    s.bridges.iter().map(|b| show(*b, 1)).collect::<Vec<_>>().join(", ")
}

/// A table that Excel opens.
pub fn table(list: &[Steel]) -> Vec<u8> {
    let quoted = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let heads = ["Number", "Rule", "Thickness, pt", "Pieces", "Length, mm", "Bends", "From start to end", "Bridges at, mm"];
    // The mark at the start tells Excel that the letters may be Arabic.
    let mut out = format!("\u{feff}{}\r\n", heads.map(|h| quoted(&tr(h))).join(","));
    for (i, s) in list.iter().enumerate() {
        let row = [
            (i + 1).to_string(),
            quoted(&tr(s.name.as_str())),
            show(s.pt, 2),
            s.count.to_string(),
            show(s.len, 1),
            s.bends().to_string(),
            quoted(&steps(s)),
            quoted(&bridges(s)),
        ];
        out += &(row.join(",") + "\r\n");
    }
    out.into_bytes()
}

const PAGE: (f64, f64) = (210.0, 297.0);
const CELL: (f64, f64) = (95.0, 62.0);
const HEAD: f64 = 14.0;
const TEXT: f64 = 2.8;

/// Pages with a drawing of every piece, two beside each other.
pub fn pages(project: &Project, list: &[Steel]) -> Vec<Made> {
    let rows = ((PAGE.1 - 2.0 * EDGE - HEAD) / CELL.1) as usize;
    let count = list.len().div_ceil(rows * 2);
    let mut out = Vec::new();
    for (n, part) in list.chunks(rows * 2).enumerate() {
        let mut s = Sheet::new();
        let top = PAGE.1 - EDGE;
        s.text(pt(EDGE, top - 5.0), 4.2, &format!("{}: knives and rules", project.name));
        s.text(
            pt(EDGE, top - 10.0),
            TEXT,
            &format!("Page {} of {count}. Seen from above, as in the dieboard drawing. Sizes in mm, in the middle of the steel.", n + 1),
        );
        for (k, piece) in part.iter().enumerate() {
            let corner = pt(EDGE + (k % 2) as f64 * CELL.0, top - HEAD - (k / 2 + 1) as f64 * CELL.1);
            cell(&mut s, corner, n * rows * 2 + k + 1, piece);
        }
        out.push(Made { w: PAGE.0, h: PAGE.1, objects: s.out });
    }
    out
}

fn cell(s: &mut Sheet, at: tayya_geom::P2, number: usize, piece: &Steel) {
    let (w, h) = CELL;
    s.rect(at.x, at.y, w, h);
    s.text(at + pt(2.5, h - 6.5), 4.2, &number.to_string());
    s.text(at + pt(14.0, h - 6.0), TEXT, &format!("{}, {} pt", piece.name, show(piece.pt, 2)));
    let pieces = if piece.count == 1 { "1 piece".into() } else { format!("{} pieces", piece.count) };
    let much = format!("{pieces} of {} mm", show(piece.len, 1));
    s.text(at + pt(w - 2.5 - tayya_text::width(&much, TEXT), h - 6.0), TEXT, &much);

    let words = [steps(piece), if piece.bridges.is_empty() { String::new() } else { format!("Bridges at {}", bridges(piece)) }];
    let lines: Vec<String> = words.iter().flat_map(|t| broken(t, w - 5.0, TEXT)).take(7).collect();
    let below = lines.len() as f64 * 4.0 + 3.0;
    for (i, l) in lines.iter().enumerate() {
        s.text(at + pt(2.5, below - 4.0 - i as f64 * 4.0), TEXT, l);
    }

    let b = piece.shape.iter().fold(BBox::EMPTY, |b, c| b.union(c.bbox()));
    let (rw, rh) = (w - 12.0, h - below - 12.0);
    let k = (rw / b.w().max(1.0)).min(rh / b.h().max(1.0)).min(1.0);
    let place = Xf::translate(-b.center()).then(Xf::scale(k, k)).then(Xf::translate(at + pt(w / 2.0, below + 1.0 + rh / 2.0)));
    s.out.extend(piece.shape.iter().map(|c| Object { layer: Layer::Annotation, ..Object::curve(piece.style, c.transform(&place)) }));
    if !piece.closed {
        // The start, from where the steps are counted.
        let start = place.apply(piece.shape[0].start());
        s.out.push(Object { layer: Layer::Annotation, ..Object::curve(style::ANNOTATION, tayya_geom::Curve::circle(start, 1.0)) });
    }
}

/// Text in lines that fit, broken after a comma.
fn broken(text: &str, room: f64, size: f64) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        match out.last_mut() {
            Some(l) if tayya_text::width(&format!("{l} {word}"), size) <= room => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.into()),
        }
    }
    out
}
