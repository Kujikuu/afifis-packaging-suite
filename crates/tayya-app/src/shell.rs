//! The frame around the drawing: menus, toolbars, the style and value bars, drawing tabs,
//! tables on the right and the status bar.

use crate::app::{App, Table};
use crate::command::Cmd;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::tools::{Kind, Tool};
use crate::widgets::{edit_box, icon_button, sheet_tab, Edit};
use crate::{canvas, menus, panels, start, toolbar, view3d};
use eframe::egui::{self, pos2, vec2, Align, Frame, Id, Layout, Margin, Panel, Rect, Response, Sense, Stroke, Ui};
use std::sync::Mutex;
use tayya_model::{DrawingKind, Process};

/// Where the drawing area was in the last frame, for zooming from a menu.
static CANVAS: Mutex<Rect> = Mutex::new(Rect::NOTHING);

pub fn remember_canvas(r: Rect) {
    *CANVAS.lock().unwrap_or_else(|e| e.into_inner()) = r;
}

pub fn last_canvas() -> Rect {
    *CANVAS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.prefs.simple {
        crate::simple::show(app, ui);
        return;
    }
    let c = pal(ui);
    let bar = |m: Margin| Frame::new().fill(c.chrome).inner_margin(m);
    Panel::top("menu").frame(bar(Margin::symmetric(6, 2))).show_separator_line(false).show(ui, |ui| menus::bar(app, ui));
    let open = app.doc().is_some();
    if open {
        Panel::top("tools").frame(bar(Margin { left: 6, right: 6, top: 0, bottom: 4 })).show_separator_line(true).show(ui, |ui| toolbar::show(app, ui));
        Panel::top("values").frame(bar(Margin::symmetric(8, 3))).show_separator_line(true).exact_size(34.0).show(ui, |ui| value_bar(app, ui));
    }
    Panel::bottom("status").frame(bar(Margin::symmetric(10, 2))).exact_size(25.0).show(ui, |ui| status(app, ui));
    if !open {
        egui::CentralPanel::default().frame(Frame::new().fill(c.panel)).show(ui, |ui| start::show(app, ui));
        return;
    }
    if app.titles().len() > 1 {
        Panel::top("projects").frame(bar(Margin::same(0))).exact_size(27.0).show(ui, |ui| project_tabs(app, ui));
    }
    if app.prefs.show_tables {
        Panel::right("tables").frame(Frame::new().fill(c.panel)).resizable(true).default_size(444.0).size_range(280.0..=760.0).show(ui, |ui| tables(app, ui));
    }
    Panel::bottom("drawings").frame(bar(Margin::same(0))).exact_size(27.0).show(ui, |ui| drawing_tabs(app, ui));
    egui::CentralPanel::default().frame(Frame::new().fill(c.canvas)).show(ui, |ui| {
        remember_canvas(ui.max_rect());
        if app.doc().is_some_and(Doc::is_3d) {
            crate::mirror::keep_live(ui, ui.max_rect(), |ui| view3d::show(app, ui));
        } else {
            crate::mirror::keep_live(ui, ui.max_rect(), |ui| canvas::show(app, ui));
        }
    });
}

// ---- Style and value bar ----------------------------------------------------------------------

fn value_bar(app: &mut App, ui: &mut Ui) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let one_up = app.doc().is_some_and(Doc::is_one_up);
        if one_up {
            style_box(app, ui);
            toolbar::divider(ui, 24.0);
            for c in [Cmd::PickCrossing, Cmd::PickInside, Cmd::PickOutside, Cmd::PickLasso] {
                ui.spacing_mut().item_spacing.x = 0.0;
                small_button(app, ui, c);
            }
            filter_button(app, ui);
            small_button(app, ui, Cmd::ToggleSnap);
            toolbar::divider(ui, 24.0);
            ui.spacing_mut().item_spacing.x = 5.0;
            app.with_doc(|app, d| tool_values(app, d, ui));
        } else if app.doc().is_some_and(Doc::is_3d) {
            app.with_doc(|_, d| panels::animation::bar(d, ui));
        } else {
            app.with_doc(|_, d| panels::details::bar(d, ui));
        }
    });
}

fn small_button(app: &mut App, ui: &mut Ui, c: Cmd) {
    toolbar::tool_button(app, ui, c, 26.0);
}

