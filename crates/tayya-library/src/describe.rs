//! Finds a box from a description in Arabic or English, such as "box for a perfume bottle,
//! 12 cm high" or "علبة 6 كب كيك بشباك". It works from the word list in `products.txt`, so it
//! needs no connection and always gives the same answer.

use crate::{designs, open_design, Design};
use std::sync::OnceLock;
use tayya_model::ParamTable;

/// Length, width and height in mm.
pub type Size = (f64, f64, f64);

/// Something that people pack, or a kind of box.
pub struct Entry {
    pub english: &'static str,
    pub arabic: &'static str,
    phrases: Vec<Vec<String>>,
    picks: Vec<&'static str>,
    /// Better designs when several go in one box.
    many: Vec<&'static str>,
    usual: Option<Size>,
    kind: bool,
    /// Asking for this kind leaves out all others.
    only: bool,
}

/// What a description says.
#[derive(Default)]
pub struct Wish {
    /// The products and kinds of box that were named.
    pub found: Vec<&'static Entry>,
    /// How many go in one box.
    pub count: usize,
    /// Size of one product, or of the box when there is only one.
    pub size: Option<Size>,
    /// Whether the size was written. Otherwise it is the usual one of the product.
    pub written: bool,
    /// Words that are not in the list.
    pub rest: Vec<String>,
}

fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut kind = false;
        let mut out = Vec::new();
        for line in include_str!("products.txt").lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            if let Some(name) = line.strip_prefix("== ") {
                kind = name == "Kinds";
                continue;
            }
            let (only, line) = line.strip_prefix("! ").map_or((false, line), |l| (true, l));
            let part: Vec<&'static str> = line.split('|').map(str::trim).collect();
            let list = |i: usize| -> Vec<&'static str> { part.get(i).map_or(vec![], |p| p.split(',').map(str::trim).filter(|w| !w.is_empty()).collect()) };
            let (english, arabic) = (list(0), list(1));
            let phrases = english.iter().chain(&arabic).map(|w| split(w).into_iter().filter_map(word).collect()).collect();
            let usual = part.get(4).and_then(|s| {
                let v: Vec<f64> = s.split('x').filter_map(|n| n.trim().parse().ok()).collect();
                (v.len() == 3).then(|| (v[0], v[1], v[2]))
            });
            out.push(Entry { english: english[0], arabic: arabic[0], phrases, picks: list(2), many: list(3), usual, kind, only });
        }
        out
    })
}

// ---- Reading the text ----

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Number(f64),
    Word(String),
    /// The x in 30x20x15.
    By,
}

fn word(p: Piece) -> Option<String> {
    match p {
        Piece::Word(w) => Some(w),
        _ => None,
    }
}

/// One spelling for letters that people write in more than one way.
fn plain(c: char) -> Option<char> {
    Some(match c {
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ى' => 'ي',
        'ة' => 'ه',
        'ؤ' => 'و',
        'ئ' => 'ي',
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        '٫' => '.',
        '\u{64b}'..='\u{652}' | 'ـ' => return None,
        _ => c.to_lowercase().next().unwrap_or(c),
    })
}

fn split(text: &str) -> Vec<Piece> {
    let c: Vec<char> = text.chars().filter_map(plain).collect();
    let digit = |i: usize| c.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let from = i;
        if digit(i) {
            while digit(i) || (matches!(c.get(i), Some('.' | ',')) && digit(i + 1)) {
                i += 1;
            }
            let t: String = c[from..i].iter().map(|c| if *c == ',' { '.' } else { *c }).collect();
            out.push(t.parse().map_or(Piece::Word(t), Piece::Number));
        } else if c[i].is_alphabetic() {
            while c.get(i).is_some_and(|c| c.is_alphabetic() || *c == '\'') {
                i += 1;
            }
            let t: String = c[from..i].iter().filter(|c| **c != '\'').collect();
            let after_number = matches!(out.last(), Some(Piece::Number(_)));
            let by = matches!(t.as_str(), "x" | "by" | "في" | "×") && after_number;
            out.push(if by { Piece::By } else { Piece::Word(t) });
        } else {
            match c[i] {
                '×' | '*' if matches!(out.last(), Some(Piece::Number(_))) => out.push(Piece::By),
                '"' | '″' if matches!(out.last(), Some(Piece::Number(_))) => out.push(Piece::Word("inch".into())),
                _ => {}
            }
            i += 1;
        }
    }
    out
}

