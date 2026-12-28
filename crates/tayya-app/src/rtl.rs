//! Arabic on the screen. The interface library joins the letters but puts the words from left to
//! right, so here each word moves to its real place.
use eframe::egui::{self, Color32, FontId, Galley, Painter, TextBuffer, Ui};
use std::sync::Arc;

/// Lays out one line of text with its words in the right order.
pub fn line(p: &Painter, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    fix(p.layout_no_wrap(text.to_string(), font, color))
}

/// For `TextEdit::layouter`: text boxes that show Arabic in the right order while typing.
/// Add such a box with `edit`, which puts the cursor where it belongs.
pub fn layouter(font: FontId, color: Color32) -> impl FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley> {
    move |ui, text, _| {
        let shown = tayya_text::turn_brackets(text.as_str(), crate::lang::is_arabic());
        let mut g = line(ui.painter(), &shown, font.clone(), color);
        if g.rows.len() == 1 && text.as_str().chars().any(tayya_text::is_arabic) {
            let row = &mut Arc::make_mut(&mut g).rows[0].row;
            place_cursors(Arc::make_mut(row), &text.as_str().chars().collect::<Vec<_>>());
        }
        g
    }
}

/// Stands after the last letter in a row that has its cursors in place.
const END: char = '\0';

/// The order of the words from left to right.
fn order(chars: &[char]) -> Option<Vec<std::ops::Range<usize>>> {
    if crate::lang::is_arabic() {
        tayya_text::arabic_pieces(chars)
    } else {
        tayya_text::pieces(chars)
    }
}

/// Text boxes take the place of the cursor from the letters: before letter 3 it stands at the
/// place of letter 3. Arabic letters come in another number and order than they are typed, so
/// here the row gets one entry for each typed letter, at the place of the cursor before it.
/// The picture of the text stays as it is.
fn place_cursors(row: &mut egui::epaint::text::Row, chars: &[char]) {
    let drawn: Vec<char> = row.glyphs.iter().map(|g| g.chr).collect();
    let (Some(from), Some(to)) = (order(&drawn), order(chars)) else { return };
    let Some(first) = row.glyphs.first().copied().filter(|_| from.len() == to.len()) else { return };
    let mut out = vec![first; chars.len()];
    // Letters that are read to the left. Spaces and signs go with what stands before them.
    let mut turned = vec![crate::lang::is_arabic(); chars.len()];
    for i in 0..chars.len() {
        turned[i] = tayya_text::is_arabic(chars[i]) || (!chars[i].is_alphanumeric() && if i > 0 { turned[i - 1] } else { turned[0] });
    }
    for (seen, typed) in from.into_iter().zip(to) {
        let word = &row.glyphs[seen];
        let mut edges: Vec<f32> = word.iter().filter(|g| g.advance_width > 0.0).map(|g| g.pos.x).collect();
        edges.sort_by(f32::total_cmp);
        let left = word.iter().map(|g| g.pos.x).fold(f32::MAX, f32::min);
        edges.push(word.iter().map(|g| g.pos.x + g.advance_width).fold(left, f32::max));
        let n = typed.len();
        // Two letters that are drawn as one share its width.
        let edge = |i: usize| {
            let at = i as f32 * (edges.len() - 1) as f32 / n as f32;
            let (a, b) = (edges[at as usize], edges[(at.ceil() as usize).min(edges.len() - 1)]);
            a + (b - a) * at.fract()
        };
        for (i, c) in typed.enumerate() {
            let g = &mut out[c];
            let (before, after) = if turned[c] { (edge(n - i), edge(n - i - 1)) } else { (edge(i), edge(i + 1)) };
            (g.chr, g.pos.x, g.advance_width) = (chars[c], before, after - before);
            g.first_vertex = word[0].first_vertex;
        }
    }
    // One more for the cursor after the last letter. It also tells that the row is ready.
    let last = *out.last().unwrap_or(&first);
    let (x, vertex) = (last.pos.x + last.advance_width, row.visuals.glyph_vertex_range.end as u32);
    let mut end = last;
    (end.chr, end.pos.x, end.advance_width, end.first_vertex) = (END, x, 0.0, vertex);
    out.push(end);
    row.glyphs = out;
}

