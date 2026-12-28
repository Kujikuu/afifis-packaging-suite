//! Small building blocks of the interface: icon buttons, tabs, value boxes.

use crate::lang::tr;
use crate::{
    icons,
    theme::{self, pal},
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Id, Rect, Response, Sense, Stroke, TextEdit, Ui, Vec2};

/// A flat button with only an icon. The tooltip carries its name.
pub fn icon_button(ui: &mut Ui, icon: &str, size: f32, selected: bool, tip: &str) -> Response {
    let enabled = ui.is_enabled();
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let c = pal(ui);
    if ui.is_rect_visible(r) {
        let bg = if selected || resp.is_pointer_button_down_on() {
            Some(c.accent_soft)
        } else if resp.hovered() && enabled {
            Some(c.hover)
        } else {
            None
        };
        if let Some(bg) = bg {
            ui.painter().rect_filled(r.shrink(0.5), 4.0, bg);
        }
        let at = r.shrink((size - 20.0).max(4.0) / 2.0);
        if selected && enabled {
            icons::draw_in(ui.painter(), at, icon, c.accent);
        } else {
            icons::draw(ui.painter(), at, icon, c, !enabled);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tr(tip)).on_disabled_hover_text(tr(tip))
    }
}

/// Text tabs with a line under the open one.
pub fn tab(ui: &mut Ui, text: &str, open: bool) -> Response {
    let c = pal(ui);
    let color = if open { c.ink } else { c.muted };
    let g = crate::rtl::line(ui.painter(), &tr(text), FontId::proportional(theme::TEXT), color);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 24.0), Sense::click());
    if resp.hovered() && !open {
        ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), 4.0, c.hover);
    }
    ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, color);
    if open {
        ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 7.0, r.bottom() - 2.0), pos2(r.right() - 7.0, r.bottom())), 1.0, c.accent);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, text));
    resp
}

/// Tabs along the bottom edge, as on a stack of sheets.
pub fn sheet_tab(ui: &mut Ui, text: &str, icon: &str, open: bool) -> Response {
    let c = pal(ui);
    let color = if open { c.ink } else { c.muted };
    let g = crate::rtl::line(ui.painter(), &tr(text), FontId::proportional(theme::TEXT), color);
    let lead = if icon.is_empty() { 0.0 } else { 20.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 17.0 + lead, 26.0), Sense::click());
    let fill = if open {
        c.panel
    } else if resp.hovered() {
        c.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, 0.0, fill);
    if open {
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), 0.0, c.accent);
    }
    ui.painter().vline(r.right() - 0.5, r.y_range().shrink(if open { 0.0 } else { 6.0 }), Stroke::new(1.0, c.line));
    if !icon.is_empty() {
        icons::draw(ui.painter(), Rect::from_center_size(pos2(r.left() + 17.0, r.center().y), Vec2::splat(15.0)), icon, c, !open);
    }
    ui.painter().galley(pos2(r.left() + 9.0 + lead, r.center().y - g.size().y / 2.0), g, color);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, text));
    resp
}

/// A list to choose from that shows the choice.
pub fn combo(id: &str) -> egui::ComboBox<'_> {
    egui::ComboBox::from_id_salt(id).icon(|ui: &Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool| crate::toolbar::chevron(ui, r, pal(ui).muted))
}

/// What a value box gave back.
pub enum Edit {
    Nothing,
    /// Text is being typed; not final yet.
    Typing(String),
    Done(String),
}

/// A box that shows `shown`, and `source` while it is being edited. Enter or leaving it keeps
/// the text, Esc drops it.
pub fn edit_box(ui: &mut Ui, id: Id, source: &str, shown: &str, width: f32, frame: bool, color: Option<Color32>) -> (Response, Edit) {
    let temp = id.with("text");
    let had = ui.memory(|m| m.has_focus(id));
    let mut text = if had {
        ui.data(|d| d.get_temp::<String>(temp)).unwrap_or_else(|| source.to_string())
    } else if frame {
        shown.to_string()
    } else {
        tr(shown)
    };
    let mut order = crate::rtl::layouter(theme::figures(theme::TEXT), color.unwrap_or(pal(ui).ink));
    let now = text.clone();
    let mut e = TextEdit::singleline(&mut text)
        .layouter(&mut order)
        .desired_width(width)
        .margin(egui::Margin::symmetric(5, 3))
        .clip_text(true)
        .align(egui::Align2::LEFT_CENTER)
        .text_color_opt(color);
    if !frame && !had {
        e = e.frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(6, 4)));
    }
    let r = theme::field(ui, |ui| crate::rtl::edit(ui, id, &now, e));
    if r.gained_focus() {
        ui.data_mut(|d| d.insert_temp(temp, source.to_string()));
        // Typing replaces the old value at once.
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(source.chars().count()))));
        st.store(ui.ctx(), id);
        ui.ctx().request_repaint();
        return (r, Edit::Nothing);
    }
    if r.changed() && !r.lost_focus() {
        ui.data_mut(|d| d.insert_temp(temp, text.clone()));
        return (r, Edit::Typing(text));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(temp));
        let dropped = ui.input(|i| i.key_pressed(egui::Key::Escape));
        return (r, if dropped || text == source { Edit::Nothing } else { Edit::Done(text) });
    }
    (r, Edit::Nothing)
}

