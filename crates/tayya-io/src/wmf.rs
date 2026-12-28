//! Reads old Windows pictures (WMF), as found in clip art and old Office files.
//! The numbers of a record stand backwards: Y before X, and the bottom right before the top left.

use crate::emf::{arc, around, joined, middle, round};
use crate::guess::Look;
use crate::sink::Sink;
use crate::Imported;
use tayya_geom::{pt, Curve, Xf, P2};

/// The first bytes of a picture that says how big it is.
const SIZED: [u8; 4] = [0xd7, 0xcd, 0xc6, 0x9a];
const INCH: f64 = 25.4;

pub fn is_wmf(data: &[u8]) -> bool {
    data.starts_with(&SIZED) || data.starts_with(&[1, 0, 9, 0]) || data.starts_with(&[2, 0, 9, 0])
}

#[derive(Clone, Copy)]
enum Thing {
    /// Colour, and whether it is dashed. `None` draws nothing.
    Pen(Option<([u8; 3], bool)>),
    Brush(Option<[u8; 3]>),
    /// Fonts and others that make no lines. They still take a number.
    Other,
}

#[derive(Clone)]
struct State {
    look: Look,
    pen: bool,
    brush: Option<[u8; 3]>,
    at: P2,
    /// Where the window starts, and its size. A size below nothing turns the picture round.
    start: P2,
    size: P2,
    /// Millimetres in a unit, for pictures drawn in real sizes. There Y goes up.
    unit: Option<f64>,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let word = |at: usize| data.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let int = |at: usize| f64::from(word(at) as i16);
    let long = |at: usize| u32::from(word(at)) | u32::from(word(at + 2)) << 16;
    let color = |at: usize| std::array::from_fn(|i| data.get(at + i).copied().unwrap_or(0));

    let sized = data.starts_with(&SIZED);
    // How many units make an inch. Without it, a unit is a pixel of the usual screen.
    let inch = if sized { f64::from(word(14).max(1)) } else { 96.0 };
    let mut at = if sized { 22 } else { 0 };
    at += usize::from(word(at + 2)) * 2;