/// The word as written, then without what Arabic and English add to its start and end.
fn forms(w: &str) -> Vec<String> {
    let mut out = vec![w.to_string()];
    let add = |out: &mut Vec<String>, t: &str| {
        if t.chars().count() >= 3 && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    };
    if w.is_ascii() {
        for end in ["s", "es"] {
            if let Some(t) = w.strip_suffix(end) {
                add(&mut out, t);
            }
        }
        if let Some(t) = w.strip_suffix("ies") {
            add(&mut out, &format!("{t}y"));
        }
        return out;
    }
    for _ in 0..2 {
        for f in out.clone() {
            for start in ["ال", "لل", "و", "ب", "ل", "ف", "ك"] {
                if let Some(t) = f.strip_prefix(start) {
                    add(&mut out, t);
                }
            }
        }
    }
    for f in out.clone() {
        for (end, instead) in [("ها", ""), ("هم", ""), ("تي", "ه"), ("ات", ""), ("ات", "ه"), ("ين", ""), ("ه", ""), ("ي", "")] {
            if let Some(t) = f.strip_suffix(end) {
                add(&mut out, &format!("{t}{instead}"));
            }
        }
    }
    out
}

/// "Two bottles" is one word in Arabic.
fn pair_of(w: &str) -> Option<String> {
    let t = w.strip_suffix("ين")?;
    Some(t.strip_suffix('ت').map_or(t.to_string(), |t| format!("{t}ه")))
}

const NUMBERS: &[(&str, usize)] = &[
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("twelve", 12),
    ("dozen", 12),
    ("pair", 2),
    ("اتنين", 2),
    ("اثنين", 2),
    ("تلات", 3),
    ("تلاته", 3),
    ("ثلاث", 3),
    ("ثلاثه", 3),
    ("اربع", 4),
    ("اربعه", 4),
    ("خمس", 5),
    ("خمسه", 5),
    ("ست", 6),
    ("سته", 6),
    ("تمن", 8),
    ("تمانيه", 8),
    ("ثمانيه", 8),
    ("تسع", 9),
    ("عشر", 10),
    ("عشره", 10),
    ("دسته", 12),
];

/// Words that say nothing about which box it is.
const SMALL: &[&str] = &[
    "a",
    "an",
    "the",
    "for",
    "of",
    "with",
    "and",
    "in",
    "to",
    "that",
    "which",
    "is",
    "my",
    "i",
    "need",
    "want",
    "box",
    "boxes",
    "carton",
    "package",
    "packaging",
    "pack",
    "size",
    "about",
    "inside",
    "one",
    "it",
    "each",
    "on",
    "make",
    "design",
    "holds",
    "hold",
    "fit",
    "fits",
    "piece",
    "pieces",
    "علبه",
    "علب",
    "بوكس",
    "بوكسات",
    "صندوق",
    "صناديق",
    "عبوه",
    "عبوات",
    "تغليف",
    "كرتون",
    "عاوز",
    "عايز",
    "عاوزه",
    "عايزه",
    "اريد",
    "محتاج",
    "من",
    "في",
    "علي",
    "عشان",
    "علشان",
    "مع",
    "او",
    "ال",
    "ل",
    "و",
    "ب",
    "فيها",
    "فيه",
    "تكون",
    "يكون",
    "مقاس",
    "مقاسها",
    "مقاسه",
    "حجم",
    "حوالي",
    "واحده",
    "واحد",
    "اللي",
    "التي",
    "قطع",
    "قطعه",
    "حبات",
    "حبه",
    "كل",
    "لها",
    "ليها",
    "ليه",
    "تاخد",
    "تشيل",
    "تصميم",
    "اعمل",
    "صغيره",
    "صغير",
    "كبيره",
    "كبير",
    "ربع",
    "نص",
    "كيلو",
    "جرام",
    "لتر",
    "زي",
    "مثل",
    "like",
    "نوع",
    "حاجه",
    "منتج",
    "منتجات",
    "product",
    "products",
    "small",
    "large",
    "big",
    "عدد",
    "داخل",
    "جوه",
    "جواها",
];

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Length,
    Width,
    Height,
    Depth,
    Across,
}

