//! Text as outlines of the built-in fonts, so it looks the same everywhere. Latin letters and
//! digits come from Geist, and Arabic letters from Noto Sans Arabic or Somar Sans (see `build.rs`),
//! joined and in the right order. What those don't have comes from Inter and Noto Sans Arabic.

use ab_glyph::{Font, FontRef, GlyphId, OutlineCurve};
use std::ops::Range;
use std::sync::OnceLock;
use tayya_geom::{pt, Curve, Xf, P2};

pub static LATIN: &[u8] = include_bytes!("../assets/Geist-Regular.ttf");
pub static ARABIC: &[u8] = include_bytes!(env!("ARABIC_FONT"));
pub static ARABIC_STRONG: &[u8] = include_bytes!(env!("ARABIC_STRONG_FONT"));
pub const ARABIC_NAME: &str = env!("ARABIC_FONT_NAME");
/// For letters and signs that the first two don't have: some Greek, Persian, the keys of a Mac.
pub static MORE_LATIN: &[u8] = include_bytes!("../assets/Inter-Regular.otf");
pub static MORE_ARABIC: &[u8] = include_bytes!("../assets/NotoSansArabic-Regular.ttf");

/// Height of a capital letter for a text of height 1. CAD files give text sizes this way.
pub const CAPITAL: f64 = 0.817;
/// The usual "font size" for a text of height 1. A capital of Geist is 0.71 of it.
pub const FONT_SIZE: f64 = CAPITAL / 0.71;
/// From one line of text to the next, for a text of height 1.
pub const LINE_STEP: f64 = 1.4;

/// A font, ready to draw letters and to join them.
struct Face {
    draw: FontRef<'static>,
    join: harfrust::Font,
    /// Font units to a text of height 1.
    k: f64,
}

/// Latin, Arabic, and then the ones that help out for each.
fn faces() -> &'static [Face; 4] {
    static F: OnceLock<[Face; 4]> = OnceLock::new();
    F.get_or_init(|| {
        [LATIN, ARABIC, MORE_LATIN, MORE_ARABIC].map(|data| {
            let draw = FontRef::try_from_slice(data).expect("the built-in font is valid");
            let join = harfrust::Font::new(harfrust::font::Blob::from(data), 0).expect("the built-in font is valid");
            // All fonts are drawn at the same size of the em square.
            let k = FONT_SIZE / f64::from(draw.units_per_em().unwrap_or(1000.0));
            Face { draw, join, k }
        })
    })
}

/// Letters that are written from right to left in the Arabic font.
pub fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// The pieces of a line in the order in which they stand from left to right, as places of
/// characters. None when the line has no Arabic, so its order is the usual one.
pub fn pieces(line: &[char]) -> Option<Vec<Range<usize>>> {
    order(line, None)
}

/// The same for a line of an Arabic text, also when it starts with another word: "PDF للمطبعة".
pub fn arabic_pieces(line: &[char]) -> Option<Vec<Range<usize>>> {
    order(line, Some(unicode_bidi::Level::rtl()))
}

/// Brackets open towards the text in them, so in Arabic their pictures change places. The programs
/// that draw letters don't do that by themselves. `arabic` is for a line of an Arabic text.
pub fn turn_brackets(line: &str, arabic: bool) -> String {
    const PAIRS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('«', '»'), ('<', '>')];
    let other = |c: char| PAIRS.iter().find_map(|p| (p.0 == c).then_some(p.1).or((p.1 == c).then_some(p.0)));
    if !line.chars().any(is_arabic) || !line.chars().any(|c| other(c).is_some()) {
        return line.to_string();
    }
    let info = unicode_bidi::BidiInfo::new(line, arabic.then(unicode_bidi::Level::rtl));
    line.char_indices().map(|(i, c)| other(c).filter(|_| info.levels[i].is_rtl()).unwrap_or(c)).collect()
}

fn order(line: &[char], base: Option<unicode_bidi::Level>) -> Option<Vec<Range<usize>>> {
    if !line.iter().any(|c| is_arabic(*c)) {
        return None;
    }
    let text: String = line.iter().collect();
    let bytes: Vec<usize> = text.char_indices().map(|x| x.0).chain([text.len()]).collect();
    let place = |b: usize| bytes.partition_point(|x| *x < b);
    let info = unicode_bidi::BidiInfo::new(&text, base);
    let mut out = vec![];
    for para in &info.paragraphs {
        let (levels, runs) = info.visual_runs(para, para.range.clone());
        for run in runs {
            let range = place(run.start)..place(run.end);
            let parts = split(&line[range.clone()]).into_iter().map(|p| p.start + range.start..p.end + range.start);
            if levels[run.start].is_rtl() {
                out.extend(parts.rev());
            } else {
                out.extend(parts);
            }
        }
    }
    Some(out)
}

