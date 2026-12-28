//! The icons: Phosphor, and our own drawings where it has nothing for a trade tool. All of them are
//! signs of one font, `assets/icons/icons.ttf`, which `packaging/fonts/icons.py` makes from the list
//! in `icons.txt`.

use crate::theme::Palette;
use eframe::egui::{Align2, FontFamily, FontId, Painter, Rect};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const FONT: &[u8] = include_bytes!("../assets/icons/icons.ttf");

pub fn family() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// The sign of every icon. They have the same order in the list and in the font.
fn signs() -> &'static HashMap<&'static str, char> {
    static SIGNS: OnceLock<HashMap<&'static str, char>> = OnceLock::new();
    SIGNS.get_or_init(|| {
        let lines = include_str!("../assets/icons/icons.txt").lines().filter(|l| !l.starts_with('#'));
        lines.filter_map(|l| l.split_whitespace().next()).zip('\u{e000}'..).collect()
    })
}

/// Back and next swap in Arabic. Everything else looks the same in both languages.
fn turned(name: &str) -> &str {
    match name {
        "undo" => "redo",
        "redo" => "undo",
        "left" => "right",
        "right" => "left",
        _ => name,
    }
}

/// Draws an icon in the middle of `r`. `dim` greys it out for commands that can't be used now.
pub fn draw(p: &Painter, r: Rect, name: &str, c: &Palette, dim: bool) {
    draw_in(p, r, name, if dim { c.muted.gamma_multiply(0.45) } else { c.ink });
}

pub fn draw_in(p: &Painter, r: Rect, name: &str, color: eframe::egui::Color32) {
    let name = if crate::lang::is_arabic() { turned(name) } else { name };
    let Some(sign) = signs().get(name) else { return };
    p.text(r.center(), Align2::CENTER_CENTER, sign, FontId::new(r.width().min(r.height()), family()), color);
}

#[cfg(test)]
pub fn exists(name: &str) -> bool {
    signs().contains_key(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One icon for one meaning: nothing is in the list twice, neither a name nor a picture.
    #[test]
    fn all_are_different_and_in_the_font() {
        let rows: Vec<(&str, &str)> = include_str!("../assets/icons/icons.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once(' '))
            .map(|(n, w)| (n, w.trim()))
            .collect();
        for (i, a) in rows.iter().enumerate() {
            assert!(rows[..i].iter().all(|b| b.0 != a.0 && b.1 != a.1), "{} is there twice", a.0);
        }
        assert_eq!(rows.len(), signs().len());
        use ab_glyph::Font as _;
        let font = ab_glyph::FontRef::try_from_slice(FONT).unwrap();
        for (name, sign) in signs() {
            let glyph = font.glyph_id(*sign);
            assert!(glyph.0 != 0, "{name} is not in the font");
            assert!(font.outline(glyph).is_some_and(|o| !o.curves.is_empty()), "{name} is empty");
        }
    }
}