fn side(w: &str) -> Option<Side> {
    forms(w).iter().find_map(|f| {
        Some(match f.as_str() {
            "height" | "high" | "tall" | "ارتفاع" => Side::Height,
            "width" | "wide" | "عرض" => Side::Width,
            "length" | "long" | "طول" => Side::Length,
            "depth" | "deep" | "thick" | "thickness" | "عمق" | "سمك" | "تخانه" => Side::Depth,
            "diameter" | "dia" | "قطر" => Side::Across,
            _ => return None,
        })
    })
}

/// mm in a unit. Nothing for amounts that are not a length, such as 50 ml.
fn unit(w: &str) -> Option<Option<f64>> {
    Some(match w {
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" | "مم" | "ملي" | "مليمتر" => Some(1.0),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" | "سم" | "سنتي" | "سنتيمتر" | "سنتمتر" => Some(10.0),
        "inch" | "inches" | "بوصه" | "انش" => Some(25.4),
        "m" | "meter" | "metre" | "meters" | "metres" | "متر" => Some(1000.0),
        "ml" | "l" | "liter" | "litre" | "liters" | "g" | "gm" | "gram" | "grams" | "kg" | "kilo" | "kilos" | "oz" | "مل" | "لتر" | "جم" | "جرام" | "كجم"
        | "كيلو" | "كيلوجرام" | "سي" => None,
        _ => return None,
    })
}

/// The entry with the longest phrase that starts at this word, and how many words it took.
fn named(pieces: &[Piece]) -> Option<(&'static Entry, usize)> {
    let words: Vec<Vec<String>> = pieces.iter().take(4).map_while(|p| if let Piece::Word(w) = p { Some(forms(w)) } else { None }).collect();
    let mut best: Option<(&Entry, usize, usize)> = None;
    for e in entries() {
        for p in e.phrases.iter().filter(|p| !p.is_empty() && p.len() <= words.len()) {
            // How far the words had to be taken apart.
            let Some(far) = p.iter().zip(&words).map(|(want, have)| have.iter().position(|h| h == want)).sum::<Option<usize>>() else { continue };
            if best.is_none_or(|(_, n, f)| p.len() > n || (p.len() == n && far < f)) {
                best = Some((e, p.len(), far));
            }
        }
    }
    best.map(|(e, n, _)| (e, n))
}

/// The same for a word with one letter wrong.
fn nearly(w: &str) -> Option<&'static Entry> {
    if w.chars().count() < 5 {
        return None;
    }
    let w = forms(w);
    entries().iter().find(|e| e.phrases.iter().any(|p| p.len() == 1 && p[0].chars().count() >= 5 && w.iter().any(|w| one_off(w, &p[0]))))
}

/// Whether the words differ by one letter that is wrong, missing, extra, or swapped with the next.
fn one_off(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match (a.len(), b.len()) {
        (0, 1) | (1, 0) => true,
        (n, m) if n == m && n > 0 => a[1..] == b[1..] || (n > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]),
        (n, m) if n == m + 1 => a[1..] == *b,
        (n, m) if n + 1 == m => *a == b[1..],
        _ => false,
    }
}