/// Cuts where the font changes. Signs between Arabic words stand alone, so they can change places.
fn split(line: &[char]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    for (i, c) in line.iter().enumerate() {
        match out.last_mut() {
            Some(l)
                if (is_arabic(*c) && is_arabic(line[l.start]))
                    || (c.is_alphanumeric() && line[l.start].is_alphanumeric() && !is_arabic(*c) && !is_arabic(line[l.start])) =>
            {
                l.end = i + 1
            }
            _ => out.push(i..i + 1),
        }
    }
    out
}

/// The font for a letter, as its place in `faces`.
fn face_of(c: char) -> usize {
    let first = usize::from(is_arabic(c));
    let has = |f: usize| faces()[f].draw.glyph_id(c) != GlyphId(0);
    if c.is_whitespace() || has(first) || !has(first + 2) {
        first
    } else {
        first + 2
    }
}

/// Cuts a piece where its font changes. Arabic words stay whole, because their letters join.
fn by_font(chars: &[char], r: Range<usize>) -> Vec<(usize, Range<usize>)> {
    if is_arabic(chars[r.start]) {
        return vec![(chars[r.clone()].iter().map(|c| face_of(*c)).max().unwrap_or(1), r)];
    }
    let mut out: Vec<(usize, Range<usize>)> = vec![];
    for i in r {
        let f = face_of(chars[i]);
        match out.last_mut() {
            Some(l) if l.0 == f => l.1.end = i + 1,
            _ => out.push((f, i..i + 1)),
        }
    }
    out
}

struct Letter {
    face: usize,
    id: GlyphId,
    at: P2,
}

/// Letters of one line for a text of height 1, and the width of the line.
fn line_up(line: &str) -> (Vec<Letter>, f64) {
    let line = &*turn_brackets(line, false);
    let chars: Vec<char> = line.chars().collect();
    let order = pieces(&chars).unwrap_or_else(|| std::iter::once(0..chars.len()).filter(|r| !r.is_empty()).collect());
    let (mut out, mut x) = (vec![], 0.0);
    for (face, r) in order.into_iter().flat_map(|r| by_font(&chars, r)) {
        let text: String = chars[r].iter().collect();
        let f = &faces()[face];
        let mut b = harfrust::Buffer::new();
        b.push_str(&text);
        b.guess_segment_properties();
        if harfrust::shape(&harfrust::ShaperFont::new(&f.join), &mut b, harfrust::ShapeOptions::new()).is_err() {
            continue;
        }
        for (i, p) in b.glyph_infos().iter().zip(b.glyph_positions()) {
            out.push(Letter { face, id: GlyphId(i.glyph_id as u16), at: pt(x + f64::from(p.x_offset) * f.k, f64::from(p.y_offset) * f.k) });
            x += f64::from(p.x_advance) * f.k;
        }
    }
    (out, x)
}

/// Width of one line of text.
pub fn width(text: &str, height: f64) -> f64 {
    line_up(text).1 * height
}

/// Closed outlines of all letters. The text starts at `at`, or has its middle there when `centered`.
pub fn outlines(text: &str, at: P2, height: f64, angle: f64, centered: bool) -> Vec<Vec<Curve>> {
    let place = Xf::scale(height, height).then(Xf::rotate(angle)).then(Xf::translate(at));
    let mut out = Vec::new();
    for (row, line) in text.lines().enumerate() {
        let (letters, width) = line_up(line);
        let start = pt(if centered { -width / 2.0 } else { 0.0 }, -(row as f64) * LINE_STEP);
        for l in letters {
            let f = &faces()[l.face];
            if let Some(o) = f.draw.outline(l.id) {
                let to = |p: ab_glyph::Point| place.apply(start + l.at + pt(f64::from(p.x), f64::from(p.y)) * f.k);
                out.extend(contours(&o.curves, to));
            }
        }
    }
    out
}

/// A line of text painted at `size` pixels: how much of each pixel is covered, row by row, with
/// the width and height of the picture. The text starts at x 0, its base line at 1.2 times the size.
pub fn paint(line: &str, size: f64) -> (Vec<f32>, usize, usize) {
    let (letters, width) = line_up(line);
    let (w, h) = (((width * size).ceil() as usize + 2).min(8192), (size * 1.75).ceil() as usize + 2);
    let mut cover = vec![0f32; w * h];
    for l in letters {
        let f = &faces()[l.face];
        // The drawing library measures a font by its height, not by its em square.
        let scale = (size * f.k * f64::from(f.draw.height_unscaled())) as f32;
        let g = l.id.with_scale_and_position(scale, ab_glyph::point((l.at.x * size) as f32, (size * 1.2 - l.at.y * size) as f32));
        if let Some(o) = f.draw.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|x, y, c| {
                let (px, py) = (x as f32 + b.min.x, y as f32 + b.min.y);
                if px >= 0.0 && py >= 0.0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    cover[i] = (cover[i] + c).min(1.0);
                }
            });
        }
    }
    (cover, w, h)
}