/// A labelled number for settings: typed as a value or a small sum.
pub fn number(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, v: &mut f64, width: f32) -> bool {
    let shown = tayya_model::expr::show(*v, 3);
    let id = ui.scope_id().with(id);
    if let (_, Edit::Done(t)) = edit_box(ui, id, &shown, &shown, width, true, None) {
        if let Ok(n) = tayya_model::expr::eval(&t, &tayya_model::expr::Values::default()) {
            *v = n;
            return true;
        }
    }
    false
}

/// The one filled button of a dialog.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let c = pal(ui);
    let mut r = ui.add(
        egui::Button::new(egui::RichText::new(tr(text)).font(theme::strong(theme::TEXT)).color(c.on_accent))
            .fill(c.accent)
            .stroke(Stroke::NONE)
            .min_size(vec2(84.0, 28.0)),
    );
    // Enter presses the main button, unless it just finished a text box.
    if r.enabled() && !ui.data(|d| d.get_temp::<bool>(Id::unique("typing"))).unwrap_or(false) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        r.flags |= egui::response::Flags::FAKE_PRIMARY_CLICKED;
    }
    r
}
pub fn plain(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(tr(text)).min_size(vec2(84.0, 28.0)))
}

/// Heading of a block of settings.
pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    let c = pal(ui);
    ui.label(egui::RichText::new(tr(text)).font(theme::strong(theme::TEXT)).color(c.ink));
    ui.add_space(1.0);
}

/// Small grey text.
pub fn note(ui: &mut Ui, text: &str) -> Response {
    let c = pal(ui);
    ui.label(egui::RichText::new(tr(text)).color(c.muted))
}

/// A row that can be clicked and stays marked, for lists.
pub fn list_row(ui: &mut Ui, text: &str, icon: &str, selected: bool, indent: f32) -> Response {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
    if ui.is_rect_visible(r) {
        if selected || resp.hovered() {
            ui.painter().rect_filled(r, 4.0, if selected { c.accent_soft } else { c.hover });
        }
        let mut x = r.left() + 7.0 + indent;
        if !icon.is_empty() {
            icons::draw(ui.painter(), Rect::from_center_size(pos2(x + 8.0, r.center().y), Vec2::splat(16.0)), icon, c, false);
            x += 22.0;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(tr(text), FontId::proportional(theme::TEXT), c.ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((r.right() - x - 4.0).max(10.0));
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, c.ink);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    resp
}

/// Head row of our tables.
pub fn table_head(ui: &mut Ui, cells: &[(&str, f32)]) {
    let c = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, c.chrome);
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, c.line));
    let mut x = r.left();
    for (t, w) in cells {
        ui.painter().text(pos2(x + 7.0, r.center().y), Align2::LEFT_CENTER, tr(*t), FontId::proportional(theme::NOTE), c.muted);
        x += w;
    }
}

/// Cells of one row next to each other, with a thin line below.
pub fn table_row<R>(ui: &mut Ui, height: f32, selected: bool, add: impl FnOnce(&mut Ui, Rect) -> R) -> (Response, R) {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if selected {
        ui.painter().rect_filled(r, 0.0, c.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, c.hover.gamma_multiply(0.55));
    }
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, c.line.gamma_multiply(0.7)));
    let v = add(ui, r);
    (resp, v)
}

/// Text cut to fit in a cell.
pub fn cell_text(ui: &Ui, r: Rect, text: &str, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(tr(text), FontId::proportional(theme::TEXT), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - 9.0).max(8.0));
    let g = crate::rtl::fix(ui.painter().layout_job(job));
    ui.painter().galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, color);
}

/// Splits a row into cells of the given widths.
pub fn cells<const N: usize>(r: Rect, widths: [f32; N]) -> [Rect; N] {
    let mut x = r.left();
    widths.map(|w| {
        let c = Rect::from_min_max(pos2(x, r.top()), pos2((x + w).min(r.right()), r.bottom()));
        x += w;
        c
    })
}

/// Puts a widget exactly inside a cell.
pub fn in_cell<R>(ui: &mut Ui, r: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 2.0;
    child.shrink_clip_rect(r);
    add(&mut child)
}

/// Tick box with its name.
pub fn check(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let p = pal(ui);
    let color = if ui.is_enabled() { p.ink } else { p.muted };
    let text = crate::rtl::line(ui.painter(), &tr(label), FontId::proportional(theme::TEXT), color);
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let (r, mut resp) = ui.allocate_exact_size(vec2(16.0 + gap + text.size().x, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let b = Rect::from_center_size(pos2(r.left() + 8.0, r.center().y), Vec2::splat(15.0));
    let edge = if resp.has_focus() || resp.hovered() { p.accent } else { p.muted.gamma_multiply(0.7) };
    if *on {
        ui.painter().rect_filled(b, 3.0, if ui.is_enabled() { p.accent } else { p.muted });
        let tick = [vec2(-3.6, 0.2), vec2(-1.1, 2.8), vec2(3.8, -2.8)].map(|v| b.center() + v);
        ui.painter().add(egui::Shape::line(tick.to_vec(), Stroke::new(1.7, p.on_accent)));
    } else {
        ui.painter().rect(b, 3.0, p.panel, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
    ui.painter().galley(pos2(b.right() + gap, r.center().y - text.size().y / 2.0), text, color);
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), state, label));
    resp
}