impl Wish {
    pub fn read(text: &str) -> Wish {
        let pieces = split(text);
        let mut w = Wish { count: 1, ..Default::default() };
        let mut sizes: Vec<Said> = Vec::new();
        let mut scale = None;
        // A side that was named before its number.
        let mut waits: Option<Side> = None;
        let mut i = 0;
        while i < pieces.len() {
            match &pieces[i] {
                Piece::By => i += 1,
                Piece::Number(n) => {
                    // 30x20x15, or 30 20 15.
                    let mut row = vec![*n];
                    i += 1;
                    loop {
                        // A unit can follow each number.
                        let next = match pieces.get(i) {
                            Some(Piece::Word(u)) if matches!(unit(u), Some(Some(_))) => &pieces[(i + 1).min(pieces.len())..],
                            _ => &pieces[i..],
                        };
                        let more = match next {
                            [Piece::By, Piece::Number(n), ..] => Some((*n, 2)),
                            [Piece::Number(n), ..] if next.len() == pieces.len() - i => Some((*n, 1)),
                            _ => None,
                        };
                        let Some((n, used)) = more else { break };
                        row.push(n);
                        i = pieces.len() - next.len() + used;
                    }
                    let found = pieces.get(i).and_then(|p| if let Piece::Word(u) = p { unit(u) } else { None });
                    i += found.is_some() as usize;
                    if found == Some(None) {
                        waits = None;
                        continue;
                    }
                    scale = found.flatten().or(scale);
                    if row.len() > 1 {
                        let order = [Side::Length, Side::Width, Side::Height];
                        sizes.extend(row.iter().take(3).zip(order).map(|(n, s)| Said { number: *n, unit: found.flatten(), side: Some(s) }));
                        continue;
                    }
                    let named = waits.take().or_else(|| {
                        let s = pieces.get(i).and_then(|p| if let Piece::Word(w) = p { side(w) } else { None });
                        i += s.is_some() as usize;
                        s
                    });
                    if named.is_none() && found.is_none() {
                        // A number alone says how many, when it can.
                        if n.fract() == 0.0 && (2.0..=100.0).contains(n) {
                            w.count = *n as usize;
                        }
                    } else {
                        sizes.push(Said { number: *n, unit: found.flatten(), side: named });
                    }
                }
                // A5 and its like are sizes of paper.
                Piece::Word(t) if t == "a" && matches!(pieces.get(i + 1), Some(Piece::Number(n)) if (3.0..=6.0).contains(n)) => {
                    let Some(Piece::Number(n)) = pieces.get(i + 1) else { unreachable!() };
                    let (long, short) = [(420.0, 297.0), (297.0, 210.0), (210.0, 148.0), (148.0, 105.0)][*n as usize - 3];
                    sizes.push(Said { number: long, unit: Some(1.0), side: Some(Side::Length) });
                    sizes.push(Said { number: short, unit: Some(1.0), side: Some(Side::Width) });
                    i += 2;
                }
                Piece::Word(t) => {
                    let number_near = pieces[i + 1..].iter().take(2).any(|p| matches!(p, Piece::Number(_)));
                    if let (Some(s), true) = (side(t), number_near) {
                        waits = Some(s);
                        i += 1;
                        continue;
                    }
                    if let Some((e, n)) = named(&pieces[i..]) {
                        w.add(e);
                        i += n;
                        continue;
                    }
                    i += 1;
                    let f = forms(t);
                    if let Some(n) = NUMBERS.iter().find(|n| f.iter().any(|f| f == n.0)) {
                        w.count = n.1;
                    } else if let Some((e, _)) = pair_of(t).and_then(|t| named(&[Piece::Word(t)])) {
                        w.add(e);
                        w.count = 2;
                    } else if !f.iter().any(|f| SMALL.contains(&f.as_str())) && side(t).is_none() {
                        match nearly(t) {
                            Some(e) => w.add(e),
                            None => w.rest.push(t.clone()),
                        }
                    }
                }
            }
        }
        // A bottle of perfume is as big as the perfume, not as any bottle.
        let usual = w.found.iter().filter_map(|e| e.usual).min_by(|a, b| (a.0 * a.1 * a.2).total_cmp(&(b.0 * b.1 * b.2)));
        w.size = measure(&sizes, scale, usual);
        w.written = w.size.is_some();
        w.size = w.size.or(usual);
        w
    }

    fn add(&mut self, e: &'static Entry) {
        if !self.found.iter().any(|f| std::ptr::eq(*f, e)) {
            self.found.push(e);
        }
    }