/// The current style, and quick buttons for the usual ones. With a selection they restyle it.
fn style_box(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let dark = ui.visuals().dark_mode;
    let Some(d) = app.doc_mut() else { return };
    let current = d.style;
    let styles: Vec<_> = d.project.styles.iter().filter(|s| !matches!(s.process, Process::Nick)).cloned().collect();
    let mut chosen = None;
    crate::widgets::combo("style").width(150.0).height(420.0).selected_text(tr(d.project.style(current).name.clone())).show_ui(ui, |ui| {
        ui.set_min_width(200.0);
        for s in &styles {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::click());
            if resp.hovered() || s.id == current {
                ui.painter().rect_filled(r, 4.0, if s.id == current { c.accent_soft } else { c.hover });
            }
            line_sample(ui, Rect::from_min_size(r.min + vec2(8.0, 0.0), vec2(30.0, r.height())), s, dark);
            ui.painter().text(pos2(r.left() + 48.0, r.center().y), egui::Align2::LEFT_CENTER, tr(&s.name), egui::FontId::proportional(theme::TEXT), c.ink);
            if resp.clicked() {
                chosen = Some(s.id);
                ui.close();
            }
        }
    });
    ui.spacing_mut().item_spacing.x = 2.0;
    use tayya_model::style as st;
    for id in [st::CUTTING, st::CREASING, st::PERFORATING, st::HALF_CUTTING, st::CUT_CREASE, st::BLEED, st::AXES] {
        let s = d.project.style(id);
        let (r, resp) = ui.allocate_exact_size(vec2(22.0, 24.0), Sense::click());
        if id == current || resp.hovered() {
            ui.painter().rect_filled(r.shrink(0.5), 4.0, if id == current { c.accent_soft } else { c.hover });
        }
        line_sample(ui, r.shrink2(vec2(3.0, 0.0)), s, dark);
        if resp.on_hover_text(tr(&s.name)).clicked() {
            chosen = Some(id);
        }
    }
    if let Some(id) = chosen {
        d.style = id;
        if !d.sel.is_empty() && d.tool.tool == Tool::Select {
            let sel = d.sel.clone();
            d.restyle(&sel, id);
        }
    }
}

pub fn line_sample(ui: &Ui, r: Rect, s: &tayya_model::Style, dark: bool) {
    let st = Stroke::new(s.weight.clamp(1.2, 3.0) + 0.5, theme::drawing_color(s.color, dark));
    let p = [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)];
    if s.pattern.is_empty() {
        ui.painter().line_segment(p, st);
    } else {
        ui.painter().extend(egui::Shape::dashed_line(&p, st, s.pattern[0].min(6.0), s.pattern.get(1).copied().unwrap_or(3.0).min(4.0)));
    }
}

fn filter_button(app: &mut App, ui: &mut Ui) {
    let r = icon_button(ui, "filter", 26.0, app.filter.is_some(), "Areas select only this style");
    let styles: Vec<_> = app.doc().map(|d| d.project.styles.iter().map(|s| (s.id, s.name.clone())).collect()).unwrap_or_default();
    egui::Popup::menu(&r).show(|ui| {
        if ui.selectable_label(app.filter.is_none(), tr("All styles")).clicked() {
            app.filter = None;
        }
        for (id, n) in styles {
            if ui.selectable_label(app.filter == Some(id), tr(n)).clicked() {
                app.filter = Some(id);
            }
        }
    });
}