/// Adds a text box that uses `layouter`. `text` is what it holds now.
pub fn edit(ui: &mut Ui, id: egui::Id, text: &str, edit: egui::TextEdit<'_>) -> egui::Response {
    if !text.chars().any(tayya_text::is_arabic) || text.contains('\n') {
        return ui.add(edit.id(id));
    }
    // The left key goes to the left, which is on to the next letter.
    if ui.memory(|m| m.has_focus(id)) && text.chars().find(|c| c.is_alphabetic()).is_some_and(tayya_text::is_arabic) {
        ui.input_mut(|i| {
            for e in &mut i.events {
                if let egui::Event::Key { key, .. } = e {
                    *key = match *key {
                        egui::Key::ArrowLeft => egui::Key::ArrowRight,
                        egui::Key::ArrowRight => egui::Key::ArrowLeft,
                        k => k,
                    };
                }
            }
        });
    }
    let out = edit.id(id).show(ui);
    let response = out.response.response;
    let Some(row) = out.galley.rows.first().filter(|r| r.row.glyphs.last().is_some_and(|g| g.chr == END)) else { return response };
    let count = row.glyphs.len() - 1;
    let left = out.galley_pos.x + row.pos.x;
    // A press goes to the nearest place between two letters, and a drag selects from there.
    let near = |p: egui::Pos2| {
        let far = |i: &usize| (left + row.glyphs[*i].pos.x - p.x).abs();
        egui::text::CCursor::new((0..=count).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0))
    };
    let (from, now) = ui.input(|i| (i.pointer.press_origin(), i.pointer.interact_pos()));
    let mut range = match (response.is_pointer_button_down_on(), from, now) {
        (true, Some(from), Some(now)) => Some(egui::text::CCursorRange::two(near(from), near(now))),
        _ => out.state.cursor.char_range().filter(|r| r.primary.index.0 > count || r.secondary.index.0 > count).map(|mut r| {
            r.primary.index.0 = r.primary.index.0.min(count);
            r.secondary.index.0 = r.secondary.index.0.min(count);
            r
        }),
    };
    if let (true, Some(now)) = (response.double_clicked(), now) {
        // The word under the mouse.
        let at = near(now).index.0.min(count.saturating_sub(1));
        let gap = |i: usize| row.glyphs[i].chr.is_whitespace();
        let start = (0..=at).rev().find(|i| gap(*i)).map_or(0, |i| i + 1);
        let end = (at..count).find(|i| gap(*i)).unwrap_or(count).max(start);
        range = Some(egui::text::CCursorRange::two(egui::text::CCursor::new(start), egui::text::CCursor::new(end)));
    }
    if range.is_some() {
        let mut state = out.state;
        state.cursor.set_char_range(range);
        state.store(ui.ctx(), id);
    }
    response
}

/// Moves the words of every row that has Arabic in it.
pub fn fix(g: Arc<Galley>) -> Arc<Galley> {
    let ready = g.rows.iter().any(|r| r.glyphs.last().is_some_and(|g| g.chr == END));
    if ready || !g.job.text.chars().any(tayya_text::is_arabic) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_moves_to_the_left_through_arabic() {
        let mut ready = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 100.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut ready, true) {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            let text = "عطر 12 سم";
            let mut order = layouter(FontId::proportional(16.0), Color32::BLACK);
            let g = order(ui, &text, 0.0);
            let places: Vec<f32> = g.rows[0].glyphs.iter().map(|g| g.pos.x).collect();
            assert_eq!(places.len(), text.chars().count() + 1);
            // The first word stands on the right, the last one on the left. Numbers are read to the right.
            assert!((places[0] - g.rows[0].size.x).abs() < 1.5, "{places:?}");
            for (a, b) in [(1, 0), (2, 1), (3, 2), (4, 3), (4, 5), (7, 4), (8, 7), (9, 8)] {
                assert!(places[a] < places[b], "{a} {b} {places:?}");
            }
        });
        h.run();
    }
}