    /// Whether the text says enough to choose boxes from it.
    pub fn is_clear(&self) -> bool {
        !self.found.is_empty() || (self.written && self.rest.is_empty())
    }

    /// The best designs for it, best first.
    pub fn designs(&self) -> Vec<&'static Design> {
        const MOST: usize = 80;
        let only: Vec<_> = self.found.iter().filter(|e| e.only).collect();
        let mut list: Vec<(f64, &Design)> = designs().iter().map(|d| (self.points(d), d)).filter(|s| s.0 > 0.0).collect();
        // A bag for bread is a bag first.
        for e in only {
            if list.iter().any(|(_, d)| place(&e.picks, d).is_some()) {
                list.retain(|(_, d)| place(&e.picks, d).is_some());
            }
        }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        let best = list.first().map_or(0.0, |s| s.0);
        list.into_iter().take_while(|s| s.0 >= best * 0.5).take(MOST).map(|s| s.1).collect()
    }

    fn points(&self, d: &Design) -> f64 {
        let mut sum: f64 = 0.0;
        for e in &self.found {
            let one = place(&e.picks, d);
            sum += if e.kind {
                one.map_or(0.0, |i| (9.0 - i as f64 * 0.3).max(6.0))
            } else if self.count > 1 && !e.many.is_empty() {
                let several = place(&e.many, d).map_or(0.0, |i| 12.0 - i as f64 * 0.55);
                several.max(one.map_or(0.0, |i| (5.0 - i as f64 * 0.4).max(1.0)))
            } else {
                one.map_or(0.0, |i| (10.0 - i as f64 * 0.55).max(2.0))
            };
            // Whole groups of codes hold boxes without a lid too. Those have to be asked for.
            if !e.kind && d.title.starts_with("Open top") {
                sum -= 3.0;
            }
        }
        if self.count > 1 && sum > 0.0 {
            if cells(&d.title) == Some(self.count) {
                sum += 6.0;
            } else if self.count > 8 && (d.code.starts_with("BC") || d.code.starts_with('E')) {
                // Too heavy to carry in one hand.
                sum *= 0.4;
            }
        }
        if let (Some((l, b, h)), true) = (self.size, self.written) {
            let shape = shape(d, l.max(b), l.min(b), h);
            // With a size alone, the shape is all there is to go by.
            if self.found.is_empty() {
                return shape;
            } else if sum > 0.0 {
                sum += shape * 0.2;
            }
        }
        sum
    }

    /// Sets the sizes of an opened design. A design keeps the sizes that this says nothing about.
    pub fn apply(&self, d: &Design, params: &mut ParamTable) {
        let Some(item) = self.size else { return };
        let paper = ["Envelopes", "Folders", "Cards", "Inserts", "Displays"].iter().any(|f| d.folder.starts_with(f));
        if paper && !self.written {
            return;
        }
        let start: Vec<(String, f64)> = params.rows.iter().filter(|r| r.group == "Main").filter_map(|r| Some((r.name.clone(), r.expr.parse().ok()?))).collect();
        let was = |name: &str| start.iter().find(|s| s.0 == name).map(|s| s.1);
        let note = |params: &ParamTable, name: &str| params.rows.iter().find(|r| r.name == name).map(|r| r.note.clone()).unwrap_or_default();
        let mut set = |name: &str, v: f64| {
            if let Some(r) = params.rows.iter_mut().find(|r| r.name == name && r.group == "Main") {
                r.expr = ((v * 10.0).round() / 10.0).to_string();
            }
        };
        let (l, b, h) = item;
        // Wraps and carriers ask for the size of a bottle and how many are in a row.
        if was("DM").is_some() && (was("NC").is_some() || d.title.contains("Cupcake")) {
            set("DM", l.max(b));
            if let Some(per_row) = was("NC") {
                let rows = was("NR").unwrap_or(if d.title.contains("one row") { 1.0 } else { 2.0 });
                set("NC", if self.count > 1 { (self.count as f64 / rows).ceil() } else { per_row });
            }
            match (was("HP"), was("NC")) {
                (Some(_), _) => set("HP", h),
                // The handle of a basket stands a little above the bottles.
                (None, Some(_)) => set("H", h * 1.08),
                (None, None) => set("H", h + 5.0),
            }
            return;
        }
        let (across, deep) = grid(self.count);
        let (l, b) = (l * across as f64, b * deep as f64);
        if let Some(sides) = sides(&d.title).filter(|_| was("S").is_some() || was("S1").is_some()) {
            // As wide between two sides as the widest that goes in.
            let s = l.max(b) * (std::f64::consts::PI / sides).tan();
            let ratio = was("S1").zip(was("S2")).map(|(a, b)| b / a);
            set("S", s);
            set("S1", s);
            if let Some(r) = ratio {
                set("S2", s * r);
            }
            set("H", h);
            return;
        }
        // Pillow packs lie on their side.
        let lying = was("H").is_some() && note(params, "H") == "Length";
        let mut set = |name: &str, v: f64| {
            if let Some(r) = params.rows.iter_mut().find(|r| r.name == name && r.group == "Main") {
                r.expr = ((v * 10.0).round() / 10.0).to_string();
            }
        };
        if lying {
            set("L", b);
            set("H", l);
            return;
        }
        set(if was("A").is_some() { "A" } else { "L" }, l);
        set("B", b);
        if d.folder.starts_with("Inserts") {
            return;
        }
        if was("H").is_some() {
            set("H", h);
        } else if let Some(back) = was("BH") {
            for name in ["BH", "H1", "H2"] {
                if let Some(v) = was(name) {
                    set(name, v * h / back);
                }
            }
        }
    }
}

