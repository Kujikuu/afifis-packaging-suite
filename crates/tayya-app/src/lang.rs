//! The language of the interface. Texts are written in English where they are used, and looked up
//! here just before they are drawn. A text without a translation stays as it is.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static ARABIC: AtomicBool = AtomicBool::new(false);

pub fn set_arabic(on: bool) {
    ARABIC.store(on, Ordering::Relaxed);
}

pub fn is_arabic() -> bool {
    ARABIC.load(Ordering::Relaxed)
}

struct Table {
    exact: HashMap<&'static str, String>,
    /// Texts with `{}` for the parts that change, cut at those places.
    open: Vec<(Vec<&'static str>, String)>,
    /// What was worked out from `open` lately.
    known: Mutex<HashMap<String, String>>,
}

/// Lines in turn: the English text, and the Arabic one. The second file is for the names of boxes and their parts.
const TEXTS: [&str; 2] = [include_str!("../assets/arabic.txt"), include_str!("../assets/arabic_library.txt")];

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Table { exact: HashMap::new(), open: vec![], known: Mutex::default() };
        let mut lines = TEXTS.iter().flat_map(|t| t.lines()).filter(|l| !l.is_empty() && !l.starts_with('#'));
        while let (Some(en), Some(ar)) = (lines.next(), lines.next()) {
            let ar = tayya_text::turn_brackets(ar, true);
            if en.contains("{}") {
                t.open.push((en.split("{}").collect(), ar));
            } else {
                t.exact.insert(en, ar);
            }
        }
        // The text with the most fixed words fits best.
        t.open.sort_by_key(|o| std::cmp::Reverse(o.0.iter().map(|p| p.len()).sum::<usize>()));
        t
    })
}

/// The text in the chosen language.
pub fn tr<'a>(text: impl Into<Cow<'a, str>>) -> String {
    let text = text.into();
    if crate::command::is_mac() && text.contains("Ctrl") {
        return translate(text).replace("Ctrl", "⌘").replace("⌘+", "⌘");
    }
    translate(text)
}

fn translate(text: Cow<'_, str>) -> String {
    if !is_arabic() || !text.bytes().any(|b| b.is_ascii_alphabetic()) {
        return times(text.into_owned());
    }
    times(arabic(&text, 0))
}

/// The real sign between two sizes. In Arabic the letter x would also count as a Latin word.
fn times(text: String) -> String {
    if text.contains(" x ") && (text.chars().any(tayya_text::is_arabic) || text.split(" x ").all(|p| p.contains(|c: char| c.is_ascii_digit()))) {
        return text.replace(" x ", " × ");
    }
    text
}

fn arabic(text: &str, depth: usize) -> String {
    let table = table();
    if let Some(x) = table.exact.get(text) {
        return x.clone();
    }
    // Commands that open a window end in dots in menus, and nowhere else.
    if let Some(x) = table.exact.get(format!("{text}...").as_str()) {
        return x.trim_end_matches("...").to_string();
    }
    if depth > 2 {
        return text.to_string();
    }
    if let Some(x) = table.known.lock().ok().and_then(|k| k.get(text).cloned()) {
        return x;
    }
    let made = if text.contains('\n') {
        text.lines().map(|l| arabic(l, depth + 1)).collect::<Vec<_>>().join("\n")
    } else if let Some(list) = parts(text) {
        list
    } else {
        table.open.iter().find_map(|(parts, ar)| Some(fill(ar, &holes(parts, text)?, depth))).unwrap_or_else(|| text.to_string())
    };
    if let Ok(mut k) = table.known.lock() {
        if k.len() > 5000 {
            k.clear();
        }
        k.insert(text.to_string(), made.clone());
    }
    made
}