    let mut sink = Sink::default();
    let mut s = State { look: Look::default(), pen: true, brush: Some([255; 3]), at: P2::default(), start: P2::default(), size: pt(1.0, 1.0), unit: None };
    s.look.color = Some([0; 3]);
    let mut saved: Vec<State> = Vec::new();
    // Each new thing takes the lowest number that is free.
    let mut things: Vec<Option<Thing>> = Vec::new();
    while at + 6 <= data.len() && !sink.full {
        let (len, kind) = (long(at) as usize * 2, word(at + 4));
        if len < 6 || kind == 0 {
            break;
        }
        let b = at + 6;
        let end = at.saturating_add(len).min(data.len());
        at = end;
        // The pair of numbers at a place, with Y in front.
        let yx = |i: usize| pt(int(b + i * 2 + 2), int(b + i * 2));
        let points = |from: usize, n: usize| (0..n).map(|i| from + i * 4).take_while(|p| p + 4 <= end).map(|p| pt(int(p), int(p + 2))).collect::<Vec<P2>>();
        let box_at = |i: usize| {
            let (low, top) = (yx(i), yx(i + 2));
            [top.x, top.y, low.x, low.y]
        };
        let up = s.unit.is_some() || s.size.y < 0.0;
        // Lines, and areas with an edge.
        let (mut lines, mut areas): (Vec<Vec<Curve>>, Vec<Vec<Curve>>) = (vec![], vec![]);
        match kind {
            0x0103 => {
                s.unit = match word(b) {
                    2 => Some(0.1),
                    3 => Some(0.01),
                    4 => Some(INCH / 100.0),
                    5 => Some(INCH / 1000.0),
                    6 => Some(INCH / 1440.0),
                    _ => None,
                }
            }
            0x020b => s.start = yx(0),
            0x020c => s.size = yx(0),
            0x020f => s.start = s.start + yx(0),
            0x001e => saved.push(s.clone()),
            0x0127 => {
                let back = (-(int(b) as i64)).clamp(1, saved.len().max(1) as i64);
                for _ in 0..back {
                    s = saved.pop().unwrap_or(s);
                }
            }
            0x02fa => {
                let style = word(b) & 15;
                add(&mut things, Thing::Pen((style != 5).then_some((color(b + 6), style != 0 && style != 6))));
            }
            0x02fc => add(&mut things, Thing::Brush((word(b) != 1).then_some(color(b + 2)))),
            0x02fb | 0x00f7 | 0x06ff => add(&mut things, Thing::Other),
            0x01f9 | 0x0142 => add(&mut things, Thing::Brush(Some([128; 3]))),
            0x01f0 => {
                if let Some(t) = things.get_mut(usize::from(word(b))) {
                    *t = None;
                }
            }
            0x012d => match things.get(usize::from(word(b))) {
                Some(Some(Thing::Pen(p))) => {
                    s.pen = p.is_some();
                    if let Some((c, dashed)) = p {
                        (s.look.color, s.look.dashed) = (Some(*c), *dashed);
                    }
                }
                Some(Some(Thing::Brush(c))) => s.brush = *c,
                _ => {}
            },
            0x0214 => s.at = yx(0),
            0x0213 => {
                lines.push(vec![Curve::line(s.at, yx(0))]);
                s.at = yx(0);
            }
            0x0325 => lines.push(joined(&points(b + 2, word(b).into()))),
            0x0324 => areas.push(around(&points(b + 2, word(b).into()))),
            0x0538 => {
                let n = usize::from(word(b));
                let mut from = b + 2 + n * 2;
                for i in 0..n {
                    let k = usize::from(word(b + 2 + i * 2));
                    areas.push(around(&points(from, k)));
                    from += k * 4;
                }
            }
            0x041b | 0x061c => {
                let [l, t, r, d] = box_at(if kind == 0x061c { 2 } else { 0 });
                areas.push(if kind == 0x041b { around(&[pt(l, t), pt(r, t), pt(r, d), pt(l, d)]) } else { soft_box([l, t, r, d], yx(0)) });
            }
            0x0418 => areas.push(round(&box_at(0))),
            0x0817 | 0x081a | 0x0830 => {
                let sides = box_at(4);
                let mut v = arc(&sides, yx(2), yx(0), up);
                if let (Some(a), Some(z)) = (v.first().map(Curve::start), v.last().map(Curve::end)) {
                    match kind {
                        0x0817 => {}
                        0x081a => v.extend([Curve::line(z, middle(&sides)), Curve::line(middle(&sides), a)]),
                        _ => v.push(Curve::line(z, a)),
                    }
                }
                if kind == 0x0817 { &mut lines } else { &mut areas }.push(v);
            }
            0x0521 | 0x0a32 => sink.skip("text"),
            0x0922 | 0x0b23 | 0x0940 | 0x0b41 | 0x0f43 | 0x0d33 => sink.skip("picture"),
            _ => {}
        }
        let k = s.unit.unwrap_or(INCH / inch);
        let turned = |v: f64, other: bool| if (v < 0.0) != other { -k } else { k };
        // Millimetres, with Y going up.
        let m = Xf { a: turned(s.size.x, false), b: 0.0, c: 0.0, d: if s.unit.is_some() { k } else { turned(s.size.y, true) }, e: 0.0, f: 0.0 };
        let m = Xf::translate(pt(-s.start.x, -s.start.y)).then(m);
        for (shape, area) in lines.into_iter().map(|l| (l, false)).chain(areas.into_iter().map(|a| (a, true))) {
            let placed: Vec<Curve> = shape.iter().filter(|c| c.len() > 0.0).flat_map(|c| c.transform_any(&m)).collect();
            if s.pen {
                placed.iter().for_each(|c| sink.curve(&s.look, *c));
            } else if let (true, Some(c)) = (area, s.brush) {
                sink.fill(&Look { color: Some(c), ..s.look.clone() }, &placed);
            }
        }
    }
    let k = scale.map_or(1.0, |v| v * inch / INCH);
    sink.finish(&Xf::scale(k, k))
}

fn add(things: &mut Vec<Option<Thing>>, t: Thing) {
    match things.iter_mut().find(|x| x.is_none()) {
        Some(free) => *free = Some(t),
        None => things.push(Some(t)),
    }
}