/// A number from the text, with what was said about it.
struct Said {
    number: f64,
    /// mm in its unit.
    unit: Option<f64>,
    side: Option<Side>,
}

/// Puts the numbers on the sides that they are for.
fn measure(sizes: &[Said], scale: Option<f64>, usual: Option<Size>) -> Option<Size> {
    let most = sizes.iter().map(|s| s.number).fold(0.0, f64::max);
    if most <= 0.0 {
        return None;
    }
    let scale = scale.unwrap_or_else(|| match usual {
        // The unit that comes closest to how big such a thing is.
        Some(u) => {
            let far = |s: f64| (most * s / u.0.max(u.1).max(u.2)).ln().abs();
            if far(1.0) < far(10.0) {
                1.0
            } else {
                10.0
            }
        }
        None if most > 60.0 => 1.0,
        None => 10.0,
    });
    let upright = usual.is_some_and(|u| u.2 >= u.0.max(u.1) * 1.3);
    let square = usual.is_some_and(|u| u.0 == u.1);
    let (mut l, mut b, mut h) = (None, None, None);
    let mut deep = None;
    for s in sizes {
        let v = Some(s.number * s.unit.unwrap_or(scale));
        match s.side {
            Some(Side::Length) => l = v,
            Some(Side::Width) => b = v,
            Some(Side::Height) => h = v,
            Some(Side::Depth) => deep = v,
            Some(Side::Across) => (l, b) = (v, v),
            None if upright => h = v,
            None => {
                l = v;
                if square {
                    b = v;
                }
            }
        }
    }
    // The long way of a bottle is its height, whatever it was called.
    if upright && h.is_none() {
        if let (Some(x), Some(y)) = (l, b) {
            if x != y {
                (l, b, h) = (Some(x.min(y)), Some(x.min(y)), Some(x.max(y)));
            }
        } else if b.is_none() {
            (l, h) = (None, l);
        }
    }
    match deep {
        Some(_) if b.is_some() && h.is_none() => h = deep,
        Some(_) if b.is_none() => b = deep,
        _ => {}
    }
    // What was left out comes from the usual size of such a thing, in the same proportion.
    let u = usual.unwrap_or((1.0, 0.7, 0.5));
    let known = [(l, u.0), (b, u.1), (h, u.2)].into_iter().filter_map(|(v, u)| Some(v? / u));
    let grow = (known.clone().map(f64::ln).sum::<f64>() / known.count().max(1) as f64).exp();
    // A thing with one width is as deep as it is wide.
    let side = |a: Option<f64>, b: Option<f64>, u: f64| a.or(b.filter(|_| square || usual.is_none())).unwrap_or(u * grow);
    // A bigger pizza is not a thicker one.
    let flat = usual.is_some() && u.2 < u.0.min(u.1) * 0.5;
    let high = h.unwrap_or(if flat { u.2 } else { u.2 * grow });
    Some((side(l, b, u.0).round(), side(b, l, u.1).round(), high.round()))
}