/// Value boxes of the running tool, or facts about the selection.
pub fn tool_values(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    if d.tool.tool == Tool::Select {
        selection_facts(d, ui);
        return;
    }
    let name = d.placing.as_ref().filter(|_| d.tool.tool == Tool::Component).map_or(tool_name(d.tool.tool).to_string(), |p| p.def.title.clone());
    ui.label(egui::RichText::new(tr(name)).font(theme::strong(theme::TEXT)));
    ui.add_space(4.0);
    let values = d.eval(d.active).values.clone();
    let mut go = false;
    let focus = d.tool.focus.take();
    for i in 0..d.tool.fields.len() {
        let f = &mut d.tool.fields[i];
        if f.kind == Kind::Toggle {
            let mut on = f.on();
            if crate::widgets::check(ui, &mut on, f.key).changed() {
                f.text = if on { "1".into() } else { "0".into() };
            }
            continue;
        }
        ui.label(egui::RichText::new(tr(f.key)).color(c.muted));
        let id = Id::unique(("tool value", f.key));
        let width = if f.kind == Kind::Text { 170.0 } else { 62.0 };
        let mut text = f.text.clone();
        if focus == Some(i) {
            ui.memory_mut(|m| m.request_focus(id));
            // What was typed on the drawing starts the value; the keys after it land in the box.
            if let Some(t) = app.typed.take() {
                text = t;
                select(ui, id, text.chars().count(), text.chars().count());
            } else {
                select(ui, id, 0, text.chars().count());
            }
        }
        let bad = f.value.is_none() && !f.text.is_empty() && f.kind != Kind::Text;
        let mut order = crate::rtl::layouter(egui::FontId::proportional(theme::TEXT), if bad { c.bad } else { c.ink });
        let now = text.clone();
        let edit = egui::TextEdit::singleline(&mut text)
            .layouter(&mut order)
            .desired_width(width)
            .margin(Margin::symmetric(5, 3))
            .align(egui::Align2::LEFT_CENTER)
            .text_color_opt(if bad { Some(c.bad) } else { None });
        let r = theme::field(ui, |ui| crate::rtl::edit(ui, id, &now, edit));
        if r.gained_focus() && focus != Some(i) {
            select(ui, id, 0, text.chars().count());
            ui.ctx().request_repaint();
        }
        if r.changed() || text != f.text {
            f.locked = f.kind == Kind::Live && !text.trim().is_empty();
            f.text = text;
            f.value = tayya_model::expr::eval(&f.text, &values).ok();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            go = true;
        }
    }
    if go {
        let say = d.enter(app.mouse);
        app.say(say);
    }
    if matches!(d.tool.tool, Tool::ArrayLinear) && ui.button(tr("Apply")).clicked() {
        let say = d.enter(None);
        app.say(say);
    }
    if matches!(d.tool.tool, Tool::Spline) && d.tool.picks.len() > 1 && ui.button(tr("Finish")).clicked() {
        let say = d.enter(None);
        app.say(say);
    }
}

/// Selects a part of the text in a box.
fn select(ui: &Ui, id: Id, from: usize, to: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(from), CCursor::new(to))));
    st.store(ui.ctx(), id);
}

pub fn tool_name(t: Tool) -> &'static str {
    match t {
        Tool::PlaceImage => "Image",
        Tool::PasteAt => "Paste",
        Tool::Component => "Component",
        t => Cmd::ALL.iter().find(|c| c.tool() == Some(t)).map_or("Change", |c| c.label()).trim_end_matches("..."),
    }
}

fn selection_facts(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let list = d.selected();
    let show = |v: f64| tayya_model::expr::show(v, 2);
    let text = match list.as_slice() {
        [] => return,
        [o] => {
            let part = tayya_model::component::instance_of(o.id)
                .and_then(|i| d.project.one_up(d.active)?.instances.iter().find(|x| x.id == i).map(|x| x.component.clone()));
            let from = part.and_then(|p| d.component(&p)).map_or(String::new(), |p| format!("   part of {}", p.title));
            let what = match &o.geom {
                tayya_model::Geom::Curve(k) => match k {
                    tayya_geom::Curve::Line { a, b } => format!("Line   length {}   angle {}°", show(k.len()), show((*b - *a).angle().to_degrees())),
                    tayya_geom::Curve::Arc { r, .. } if k.is_closed() => format!("Circle   radius {}", show(*r)),
                    tayya_geom::Curve::Arc { r, sweep, .. } => {
                        format!("Arc   radius {}   sweep {}°   length {}", show(*r), show(sweep.to_degrees().abs()), show(k.len()))
                    }
                    tayya_geom::Curve::Bezier { .. } => format!("Curve   length {}", show(k.len())),
                },
                tayya_model::Geom::Point(p) => format!("Point   {}, {}", show(p.x), show(p.y)),
                tayya_model::Geom::Text { .. } => "Text".into(),
                tayya_model::Geom::Dim(_) => "Dimension".into(),
                tayya_model::Geom::Picture(p) => format!("Image   {}", p.name),
                tayya_model::Geom::Code(c) => crate::simple::code_name(c.kind).into(),
                tayya_model::Geom::Hatch { .. } => "Hatch".into(),
            };
            format!("{what}   {}{from}", d.project.style(o.style).name)
        }
        many => {
            let b = many.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
            let len: f64 = many.iter().filter_map(|o| o.as_curve()).map(tayya_geom::Curve::len).sum();
            format!("{} objects   {} × {}   total length {}", many.len(), show(b.w()), show(b.h()), show(len))
        }
    };
    ui.label(egui::RichText::new(tr(text)).color(c.ink));
}