/// A box with round corners. `size` is that of the ellipse in its corners.
fn soft_box([l, t, r, d]: [f64; 4], size: P2) -> Vec<Curve> {
    let (l, r, t, d) = (l.min(r), l.max(r), t.min(d), t.max(d));
    let (x, y) = ((size.x.abs() / 2.0).min((r - l) / 2.0), (size.y.abs() / 2.0).min((d - t) / 2.0));
    let corner = |cx: f64, cy: f64, start: f64| {
        let q = std::f64::consts::FRAC_PI_2;
        Curve::Arc { c: P2::default(), r: 1.0, start: start * q, sweep: q }.transform_any(&Xf { a: x, b: 0.0, c: 0.0, d: y, e: cx, f: cy })
    };
    let mut v = vec![Curve::line(pt(l + x, t), pt(r - x, t))];
    v.extend(corner(r - x, t + y, 3.0));
    v.push(Curve::line(pt(r, t + y), pt(r, d - y)));
    v.extend(corner(r - x, d - y, 0.0));
    v.push(Curve::line(pt(r - x, d), pt(l + x, d)));
    v.extend(corner(l + x, d - y, 1.0));
    v.push(Curve::line(pt(l, d - y), pt(l, t + y)));
    v.extend(corner(l + x, t + y, 2.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::BBox;
    use tayya_model::style::{CREASING, CUTTING};

    /// A picture with 1000 units in an inch. Each record is its number and its words.
    fn file(records: &[(u16, &[i16])]) -> Vec<u8> {
        let mut d = SIZED.to_vec();
        [0u16, 0, 0, 4000, 4000, 1000, 0, 0, 0].iter().for_each(|v| d.extend(v.to_le_bytes()));
        [1u16, 9, 0x300, 0, 0, 4, 0, 0, 0].iter().for_each(|v| d.extend(v.to_le_bytes()));
        for (kind, words) in records.iter().chain(&[(0u16, &[] as &[i16])]) {
            d.extend((3 + words.len() as u32).to_le_bytes());
            d.extend(kind.to_le_bytes());
            words.iter().for_each(|v| d.extend(v.to_le_bytes()));
        }
        d
    }
    fn size(i: &Imported, style: u16) -> BBox {
        i.objects.iter().filter(|o| o.style == style).fold(BBox::EMPTY, |b, o| b.union(o.bbox()))
    }
    const RED: i16 = 0x00ff;
    const GREEN: i16 = 0x0080u16.swap_bytes() as i16;

    #[test]
    fn lines_have_their_size_colour_and_direction() {
        let d = file(&[
            (0x020b, &[0, 0]),
            (0x020c, &[4000, 4000]),
            (0x02fa, &[0, 1, 0, RED, 0]),
            (0x02fa, &[0, 1, 0, GREEN, 0]),
            (0x012d, &[0]),
            // The outline: bottom, right, top, left.
            (0x041b, &[2000, 3000, 0, 0]),
            (0x012d, &[1]),
            (0x0214, &[1000, 0]),
            (0x0213, &[1000, 3000]),
            // The red pen goes, and a new one takes its number.
            (0x01f0, &[0]),
            (0x02fa, &[5, 1, 0, RED, 0]),
            (0x012d, &[0]),
            (0x0325, &[2, 0, 0, 9000, 9000]),
        ]);
        assert!(is_wmf(&d));
        let i = read(&d, None).unwrap();
        let (cut, crease) = (size(&i, CUTTING), size(&i, CREASING));
        assert!((cut.w() - 76.2).abs() < 0.01 && (cut.h() - 50.8).abs() < 0.01, "{cut:?}");
        assert!((crease.w() - 76.2).abs() < 0.01 && (cut.max.y - crease.max.y - 25.4).abs() < 0.01, "{crease:?}");
        assert_eq!(i.objects.len(), 5, "a pen that draws nothing draws nothing");
    }

    #[test]
    fn round_things_are_round_and_quarters_are_on_the_right_side() {
        // From the right of the circle to its top, against the clock.
        let d = file(&[(0x020c, &[4000, 4000]), (0x0817, &[0, 1000, 1000, 2000, 2000, 2000, 0, 0])]);
        let b = size(&read(&d, None).unwrap(), CUTTING);
        assert!((b.w() - 25.4).abs() < 0.01 && (b.h() - 25.4).abs() < 0.01 && (b.min.x - 25.4).abs() < 0.01 && b.max.y.abs() < 0.01, "{b:?}");
        let d = file(&[(0x020c, &[4000, 4000]), (0x061c, &[400, 400, 2000, 3000, 0, 0]), (0x0418, &[2000, 3000, 0, 0])]);
        let i = read(&d, None).unwrap();
        let b = size(&i, CUTTING);
        assert!((b.w() - 76.2).abs() < 0.01 && (b.h() - 50.8).abs() < 0.01, "{b:?}");
    }

    #[test]
    fn broken_files_are_told() {
        assert!(read(&SIZED, None).is_err());
        let d = file(&[(0x041b, &[2000, 3000, 0, 0])]);
        for n in 0..d.len() {
            let _ = read(&d[..n], None);
        }
    }
}