/// The place of the first pick that the design fits.
fn place(picks: &[&str], d: &Design) -> Option<usize> {
    picks.iter().position(|p| match p.strip_prefix('~') {
        Some(t) => d.title.to_lowercase().contains(t) || d.folder.to_lowercase().contains(t),
        None => d.code.starts_with(p),
    })
}

/// How many products the design is made for, from its title.
fn cells(title: &str) -> Option<usize> {
    let words = [("two bottles", 2), ("four cells", 4), ("six cells", 6), ("nine cells", 9), ("twelve cells", 12)];
    words.iter().find(|w| title.to_lowercase().contains(w.0)).map(|w| w.1)
}

fn sides(title: &str) -> Option<f64> {
    let t = title.to_lowercase();
    let all = [("three", 3.0), ("four", 4.0), ("five", 5.0), ("six", 6.0), ("eight", 8.0), ("twelve", 12.0)];
    all.iter().find(|(w, _)| t.contains(&format!("{w}-sided")) || t.contains(&format!("{w} sides"))).map(|s| s.1)
}

/// Rows for so many products, as near to a square as they go.
fn grid(n: usize) -> (usize, usize) {
    let n = n.max(1);
    // 7 go in a box for 8.
    (n..)
        .find_map(|n| {
            let rows = (1..=n).take_while(|r| r * r <= n).filter(|r| n % r == 0).last()?;
            (n / rows <= rows * 3).then_some((n / rows, rows))
        })
        .unwrap_or((n, 1))
}

/// How well the design suits a box of this shape, from 0 to 10.
fn shape(d: &Design, l: f64, b: f64, h: f64) -> f64 {
    let big = l.max(h) > 350.0;
    let first = |list: &[&str]| list.iter().position(|c| d.code.starts_with(c)).map(|i| 8.0 - i as f64 * 0.3);
    let points = if big {
        first(&["FEFCO 0201", "FEFCO 0427", "FEFCO 0711", "FEFCO 0215", "FEFCO 0300", "FEFCO 02", "FEFCO 07", "FEFCO 04", "FEFCO 03"])
    } else if h < b * 0.6 {
        first(&["B20.02.00.5", "B15.06.00.5", "TR 1", "TR 2", "TR 3", "FEFCO 042", "RB 10", "B40.2"])
    } else {
        first(&["A20.20.03.03", "A20.20.03.01", "A55.20", "A60.20", "A10.10", "FC 30", "FEFCO 0201", "FEFCO 0215", "FEFCO 0711", "F10.82", "RB 10"])
    };
    points.unwrap_or(0.0)
}

