//! Braille for medicine boxes, in English and Arabic letters without contractions.
//! Sizes follow Marburg Medium, the usual one for cartons: dots 2.5 mm apart, letters 6 mm and
//! lines 10 mm apart. Capitals are written as small letters, as is usual on cartons.

use tayya_geom::{pt, P2};

/// Distance between the dots of one letter, in mm.
pub const PITCH: f64 = 2.5;
/// Room that dots need to the next cut or crease, in mm.
pub const FREE: f64 = 8.0;
/// Between letters, between lines, and across a dot. All for a pitch of 1.
const LETTER: f64 = 2.4;
const LINE: f64 = 4.0;
const DOT: f64 = 0.64;

/// The dots of one letter: bit 0 is dot 1, bit 5 is dot 6.
type Cell = u8;

const NUMBER: &str = "3456";
/// Comes between a number and one of the letters a to j, which look like digits.
const LETTERS_AGAIN: &str = "56";
/// Shadda. Braille writes it in front of the letter.
const DOUBLE: char = '\u{0651}';

const LATIN: &[(char, &str)] = &[
    ('a', "1"),
    ('b', "12"),
    ('c', "14"),
    ('d', "145"),
    ('e', "15"),
    ('f', "124"),
    ('g', "1245"),
    ('h', "125"),
    ('i', "24"),
    ('j', "245"),
    ('k', "13"),
    ('l', "123"),
    ('m', "134"),
    ('n', "1345"),
    ('o', "135"),
    ('p', "1234"),
    ('q', "12345"),
    ('r', "1235"),
    ('s', "234"),
    ('t', "2345"),
    ('u', "136"),
    ('v', "1236"),
    ('w', "2456"),
    ('x', "1346"),
    ('y', "13456"),
    ('z', "1356"),
];

const ARABIC: &[(char, &str)] = &[
    ('ا', "1"),
    ('ب', "12"),
    ('ت', "2345"),
    ('ث', "1456"),
    ('ج', "245"),
    ('ح', "156"),
    ('خ', "1346"),
    ('د', "145"),
    ('ذ', "2346"),
    ('ر', "1235"),
    ('ز', "1356"),
    ('س', "234"),
    ('ش', "146"),
    ('ص', "12346"),
    ('ض', "1246"),
    ('ط', "23456"),
    ('ظ', "123456"),
    ('ع', "12356"),
    ('غ', "126"),
    ('ف', "124"),
    ('ق', "12345"),
    ('ك', "13"),
    ('ل', "123"),
    ('م', "134"),
    ('ن', "1345"),
    ('ه', "125"),
    ('و', "2456"),
    ('ي', "24"),
    ('ى', "135"),
    ('ة', "16"),
    ('ء', "3"),
    ('أ', "34"),
    ('إ', "46"),
    ('آ', "345"),
    ('ؤ', "1256"),
    ('ئ', "13456"),
    ('\u{064E}', "2"),
    ('\u{064F}', "136"),
    ('\u{0650}', "15"),
    ('\u{064B}', "23"),
    ('\u{064C}', "26"),
    ('\u{064D}', "35"),
    ('\u{0652}', "25"),
    (DOUBLE, "6"),
    ('،', "5"),
    ('؛', "56"),
    ('؟', "236"),
];

/// Signs that are the same in both, and those that differ: English first.
const SIGNS: &[(char, &str)] = &[('.', "256"), ('!', "235"), ('-', "36"), ('\'', "3"), ('/', "34"), ('&', "12346 4"), (',', "2")];
const ENGLISH_SIGNS: &[(char, &str)] = &[(':', "25"), (';', "23"), ('?', "236"), ('(', "5 126"), (')', "5 345"), ('+', "5 235")];
const ARABIC_SIGNS: &[(char, &str)] = &[(':', "5 2"), ('(', "236"), (')', "356"), ('+', "56 235")];