// ---- Tabs, tables, status ---------------------------------------------------------------------

pub fn kind_icon(k: &DrawingKind) -> &'static str {
    match k {
        DrawingKind::OneUp(_) => "flat",
        DrawingKind::Model3D(_) => "box3d",
        DrawingKind::Layout(_) => "layout",
        DrawingKind::Dieboard(_) => "dieboard",
        DrawingKind::Stripping(_) => "strip",
        DrawingKind::Varnish(_) => "varnish",
        DrawingKind::Counterplate(_) => "counterplate",
        DrawingKind::Cam(_) => "cam",
        DrawingKind::Print(_) => "page",
    }
}
pub fn kind_name(k: &DrawingKind) -> &'static str {
    match k {
        DrawingKind::OneUp(_) => "Flat drawing",
        DrawingKind::Model3D(_) => "3D",
        DrawingKind::Layout(_) => "Layout",
        DrawingKind::Dieboard(_) => "Dieboard",
        DrawingKind::Stripping(_) => "Stripping dies",
        DrawingKind::Varnish(_) => "Varnish plate",
        DrawingKind::Counterplate(_) => "Counterplate",
        DrawingKind::Cam(_) => "Tool path",
        DrawingKind::Print(_) => "Print drawing",
    }
}

pub fn tables_for(k: &DrawingKind) -> &'static [Table] {
    match k {
        DrawingKind::OneUp(_) => &[Table::Parameters, Table::Components, Table::Cost, Table::Styles, Table::Drawings, Table::Dimensions],
        DrawingKind::Model3D(_) => &[Table::Animation, Table::Panels, Table::Goods, Table::Dimensions, Table::Parameters, Table::Drawings],
        DrawingKind::Layout(_) => &[Table::Details, Table::Cost, Table::Parameters, Table::Styles, Table::Drawings],
        _ => &[Table::Details, Table::Styles, Table::Drawings],
    }
}

fn table_name(t: Table, k: &DrawingKind) -> &'static str {
    match t {
        Table::Components => "Components",
        Table::Parameters => "Parameters",
        Table::Cost => "Cost",
        Table::Styles => "Styles",
        Table::Drawings => "Drawings",
        Table::Dimensions => "Dimensions",
        Table::Animation => "Animation",
        Table::Panels => "Panels",
        Table::Goods => "Contents",
        Table::Details => kind_name(k),
    }
}

fn tables(app: &mut App, ui: &mut Ui) {
    let Some(kind) = app.doc().and_then(Doc::kind).cloned() else { return };
    let c = pal(ui);
    Panel::bottom("table tabs").frame(Frame::new().fill(c.chrome)).exact_size(27.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for t in tables_for(&kind) {
                if sheet_tab(ui, table_name(*t, &kind), "", app.table == *t).clicked() {
                    app.set_table(*t);
                }
            }
        });
    });
    egui::CentralPanel::default().frame(Frame::new().fill(c.panel)).show(ui, |ui| {
        // Wide contents are cut here. They may not push the drawing aside.
        let r = ui.available_rect_before_wrap();
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(r));
        ui.shrink_clip_rect(r);
        ui.spacing_mut().item_spacing.y = 0.0;
        match app.table {
            Table::Components => panels::components::show(app, ui),
            Table::Parameters => drop(app.with_doc(|app, d| panels::parameters::show(app, d, ui))),
            Table::Cost => drop(app.with_doc(|_, d| panels::cost::show(d, ui))),
            Table::Styles => drop(app.with_doc(|_, d| panels::styles::show(d, ui))),
            Table::Drawings => panels::drawings::show(app, ui),
            Table::Dimensions => drop(app.with_doc(|_, d| panels::dimensions::show(d, ui))),
            Table::Animation => drop(app.with_doc(|_, d| panels::animation::show(d, ui))),
            Table::Panels => drop(app.with_doc(|_, d| panels::animation::parts(d, ui))),
            Table::Goods => drop(app.with_doc(|app, d| panels::goods::show(app, d, ui))),
            Table::Details => drop(app.with_doc(|app, d| panels::details::show(app, d, ui))),
        }
    });
}