/// Splits the curves of one letter into closed loops.
fn contours(curves: &[OutlineCurve], to: impl Fn(ab_glyph::Point) -> P2) -> Vec<Vec<Curve>> {
    let mut out: Vec<Vec<Curve>> = Vec::new();
    for c in curves {
        let c = match *c {
            OutlineCurve::Line(a, b) => Curve::line(to(a), to(b)),
            OutlineCurve::Quad(a, m, b) => quad(to(a), to(m), to(b)),
            OutlineCurve::Cubic(a, m, n, b) => Curve::Bezier { p: [to(a), to(m), to(n), to(b)] },
        };
        // Letters end with a line of no length back to their start.
        if c.start().near(c.end(), 1e-9) && matches!(c, Curve::Line { .. }) {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.last().is_some_and(|e| e.end().near(c.start(), 1e-9)) && !l[0].start().near(c.start(), 1e-9) => l.push(c),
            _ => out.push(vec![c]),
        }
    }
    out
}

/// A curve with one middle control point, written with two.
pub fn quad(a: P2, m: P2, b: P2) -> Curve {
    Curve::Bezier { p: [a, a.lerp(m, 2.0 / 3.0), b.lerp(m, 2.0 / 3.0), b] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::BBox;

    fn bounds(o: &[Vec<Curve>]) -> BBox {
        o.iter().flatten().fold(BBox::EMPTY, |b, c| b.union(c.bbox()))
    }

    #[test]
    fn capitals_have_the_stated_height_and_o_has_a_hole() {
        let h = outlines("H", pt(0.0, 0.0), 10.0, 0.0, false);
        assert!((bounds(&h).h() - 10.0 * CAPITAL).abs() < 0.02);
        assert_eq!(outlines("O", pt(0.0, 0.0), 10.0, 0.0, false).len(), 2);
    }

    #[test]
    fn centered_text_has_its_middle_at_the_point() {
        let b = bounds(&outlines("HH", pt(50.0, 0.0), 5.0, 0.0, true));
        assert!((b.center().x - 50.0).abs() < 0.05);
    }

    #[test]
    fn arabic_letters_join() {
        // Joined letters are narrower than the same letters standing alone.
        let alone: f64 = "علبة".chars().map(|c| width(&c.to_string(), 10.0)).sum();
        assert!(width("علبة", 10.0) < alone * 0.9);
    }

    #[test]
    fn letters_the_main_fonts_lack_come_from_the_others() {
        let face = |t: &str| line_up(t).0.iter().map(|l| l.face).collect::<Vec<_>>();
        assert_eq!(face("A⌘"), [0, 2]);
        assert!(face("علبة").iter().all(|f| *f == 1));
        // Noto Sans Arabic has these letters itself.
        let pashto = if ARABIC_NAME == "Noto Sans Arabic" { 1 } else { 3 };
        assert!(face("ټوپی").iter().all(|f| *f == pashto));
        // Digits stay the same ones inside Arabic text.
        assert_eq!(face("مقاس 12")[..2], [0, 0]);
    }

    #[test]
    fn brackets_open_towards_their_text() {
        assert_eq!(turn_brackets("عرض المشكلات (7)", true), "عرض المشكلات )7(");
        assert_eq!(turn_brackets("اكتب «6 كب كيك» هنا", true), "اكتب »6 كب كيك« هنا");
        assert_eq!(turn_brackets("Box (small) علبة", false), "Box (small) علبة");
        assert_eq!(turn_brackets("plain (text)", true), "plain (text)");
    }

    #[test]
    fn arabic_words_run_from_right_to_left() {
        let c = |t: &str| t.chars().collect::<Vec<_>>();
        let show = |t: &str| {
            let l = c(t);
            pieces(&l).map(|p| p.into_iter().map(|r| l[r].iter().collect::<String>()).collect::<Vec<_>>())
        };
        assert_eq!(show("Front 12"), None);
        assert_eq!(show("علبة شاي").unwrap(), ["شاي", " ", "علبة"]);
        // Numbers and Latin words keep their own direction.
        assert_eq!(show("مقاس 120 مم").unwrap(), ["مم", " ", "120", " ", "مقاس"]);
        assert_eq!(show("Tea شاي box").unwrap(), ["Tea", " ", "شاي", " ", "box"]);
    }
}
