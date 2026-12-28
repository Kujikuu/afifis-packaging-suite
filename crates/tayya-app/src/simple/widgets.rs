//! Controls of the easy view: large, with their names in plain words.

use crate::lang::tr;
use crate::theme::pal;
use eframe::egui::{self, pos2, text::CCursor, text::CCursorRange, vec2, Align2, FontId, Id, Margin, Rect, Response, Sense, Stroke, StrokeKind, TextEdit, Ui};
use tayya_model::expr::{eval, show as num, Values};

/// A size with its name in front and its unit behind. Every key that makes a number changes it at
/// once, so the box follows while typing. `focus` puts the cursor in it.
pub fn size_box(ui: &mut Ui, id: Id, name: &str, value: f64, unit: &str, focus: bool) -> Option<f64> {
    let c = pal(ui);
    // The row can be clicked, but Tab goes from box to box.
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::CLICK);
    let field = Rect::from_min_max(pos2(r.right() - 132.0, r.top()), r.max);
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(name), FontId::proportional(crate::theme::LARGE), c.ink);
    ui.painter().text(field.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, tr(unit), FontId::proportional(crate::theme::TEXT), c.muted);

    let kept = id.with("text");
    let had = ui.memory(|m| m.has_focus(id));
    let shown = num(value, 2);
    let mut text = if had { ui.data(|d| d.get_temp::<String>(kept)).unwrap_or(shown.clone()) } else { shown.clone() };
    let inner = Rect::from_min_max(field.min, field.max - vec2(34.0, 0.0));
    let edit = TextEdit::singleline(&mut text)
        .id(id)
        .font(crate::theme::figures(crate::theme::HEAD))
        .frame(egui::Frame::NONE.inner_margin(Margin { left: 10, right: 2, top: 8, bottom: 6 }))
        .desired_width(inner.width() - 12.0);
    let t = ui.put(inner, edit).labelled_by(resp.id);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    let on = t.has_focus();
    let edge = if on { Stroke::new(1.6, c.accent) } else { Stroke::new(1.0, if resp.hovered() || t.hovered() { c.muted } else { c.line }) };
    ui.painter().rect_stroke(field, 6.0, edge, StrokeKind::Inside);
    if resp.clicked() || focus {
        ui.memory_mut(|m| m.request_focus(id));
    }
    if t.gained_focus() || focus {
        // Typing replaces the old value.
        ui.data_mut(|d| d.insert_temp(kept, shown.clone()));
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(shown.chars().count()))));
        st.store(ui.ctx(), id);
        ui.ctx().request_repaint();
        return None;
    }
    if t.changed() {
        ui.data_mut(|d| d.insert_temp(kept, text.clone()));
    }
    let new = if t.changed() || t.lost_focus() { eval(&text, &Values::default()).ok().filter(|v| v.is_finite() && *v > 0.0) } else { None };
    new.filter(|v| (v - value).abs() > 1e-9 && num(*v, 2) != shown)
}

/// One of a few choices next to each other.
pub fn choice(ui: &mut Ui, names: &[&str], now: usize) -> Option<usize> {
    let c = pal(ui);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 7.0, c.button);
    // All as wide as each other, or as wide as their words when one of them is long.
    let font = FontId::proportional(crate::theme::TEXT);
    let words: Vec<f32> = names.iter().map(|n| ui.painter().layout_no_wrap(tr(*n), font.clone(), c.ink).size().x).collect();
    let part = w / names.len() as f32;
    let left_over = (w - words.iter().sum::<f32>()) / names.len() as f32;
    let equal = words.iter().all(|x| x + 14.0 < part);
    let mut at = r.left();
    let mut out = None;
    for (i, n) in names.iter().enumerate() {
        let wide = if equal { part } else { words[i] + left_over };
        let b = Rect::from_min_size(pos2(at, r.top()), vec2(wide, r.height())).shrink(2.5);
        at += wide;
        let resp = ui.interact(b, ui.scope_id().with(("choice", names[0], i)), Sense::click());
        if i == now {
            ui.painter().rect(b, 5.0, c.panel, Stroke::new(1.0, c.line), StrokeKind::Inside);
        }
        let ink = if i == now || resp.hovered() { c.ink } else { c.muted };
        ui.painter().text(b.center(), Align2::CENTER_CENTER, tr(*n), font.clone(), ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == now, *n));
        if resp.clicked() && i != now {
            out = Some(i);
        }
    }
    out
}

/// A plain button as wide as the panel, with an icon in front.
pub fn wide_button(ui: &mut Ui, icon: &str, text: &str) -> Response {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let w = &ui.visuals().widgets;
    ui.painter().rect_filled(r, 6.0, if resp.hovered() { w.hovered.weak_bg_fill } else { w.inactive.weak_bg_fill });
    let g = crate::rtl::line(ui.painter(), &tr(text), FontId::proportional(crate::theme::LARGE), c.ink);
    let lead = if icon.is_empty() { 0.0 } else { 26.0 };
    let x = r.center().x - (g.size().x + lead) / 2.0;
    if !icon.is_empty() {
        crate::icons::draw(ui.painter(), Rect::from_center_size(pos2(x + 9.0, r.center().y), vec2(18.0, 18.0)), icon, c, false);
    }
    ui.painter().galley(pos2(x + lead, r.center().y - g.size().y / 2.0), g, c.ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// Text that opens and closes what is under it. True while it is open.
pub fn fold_out(ui: &mut Ui, name: &str) -> bool {
    let c = pal(ui);
    let id = Id::unique(("fold out", name));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let at = Rect::from_center_size(pos2(r.left() + 6.0, r.center().y), vec2(14.0, 14.0));
    let ink = if resp.hovered() { c.ink } else { c.muted };
    crate::icons::draw_in(ui.painter(), at, if open { "down" } else { "right" }, ink);
    ui.painter().text(r.left_center() + vec2(17.0, 0.0), Align2::LEFT_CENTER, tr(name), FontId::proportional(crate::theme::LARGE), ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open
}