fn project_tabs(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, t) in app.titles().iter().enumerate() {
            let r = sheet_tab(ui, t, "", i == app.at);
            if r.clicked() {
                app.go_to_doc(i);
            }
            if r.middle_clicked() {
                app.go_to_doc(i);
                app.queue.push(Cmd::CloseProject);
            }
        }
    });
}

fn drawing_tabs(app: &mut App, ui: &mut Ui) {
    let Some(d) = app.doc() else { return };
    let list: Vec<(u32, String, &'static str)> = d.project.drawings.iter().map(|x| (x.id, x.name.clone(), kind_icon(&x.kind))).collect();
    let active = d.active;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let on = app.prefs.show_tables;
        if icon_button(ui, if on { "right" } else { "left" }, 26.0, false, if on { "Hide the tables" } else { "Show the tables" }).clicked() {
            app.queue.push(Cmd::ToggleTables);
        }
        let more = icon_button(ui, "more", 26.0, false, "All drawings");
        egui::Popup::menu(&more).show(|ui| {
            for (id, name, _) in &list {
                if ui.selectable_label(*id == active, tr(name)).clicked() {
                    app.go_to_drawing(*id);
                }
            }
        });
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (id, name, icon) in &list {
                        let r = sheet_tab(ui, name, icon, *id == active);
                        // A drawing opened from somewhere else has to show its tab.
                        let seen = Id::unique("tab in view");
                        if *id == active && ui.data(|m| m.get_temp(seen)) != Some((active, list.len())) {
                            r.scroll_to_me(None);
                            ui.data_mut(|m| m.insert_temp(seen, (active, list.len())));
                        }
                        if r.clicked() {
                            app.go_to_drawing(*id);
                        }
                        drawing_menu(app, &r, *id, name);
                    }
                });
            });
        });
    });
}

/// Rename and delete, on a right click.
pub fn drawing_menu(app: &mut App, r: &Response, id: u32, name: &str) {
    r.context_menu(|ui| {
        ui.set_min_width(200.0);
        let key = Id::unique(("rename", id));
        if let (_, Edit::Done(t)) = edit_box(ui, key, name, name, 180.0, true, None) {
            if let (Some(d), false) = (app.doc_mut(), t.trim().is_empty()) {
                d.change("Rename drawing", |p| {
                    if let Some(x) = p.drawing_mut(id) {
                        x.name = t.trim().into();
                    }
                });
            }
            ui.close();
        }
        if ui.button(tr("Delete drawing")).clicked() {
            delete_drawing(app, id);
            ui.close();
        }
    });
}

pub fn delete_drawing(app: &mut App, id: u32) {
    let Some(d) = app.doc_mut() else { return };
    let flats = d.project.drawings.iter().filter(|x| matches!(x.kind, DrawingKind::OneUp(_))).count();
    if flats == 1 && matches!(d.project.drawing(id).map(|x| &x.kind), Some(DrawingKind::OneUp(_))) {
        app.fail("A project keeps at least one flat drawing");
        return;
    }
    d.change("Delete drawing", |p| p.delete_drawing(id));
    if d.project.drawing(d.active).is_none() {
        d.active = d.project.drawings.first().map_or(0, |x| x.id);
    }
    app.after_switch();
}

/// Work that still goes on, with a way to stop it. Drawn from right to left.
pub fn running(app: &mut App, ui: &mut Ui) {
    for j in &app.jobs.list {
        if ui.button(tr("Cancel")).clicked() {
            j.cancel();
        }
        ui.add(egui::Spinner::new().size(theme::LARGE));
        ui.label(tr(&j.title));
    }
}

fn fresh(app: &App) -> bool {
    app.message.as_ref().is_some_and(|m| m.2.elapsed().as_secs_f32() < if m.1 { 9.0 } else { 5.0 })
}