/// Names of designs and folding steps are put together from known pieces: "Tuck end, snap-lock
/// bottom", "Glue flap, main panel and side panels".
fn parts(text: &str) -> Option<String> {
    let table = table();
    let find = |p: &str| {
        let big: String = p.chars().take(1).flat_map(char::to_uppercase).chain(p.chars().skip(1)).collect();
        let exact = |x: &str| table.exact.get(x).cloned();
        exact(p).or_else(|| exact(&big)).or_else(|| exact(big.strip_suffix('s')?))
    };
    let one = |p: &str| {
        let ends = [(" top and bottom", "{} من الأعلى والأسفل"), (" bottom", "{} من الأسفل"), (" base", "قاعدة {}")];
        find(p).or_else(|| ends.iter().find_map(|(by, ar)| Some(ar.replace("{}", &find(p.strip_suffix(by)?)?))))
    };
    let known = |p: &str| {
        let two = || p.split(" and ").map(one).collect::<Option<Vec<_>>>().map(|v| v.join(" و"));
        one(p).or_else(two)
    };
    text.split(", ").map(known).collect::<Option<Vec<_>>>().map(|v| v.join("، "))
}

/// What stands at the open places, when the fixed parts fit.
fn holes<'a>(parts: &[&str], text: &'a str) -> Option<Vec<&'a str>> {
    let mut rest = text.strip_prefix(parts[0])?;
    let mut out = Vec::new();
    for (i, p) in parts[1..].iter().enumerate() {
        let last = i + 2 == parts.len();
        let end = if last && p.is_empty() {
            rest.len()
        } else if last {
            rest.len().checked_sub(p.len()).filter(|_| rest.ends_with(p))?
        } else {
            rest.find(p)?
        };
        if end == 0 {
            return None;
        }
        out.push(&rest[..end]);
        rest = &rest[end + p.len()..];
    }
    rest.is_empty().then_some(out)
}

/// `{}` takes the next part, and `{2}` the second one, for another order of words.
fn fill(ar: &str, holes: &[&str], depth: usize) -> String {
    let mut out = String::new();
    let mut next = 0;
    let mut rest = ar;
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        let end = rest[i..].find('}').map_or(rest.len(), |e| i + e);
        let k = rest[i + 1..end].parse::<usize>().map_or(next, |n| n.max(1) - 1);
        next = k + 1;
        out += &holes.get(k).map_or(String::new(), |h| arabic(h, depth + 1));
        rest = rest.get(end + 1..).unwrap_or("");
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_places_are_filled() {
        assert_eq!(holes(&["", " sheets, ", " extra boxes"], "12 sheets, 5 extra boxes"), Some(vec!["12", "5"]));
        assert_eq!(holes(&["Add ", ""], "Remove x"), None);
        assert_eq!(fill("{2} من {1}", &["10", "3"], 0), "3 من 10");
    }

    /// Everything that the library shows has an Arabic name.
    #[test]
    fn the_library_is_translated() {
        let mut texts: Vec<&str> = Vec::new();
        for d in tayya_library::designs() {
            texts.extend([d.title.as_str(), d.everyday(), &d.note]);
            texts.extend(d.folder.split('/'));
        }
        for c in tayya_library::components() {
            texts.extend([c.title.as_str(), &c.note]);
            texts.extend(c.folder.split('/'));
            texts.extend(c.params.iter().flat_map(|p| [p.note.as_str(), &p.group]));
            texts.extend(c.source.lines().filter_map(|l| l.strip_prefix("panel ")?.splitn(3, ' ').nth(2)));
        }
        texts.extend(tayya_library::size_names::all_names());
        texts.push("Details");
        texts.sort_unstable();
        texts.dedup();
        // Codes and sizes stay as they are, but no English word is left over, not even inside an Arabic text.
        let english = |t: &str| t.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.len() > 2 && w.chars().skip(1).all(|c| c.is_ascii_lowercase()));
        let left: Vec<String> = texts.iter().map(|t| (t, arabic(t, 0))).filter(|(_, a)| english(a)).map(|(t, a)| format!("{t} -> {a}")).collect();
        assert!(left.is_empty(), "{}", left.join("\n"));
    }

    #[test]
    fn every_line_has_a_translation() {
        let lines: Vec<&str> = TEXTS.iter().flat_map(|t| t.lines()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        assert_eq!(lines.len() % 2, 0);
        for w in lines.chunks(2) {
            assert!(!w[0].chars().any(tayya_text::is_arabic), "{}", w[0]);
            assert!(w[1].chars().any(tayya_text::is_arabic) || w[0] == w[1], "{}", w[1]);
            assert_eq!(w[0].matches("{}").count(), w[1].matches('{').count(), "{}", w[0]);
        }
    }
}