/// Opens the design with the sizes of the description. Gives nothing when it can't be made in that size.
pub fn open_for(wish: &Wish, d: &Design, material: tayya_model::Material) -> Option<(tayya_model::Project, tayya_model::DrawingId)> {
    let (mut p, id) = open_design(d, material);
    wish.apply(d, &mut p.params);
    let ev = p.evaluate(id, &mut Default::default());
    (ev.problems.is_empty() && tayya_model::project::outline(&p, &ev.objects).len() == d.pieces).then_some((p, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{materials, Board};

    fn first(text: &str, n: usize) -> Vec<&'static str> {
        Wish::read(text).designs().into_iter().take(n).map(|d| d.code.as_str()).collect()
    }

    #[test]
    fn it_understands_what_people_write() {
        #[rustfmt::skip]
        let cases: &[(&str, usize, Option<Size>, &str)] = &[
            ("علبة لزجاجة عطر ارتفاعها 12 سم وعرضها 5", 1, Some((50.0, 50.0, 120.0)), "A55.20.01.03"),
            ("box for a perfume bottle, 12 cm high and 5 cm wide", 1, Some((50.0, 50.0, 120.0)), "A55.20.01.03"),
            ("box for a 50 ml perfume bottle", 1, None, "A55.20.01.03"),
            ("perfum box with window", 1, None, "FC 302"),
            ("box for 6 cupcakes 8cm", 6, Some((80.0, 80.0, 100.0)), "FB 302"),
            ("علبة ٦ كب كيك", 6, None, "FB 302"),
            ("كرتونة شحن 30x20x15 سم", 1, Some((300.0, 200.0, 150.0)), "FEFCO 0201"),
            ("كرتونة 60*40*40", 1, Some((600.0, 400.0, 400.0)), "FEFCO 0201"),
            ("عايز علبة بيتزا 30 سم", 1, Some((300.0, 300.0, 40.0)), "FEFCO 0426"),
            ("علبة هدايا بمغناطيس 20*15*8", 1, Some((200.0, 150.0, 80.0)), "RB 125"),
            ("box for 12 wine bottles, 80 mm diameter, 310 high", 12, Some((80.0, 80.0, 310.0)), "CR 411"),
            ("شنطة عيش", 1, None, "BG 115"),
            ("علبة سداسية للشموع", 1, None, "C10.40.60.20"),
            ("علبة لزجاجتين عطر", 2, None, "BC 142"),
            ("ستاند كاونتر للشوكولاتة", 1, None, "DS 101"),
            ("علبة دواء 9x2.5x6", 1, Some((90.0, 25.0, 60.0)), "A20.20.03.01"),
            ("علبة موبايل فخمة", 1, None, "RB 101"),
            ("50x50x120", 1, Some((50.0, 50.0, 120.0)), "A20.20.03.03"),
            ("علبة بتتعلق لجراب موبايل", 1, None, "FC 305"),
            ("علبة درج للشوكولاتة 18x12x4 سم", 1, Some((180.0, 120.0, 40.0)), "TR 300"),
            ("notebook a5", 1, Some((210.0, 148.0, 30.0)), "RB 106"),
            ("6 x 4 x 2 inch box", 1, Some((152.0, 102.0, 51.0)), "B20.02.00.5"),
            ("لبن", 1, None, "FC 170"),
            ("بن", 1, None, "BG 113"),
        ];
        for (text, count, size, code) in cases {
            let w = Wish::read(text);
            assert_eq!(w.count, *count, "{text}");
            assert_eq!(w.written, size.is_some(), "{text} {:?}", w.size);
            if size.is_some() {
                assert_eq!(w.size, *size, "{text}");
            }
            assert!(first(text, 1).first().is_some_and(|c| c.starts_with(code)), "{text}: {:?}", first(text, 3));
        }
        for text in ["", "FEFCO 0201", "a20.20.03.03", "?!", "٪", "x x x", "9999999999999999999999"] {
            assert!(!Wish::read(text).is_clear(), "{text}");
        }
    }

    #[test]
    fn every_pick_is_a_design() {
        for e in entries() {
            for p in e.picks.iter().chain(&e.many) {
                assert!(designs().iter().any(|d| place(&[p], d).is_some()), "{}: {p}", e.english);
            }
            assert!(e.arabic.chars().all(|c| !c.is_ascii_alphabetic()) && !e.picks.is_empty(), "{}", e.english);
        }
    }

    #[test]
    fn the_best_designs_open_in_the_size_that_was_asked() {
        let mut bad = Vec::new();
        for e in entries().iter().filter(|e| e.usual.is_some()) {
            for text in [e.english.to_string(), format!("4 {}", e.english)] {
                let w = Wish::read(&text);
                for d in w.designs().into_iter().take(6) {
                    let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap();
                    if open_for(&w, d, m).is_none() {
                        bad.push(format!("{text}: {} {:?}", d.code, w.size));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
