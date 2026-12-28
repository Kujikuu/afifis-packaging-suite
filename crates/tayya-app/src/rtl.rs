//! Arabic on the screen. The interface library joins the letters but puts the words from left to
//! right, so here each word moves to its real place.
use eframe::egui::{Color32, FontId, Galley, Painter, TextBuffer, Ui};
use std::sync::Arc;

/// Lays out one line of text with its words in the right order.
pub fn line(p: &Painter, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    fix(p.layout_no_wrap(text.to_string(), font, color))
}

/// For `TextEdit::layouter`: text boxes that show Arabic in the right order while typing.
pub fn layouter(font: FontId, color: Color32) -> impl FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley> {
    move |ui, text, _| line(ui.painter(), text.as_str(), font.clone(), color)
}

/// Moves the words of every row that has Arabic in it.
pub fn fix(g: Arc<Galley>) -> Arc<Galley> {
    if !g.job.text.chars().any(tayya_text::is_arabic) {
        return g;
    }
    let mut g = (*g).clone();
    let dots = g.pixels_per_point.max(0.1);
    for placed in &mut g.rows {
        let row = Arc::make_mut(&mut placed.row);
        let chars: Vec<char> = row.glyphs.iter().map(|x| x.chr).collect();
        // Within a word the letters already stand in the right order, but the list may name them
        // from the end, so only the places of whole words matter here.
        let order = if crate::lang::is_arabic() { tayya_text::arabic_pieces(&chars) } else { tayya_text::pieces(&chars) };
        let Some(order) = order else { continue };
        let ends: Vec<usize> =
            (0..row.glyphs.len()).map(|i| row.glyphs.get(i + 1).map_or(row.visuals.mesh.vertices.len(), |n| n.first_vertex as usize)).collect();
        // A word reaches to where the next one starts on the screen. Its own letters are a little
        // narrower or wider than that, because every letter was moved to a whole pixel.
        let lefts: Vec<f32> = order.iter().map(|r| row.glyphs[r.clone()].iter().map(|g| g.pos.x).fold(f32::MAX, f32::min)).collect();
        let end = row.glyphs.iter().map(|g| g.max_x()).fold(0.0, f32::max);
        let right_of = |left: f32| lefts.iter().copied().filter(|l| *l > left + 0.01).fold(end, f32::min);
        let places: Vec<(f32, f32)> = lefts.iter().map(|l| (*l, right_of(*l))).collect();
        let mut x = 0.0;
        for (r, (left, right)) in order.into_iter().zip(places) {
            // Whole pixels, or the letters turn soft.
            let by = ((x - left) * dots).round() / dots;
            x += right - left;
            for i in r {
                row.glyphs[i].pos.x += by;
                let v = &mut row.visuals.mesh.vertices;
                let (from, to) = ((row.glyphs[i].first_vertex as usize).min(v.len()), ends[i].min(v.len()));
                for v in v.get_mut(from..to).into_iter().flatten() {
                    v.pos.x += by;
                }
            }
        }
    }
    Arc::new(g)
}