/// What went wrong is shown over the window, and so is everything where there is no status bar.
fn over_the_window(app: &App) -> bool {
    use crate::simple::Step;
    let no_bar = app.prefs.simple && (app.doc().is_none() || app.simple.home || app.simple.step == Step::Files);
    app.message.as_ref().is_some_and(|m| m.1) || no_bar
}

/// A short message at the bottom of the window. A click takes it away.
pub fn toast(app: &mut App, ctx: &egui::Context) {
    let Some((text, bad, _)) = app.message.clone().filter(|_| fresh(app) && over_the_window(app)) else { return };
    let c = theme::of(ctx.global_style().visuals.dark_mode);
    let area = egui::Area::new(Id::unique("message")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -44.0));
    let shown = area.show(ctx, |ui| {
        Frame::new().fill(c.accent).corner_radius(9.0).inner_margin(Margin::symmetric(16, 11)).show(ui, |ui| {
            ui.set_max_width(560.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                crate::icons::draw_in(ui.painter(), r, if bad { "warning" } else { "check" }, c.on_accent);
                ui.add(egui::Label::new(egui::RichText::new(tr(text)).size(theme::LARGE).color(c.on_accent)).wrap());
            });
        });
        ui.interact(ui.min_rect(), Id::unique("message click"), Sense::click())
    });
    if shown.inner.clicked() {
        app.message = None;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
}

pub fn status(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        if let (Some((text, bad, _)), true) = (&app.message, fresh(app) && !over_the_window(app)) {
            ui.label(egui::RichText::new(tr(text)).color(if *bad { c.bad } else { c.good }));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        } else if let Some(t) = app.chord_text() {
            ui.label(egui::RichText::new(tr(t)).color(c.accent));
        } else if let Some(d) = app.doc() {
            let hint = match d.kind() {
                Some(DrawingKind::Model3D(_)) if d.tool.tool == Tool::Select => {
                    "Drag to turn the box. Hold the right button to move it. Space plays the folding."
                }
                Some(DrawingKind::Layout(_)) if d.tool.tool == Tool::Select => "Click a blank to select it, and drag it to move it. Alt copies while dragging.",
                Some(DrawingKind::OneUp(_)) | Some(DrawingKind::Dieboard(_)) => {
                    d.tool.tool.hint(if d.tool.tool == Tool::Component { 0 } else { d.tool.picks.len() })
                }
                _ => d.tool.tool.hint(d.tool.picks.len()),
            };
            let easy = app.prefs.simple && d.tool.tool == Tool::Select && matches!(d.kind(), Some(DrawingKind::OneUp(_)));
            let hint = match app.simple.step {
                crate::simple::Step::Size if easy => "Click a flap to change its sizes.",
                crate::simple::Step::Sheet if easy => "Next come the files for the printer and the die maker.",
                _ if easy => "Drag a picture to move it. Drag its corners to change its size.",
                _ => hint,
            };
            ui.label(egui::RichText::new(tr(hint)).color(c.muted));
        } else {
            ui.label(egui::RichText::new(tr("Ready")).color(c.muted));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            running(app, ui);
            let show = |v: f64| format!("{v:.2}");
            if let (Some(p), Some(d)) = (app.mouse, app.doc()) {
                if !d.is_3d() && !(app.prefs.simple && d.tool.tool == Tool::Select) {
                    ui.label(egui::RichText::new(tr(format!("X {}   Y {}", show(p.x), show(p.y)))).color(c.muted));
                }
            }
            let problems = app
                .with_doc(|_, d| {
                    if d.is_3d() {
                        d.fold(d.active).map(|f| f.structure.problems.clone()).unwrap_or_default()
                    } else {
                        d.derive(d.active).problems.clone()
                    }
                })
                .unwrap_or_default();
            if !problems.is_empty() {
                let n = if problems.len() == 1 { "1 problem".to_string() } else { format!("{} problems", problems.len()) };
                let r = ui.add(egui::Label::new(egui::RichText::new(tr(n)).color(c.bad)).sense(Sense::click()));
                if r.on_hover_text(tr(problems.join("\n"))).clicked() {
                    app.queue.push(Cmd::CheckDesign);
                }
            }
        });
    });
}