fn find(list: &[(char, &'static str)], c: char) -> Option<&'static str> {
    list.iter().find(|x| x.0 == c).map(|x| x.1)
}

/// The cells of dots like "5 126".
fn cells_of(dots: &str) -> impl Iterator<Item = Cell> + '_ {
    dots.split(' ').map(|d| d.bytes().fold(0, |c, b| c | 1 << (b - b'1')))
}

fn digit(c: char) -> Option<usize> {
    let from = |zero: char| (c as usize).checked_sub(zero as usize).filter(|d| *d < 10);
    from('0').or_else(|| from('٠'))
}

pub fn is_arabic(text: &str) -> bool {
    text.chars().any(|c| ('\u{0620}'..='\u{064A}').contains(&c))
}

/// One line of text as cells. 0 is a space.
fn line(text: &str) -> Result<Vec<Cell>, String> {
    let arabic = is_arabic(text);
    let mut c: Vec<char> = text.trim_end().to_lowercase().chars().filter(|c| *c != '\u{0640}').collect();
    // Shadda goes in front of the letter it belongs to.
    for i in 1..c.len() {
        if c[i] == DOUBLE {
            c.swap(i - 1, i);
        }
    }
    let mut out = Vec::new();
    let mut counting = false;
    let mut i = 0;
    while i < c.len() {
        let (x, next) = (c[i], c.get(i + 1).copied());
        if let Some(d) = digit(x) {
            if !counting {
                out.extend(cells_of(NUMBER));
            }
            counting = true;
            // 1 to 9 and 0 look like a to j.
            out.extend(cells_of(LATIN[(d + 9) % 10].1));
        } else if x == ' ' || x == '\t' {
            counting = false;
            out.push(0);
        } else if x == 'ل' && next == Some('ا') {
            counting = false;
            out.extend(cells_of("1236"));
            i += 1;
        } else {
            let own = if arabic { ARABIC_SIGNS } else { ENGLISH_SIGNS };
            let letter = find(LATIN, x).or_else(|| find(ARABIC, x));
            let Some(dots) = letter.or_else(|| find(own, x)).or_else(|| find(SIGNS, x)) else {
                return Err(match x {
                    '%' => "Write % in letters. Braille on boxes has no fixed sign for it.".into(),
                    _ => format!("There is no braille sign for \"{x}\" here"),
                });
            };
            // A number goes on after a point or a comma, as in 2.5
            let inside = matches!(x, '.' | ',') && next.is_some_and(|n| digit(n).is_some());
            if counting && !inside {
                if letter.is_some() && LATIN[..10].iter().any(|l| l.1 == dots) {
                    out.extend(cells_of(LETTERS_AGAIN));
                }
                counting = false;
            }
            out.extend(cells_of(dots));
        }
        i += 1;
    }
    Ok(out)
}

/// The text as braille signs of Unicode, to compare with other programs.
pub fn signs(text: &str) -> Result<String, String> {
    let lines: Result<Vec<String>, String> =
        text.lines().map(|l| Ok(line(l)?.into_iter().filter_map(|c| char::from_u32(0x2800 + u32::from(c))).collect())).collect();
    Ok(lines?.join("\n"))
}

/// Dots of a text and how large they are. (0, 0) is the lower left corner of the whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dots {
    pub at: Vec<P2>,
    pub radius: f64,
    pub size: [f64; 2],
}

/// Where the dots go. Arabic braille also runs from left to right.
pub fn dots(text: &str, pitch: f64) -> Result<Dots, String> {
    let lines: Vec<Vec<Cell>> = text.lines().map(line).collect::<Result<_, _>>()?;
    let radius = pitch * DOT / 2.0;
    let mut out = Dots { at: vec![], radius, size: size(lines.iter().map(Vec::len).max().unwrap_or(0), lines.len(), pitch) };
    for (row, cells) in lines.iter().enumerate() {
        for (col, cell) in cells.iter().enumerate() {
            for k in (0..6).filter(|k| cell >> k & 1 == 1) {
                let x = col as f64 * LETTER + f64::from(k / 3);
                let y = row as f64 * LINE + f64::from(k % 3);
                out.at.push(pt(radius + x * pitch, out.size[1] - radius - y * pitch));
            }
        }
    }
    if out.at.is_empty() {
        return Err("Type the text for the braille".into());
    }
    Ok(out)
}

fn size(letters: usize, lines: usize, pitch: f64) -> [f64; 2] {
    let of = |n: usize, step: f64, own: f64| (n.max(1) as f64 - 1.0) * step + own + DOT;
    [of(letters, LETTER, 1.0) * pitch, of(lines, LINE, 2.0) * pitch]
}

/// The size of a text, also while something in it is still wrong.
pub fn room(text: &str, pitch: f64) -> [f64; 2] {
    dots(text, pitch).map(|d| d.size).unwrap_or_else(|_| size(text.lines().map(|l| l.chars().count()).max().unwrap_or(1), text.lines().count(), pitch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_text_and_numbers() {
        assert_eq!(signs("Panadol 500 mg").unwrap(), "⠏⠁⠝⠁⠙⠕⠇⠀⠼⠑⠚⠚⠀⠍⠛");
        // The letter sign only comes where a letter could be read as a digit.
        assert_eq!(signs("1a").unwrap(), "⠼⠁⠰⠁");
        assert_eq!(signs("5mg").unwrap(), "⠼⠑⠍⠛");
        assert_eq!(signs("2.5 ml").unwrap(), "⠼⠃⠲⠑⠀⠍⠇");
        assert_eq!(signs("vitamin c-3").unwrap(), "⠧⠊⠞⠁⠍⠊⠝⠀⠉⠤⠼⠉");
    }

    #[test]
    fn arabic_text() {
        assert_eq!(signs("بنادول").unwrap(), "⠃⠝⠁⠙⠕⠇".replace('⠕', "⠺"));
        assert_eq!(signs("٥٠٠ مجم").unwrap(), "⠼⠑⠚⠚⠀⠍⠚⠍");
        // Lam and alef share one cell, and shadda stands before its letter.
        assert_eq!(signs("سلام").unwrap(), "⠎⠧⠍");
        assert_eq!(signs("حبّة").unwrap(), "⠱⠠⠃⠡");
        assert_eq!(signs("أقراص").unwrap(), "⠌⠟⠗⠁⠯");
    }

    #[test]
    fn dots_have_the_usual_distances() {
        let d = dots("ab\nl", PITCH).unwrap();
        assert_eq!(d.at.len(), 1 + 2 + 3);
        assert!((d.radius * 2.0 - 1.6).abs() < 1e-9);
        assert!((d.at[1].x - d.at[0].x - 6.0).abs() < 1e-9 && (d.at[1].y - d.at[2].y - 2.5).abs() < 1e-9);
        assert!((d.at[0].y - d.at[3].y - 10.0).abs() < 1e-9);
        assert!((d.size[0] - (6.0 + 2.5 + 1.6)).abs() < 1e-9 && (d.size[1] - (10.0 + 5.0 + 1.6)).abs() < 1e-9);
        assert!(d.at.iter().all(|p| p.x >= d.radius - 1e-9 && p.y >= d.radius - 1e-9));
        assert!(dots("50%", PITCH).unwrap_err().contains('%') && dots("€", PITCH).is_err() && dots(" ", PITCH).is_err());
    }
}
