//! The 2D drawing area: looking around, catching points, selecting, dragging, and showing
//! what the running tool is about to make.

use crate::act::object;
use crate::app::{App, PickMode};
use crate::doc::{Doc, View2};
use crate::icons;
use crate::lang::tr;
use crate::paint2d::{Brush, Look, Screen};
use crate::theme::{self, Palette};
use crate::tools::{shape, Kind, Needs, Pick, Tool};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use std::collections::BTreeSet;
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_model::{component::instance_of, Code, DrawingKind, Geom, ObjId, Object, Placed, Snap};

/// What the mouse is doing while its button is down.
#[derive(Clone, Default)]
pub enum Drag {
    #[default]
    None,
    Area {
        from: Pos2,
        path: Vec<Pos2>,
    },
    ZoomArea(Pos2),
    Grip {
        before: Object,
        grip: usize,
    },
    Move {
        from: P2,
        before: Vec<Object>,
    },
    Blanks {
        from: P2,
        before: Vec<Placed>,
    },
}

const REACH: f32 = 8.0;

fn is_picture(o: &Object) -> bool {
    matches!(o.geom, Geom::Picture(_))
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    app.canvas = rect;
    let c = theme::pal(ui);
    let dark = ui.visuals().dark_mode;
    ui.painter().rect_filled(rect, 0.0, c.canvas);
    let Some(mut doc) = app.take_doc() else { return };
    let id = doc.active;
    let screen = view(app, &mut doc, ui, rect, &resp);
    let mut derived = doc.derive(id);
    // While the box gets its size, the pictures on it would only be in the way.
    if app.prefs.simple && app.simple.step == crate::simple::Step::Size && derived.objects.iter().any(is_picture) {
        let objects = derived.objects.iter().filter(|o| !is_picture(o)).cloned().collect();
        derived = std::sync::Arc::new(crate::doc::Derived { objects, problems: derived.problems.clone(), ..Default::default() });
    }
    let p = ui.painter_at(rect);

    if app.prefs.grid {
        grid(&p, &screen, app.prefs.grid_step, c);
    }
    let editable = doc.is_one_up();
    let simple = app.prefs.simple;
    if app.prefs.axes && editable && !simple {
        axes(&p, &screen, c);
    }

    // Where the mouse is, and what it caught.
    let raw = resp.hover_pos().or_else(|| resp.interact_pointer_pos());
    let tool = doc.tool.tool;
    let wants_snap = tool != Tool::Select || matches!(app.drag, Drag::Grip { .. } | Drag::Move { .. });
    let free = raw.map(|q| screen.from(q));
    let mut pick = free.map(Pick::at);
    if let (Some(q), true) = (free, wants_snap && editable) {
        let from = doc.tool.picks.last().map(|p| p.p);
        pick = Some(catch(app, &mut doc, &derived.objects, &screen, q, from));
    }
    let shift = ui.input(|i| i.modifiers.shift);
    if let Some(pk) = &mut pick {
        if wants_snap && editable {
            // A caught point wins over Shift, typed values win over both.
            let held = doc.tool.hold(pk.p, shift && pk.on.is_none());
            if !held.near(pk.p, 1e-9) {
                *pk = Pick::at(held);
            }
            if raw.is_some() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) || doc.tool.fields.iter().any(|f| f.kind == Kind::Live && f.text.is_empty()) {
                doc.tool.follow(pk.p);
            }
        }
    }
    let under = free.and_then(|q| hit(&doc, &derived.objects, q, screen.mm(6.0)));
    app.mouse = pick.map(|p| p.p);

    // Drawing.
    let glue = doc.project.one_up(id).is_some_and(|o| o.show_glue).then(|| doc.glue(id));
    let brush = Brush { p: &p, s: screen, project: &doc.project, dark, weight: 1.0 };
    let seen = screen.seen().grow(screen.mm(20.0));
    let page = derived.page;
    if let Some((w, h)) = page {
        let r = Rect::from_two_pos(screen.to(pt(0.0, 0.0)), screen.to(pt(w, h)));
        p.rect_filled(rect, 0.0, if dark { Color32::from_rgb(18, 18, 17) } else { crate::brand::LIGHT });
        p.rect(r, 0.0, Color32::WHITE, Stroke::new(1.0, c.line), StrokeKind::Outside);
    }
    let brush = Brush { dark: dark && page.is_none(), ..brush };
    let bad: BTreeSet<usize> = derived.troubles.iter().flat_map(|t| t.at.iter().copied()).collect();
    let hover = under.filter(|_| raw.is_some() && matches!(app.drag, Drag::None) && points_at_objects(tool) && (editable || tool != Tool::Select));
    let hover_blank = if !editable && tool == Tool::Select { free.and_then(|q| blank_at(&derived, q)) } else { None };
    let pointed = app.pointed.take().filter(|_| editable);
    // Pictures lie under all the lines, whenever they were added.
    let order = |pictures: bool| derived.objects.iter().enumerate().filter(move |(_, o)| is_picture(o) == pictures);
    for (i, o) in order(true).chain(order(false)) {
        if !doc.project.is_shown(o) || !(o.bbox().touches(&seen) || matches!(o.geom, Geom::Dim(_))) {
            continue;
        }
        let owner = derived.owner.get(i).copied().flatten();
        let mut plain = None;
        if let (Geom::Dim(d), true, true) = (&o.geom, simple && editable, o.is_generated()) {
            // The easy view shows only the main sizes, by their names.
            let shown = |r: &&tayya_model::Param| r.name == d.label && r.group == "Main" && app.simple.step == crate::simple::Step::Size;
            let Some(row) = doc.table().rows.iter().find(shown) else { continue };
            let value = tayya_model::expr::show(d.shape(1.0).value, 2);
            plain = Some(Object { geom: Geom::Dim(tayya_model::Dim { label: format!("{} {value}", tr(&row.note)), ..d.clone() }), ..o.clone() });
        }
        // Words that a sheet or a die writes beside itself, like Gripper.
        if matches!((&o.geom, editable, owner), (Geom::Text { .. }, false, None)) {
            plain = Some(crate::paint2d::translated(o));
        }
        let o = plain.as_ref().unwrap_or(o);
        let look = if doc.sel.contains(&o.id) || owner.is_some_and(|n| doc.sel_placed.contains(&n)) {
            Look::Selected
        } else if owner.is_some_and(|n| bad.contains(&n)) {
            Look::Bad
        } else if Some(o.id) == hover
            || (pointed.is_some() && tayya_model::component::instance_of(o.id) == pointed)
            || (owner.is_some() && owner == hover_blank)
        {
            Look::Hovered
        } else {
            Look::Normal
        };
        brush.object(o, look, Some(&mut app.pictures));
    }
    if let Some(g) = &glue {
        crate::glue::paint(&brush, g);
    }
    if let Some(w) = &derived.die {
        // Rules with too little wood between them.
        for t in &w.tight {
            brush.line(t.line.iter().map(|p| screen.to(*p)).collect(), Stroke::new(7.0, c.warn.gamma_multiply(0.45)), &[]);
        }
    }
    if let Some(plan) = &derived.plan {
        tool_path(&brush, plan, c);
    }
    if editable && (app.prefs.points || tool == Tool::Component) {
        let ev = doc.eval(id);
        for (_, _, q) in ev.points.iter() {
            p.circle(screen.to(*q), 3.4, c.canvas, Stroke::new(1.5, c.pick));
        }
    }

    if simple && editable && tool == Tool::Select {
        mark_side(app, &mut doc, &p, &screen, free.filter(|_| raw.is_some() && matches!(app.drag, Drag::None)), c);
    }

    if simple && editable {
        crate::simple::mark_findings(app, &p, &screen);
    }

    interact(app, &mut doc, ui, &resp, &screen, &derived, pick, under, hover_blank);
    if editable {
        preview(app, &mut doc, &p, &screen, dark, c, pick, under);
        if tool == Tool::Select {
            for o in doc.selected().iter().filter(|o| !o.is_generated()).take(60) {
                for g in grips(o) {
                    p.rect(Rect::from_center_size(screen.to(g), Vec2::splat(7.0)), 1.0, c.canvas, Stroke::new(1.4, c.pick), StrokeKind::Middle);
                }
            }
        }
        if !simple || doc.rear {
            side_marker(ui, &mut doc, rect, c);
        }
    }
    if let (Some(pk), true) = (pick, wants_snap && editable && raw.is_some()) {
        snap_mark(&p, screen.to(pk.p), pk.snap, c);
    }
    draw_drag(app, &p, &screen, raw, c);
    if editable && derived.objects.is_empty() && tool == Tool::Select {
        p.text(
            rect.center() - vec2(0.0, 14.0),
            Align2::CENTER_CENTER,
            tr("Draw with the tools above, or drag a component in from the right"),
            FontId::proportional(13.0),
            c.muted,
        );
    }

    let cursor = match tool {
        Tool::Pan => CursorIcon::Grab,
        Tool::ZoomWindow => CursorIcon::ZoomIn,
        Tool::Select if hover.is_some() || hover_blank.is_some() => CursorIcon::PointingHand,
        Tool::Select => CursorIcon::Default,
        _ => CursorIcon::Crosshair,
    };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(cursor);
    }
    if resp.secondary_clicked() && doc.is_one_up() {
        if let Some(id) = under.filter(|id| !doc.sel.contains(id)) {
            doc.sel = [id].into();
        }
    }
    app.put_doc(doc);
    context_menu(app, &resp);
}

fn points_at_objects(t: Tool) -> bool {
    matches!(t.needs(), Needs::Objects(_))
        || matches!(t, Tool::Select | Tool::LineTangent | Tool::Parallel | Tool::DimRadius | Tool::DimDiameter | Tool::DimAngle)
}

// ---- Looking around ---------------------------------------------------------------------------

/// Works out the visible part, after the wheel, the middle button and the pan tool had their say.
fn view(app: &mut App, doc: &mut Doc, ui: &Ui, rect: Rect, resp: &egui::Response) -> Screen {
    let id = doc.active;
    if app.fit || !doc.views.now.contains_key(&id) {
        let area = doc.extent(id);
        let s = Screen::fit(rect, area, 76.0);
        doc.views.now.insert(id, s.view);
        // The first frame may still have an unfinished size.
        app.fit = rect.width() < 50.0;
        ui.ctx().request_repaint();
    }
    let mut s = Screen { rect, view: doc.views.now[&id], rear: doc.rear && doc.is_one_up() };
    let (scroll, zoom, ctrl) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.modifiers.command));
    if resp.contains_pointer() {
        let mut k = f64::from(zoom);
        if zoom == 1.0 && !ctrl && app.trackpad {
            // Two fingers move the drawing, a pinch zooms.
            s.view.center = s.view.center + pt(-f64::from(scroll.x) * if s.rear { -1.0 } else { 1.0 }, f64::from(scroll.y)) / s.view.scale;
        } else if zoom == 1.0 && !ctrl {
            k = f64::from((scroll.y * 0.0045).exp());
        }
        if let (Some(q), true) = (ui.input(|i| i.pointer.hover_pos()), (k - 1.0).abs() > 1e-6) {
            zoom_at(&mut s, q, k);
        }
    }
    // The space bar moves the drawing, as in other design programs.
    let space = ui.input(|i| i.key_down(egui::Key::Space)) && ui.memory(|m| m.focused().is_none());
    if space && resp.contains_pointer() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let panning = resp.dragged_by(PointerButton::Middle) || ((space || doc.tool.tool == Tool::Pan) && resp.dragged_by(PointerButton::Primary));
    if panning {
        let d = resp.drag_delta();
        s.view.center = s.view.center + pt(-f64::from(d.x) * if s.rear { -1.0 } else { 1.0 }, f64::from(d.y)) / s.view.scale;
    }
    doc.views.now.insert(id, s.view);
    s
}

pub fn zoom_at(s: &mut Screen, q: Pos2, k: f64) {
    let before = s.from(q);
    s.view.scale = (s.view.scale * k).clamp(0.005, 2000.0);
    let after = s.from(q);
    s.view.center = s.view.center + (before - after);
}

pub fn remember_view(doc: &mut Doc) {
    if let Some(v) = doc.views.now.get(&doc.active) {
        doc.views.before.push((doc.active, *v));
        if doc.views.before.len() > 40 {
            doc.views.before.remove(0);
        }
    }
}

fn zoom_to(doc: &mut Doc, s: &Screen, area: BBox) {
    if area.w().max(area.h()) > 1e-6 {
        remember_view(doc);
        doc.views.now.insert(doc.active, Screen::fit(s.rect, area, 20.0).view);
    }
}

pub fn zoom_area(doc: &mut Doc, rect: Rect, area: BBox) {
    zoom_to(doc, &Screen { rect, view: View2 { center: pt(0.0, 0.0), scale: 1.0 }, rear: false }, area);
}

// ---- Catching points --------------------------------------------------------------------------

fn catch(app: &App, doc: &mut Doc, objects: &[Object], s: &Screen, q: P2, from: Option<P2>) -> Pick {
    let reach = s.mm(REACH);
    if doc.tool.tool == Tool::Component {
        if let Some((_, p)) = doc.control_point(q, reach * 1.4) {
            return Pick { p, on: None, snap: Snap::End };
        }
    }
    if app.prefs.snap {
        let near: Vec<&Object> = objects.iter().filter(|o| doc.project.is_shown(o) && o.bbox().grow(reach).contains(q)).collect();
        let mut best: Option<(f64, Pick)> = None;
        let offer = |best: &mut Option<(f64, Pick)>, d: f64, p: Pick| {
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                *best = Some((d, p));
            }
        };
        for o in &near {
            for (p, snap) in o.snap_points() {
                // Middles give way to ends that are nearly as close.
                let extra = if snap == Snap::End { 0.0 } else { reach * 0.15 };
                let on = o.as_curve().map(|c| (o.id, c.nearest(p).0)).filter(|_| snap != Snap::Center);
                offer(&mut best, p.dist(q) + extra, Pick { p, on, snap });
            }
        }
        let curves: Vec<(ObjId, &Curve)> = near.iter().filter_map(|o| Some((o.id, o.as_curve()?))).filter(|(_, c)| c.nearest(q).1 < reach).take(12).collect();
        for (i, a) in curves.iter().enumerate() {
            for b in &curves[i + 1..] {
                for (t, _, p) in a.1.intersect(b.1) {
                    offer(&mut best, p.dist(q) + reach * 0.1, Pick { p, on: Some((a.0, t)), snap: Snap::Crossing });
                }
            }
        }
        if best.is_none() {
            // Square to the object when a line is being drawn, else the nearest place on it.
            for (id, c) in &curves {
                if let Some(f) = from {
                    let (t, d) = c.nearest(f);
                    let foot = c.at(t);
                    if d > 1e-6 && t > 1e-6 && t < 1.0 - 1e-6 {
                        offer(&mut best, foot.dist(q), Pick { p: foot, on: Some((*id, t)), snap: Snap::OnLine });
                    }
                }
            }
        }
        if best.is_none() {
            for (id, c) in &curves {
                let (t, d) = c.nearest(q);
                if d < reach * 0.7 {
                    offer(&mut best, d, Pick { p: c.at(t), on: Some((*id, t)), snap: Snap::OnLine });
                }
            }
        }
        if let Some((_, p)) = best {
            return p;
        }
    }
    if q.len() < reach && app.prefs.axes {
        return Pick { p: pt(0.0, 0.0), on: None, snap: Snap::Crossing };
    }
    if app.prefs.snap_grid && app.prefs.grid_step > 0.0 {
        let g = app.prefs.grid_step;
        return Pick { p: pt((q.x / g).round() * g, (q.y / g).round() * g), on: None, snap: Snap::Grid };
    }
    Pick::at(q)
}

pub fn hit(doc: &Doc, objects: &[Object], q: P2, reach: f64) -> Option<ObjId> {
    let locked = &doc.project.locked_layers;
    objects
        .iter()
        .filter(|o| doc.project.is_shown(o) && !locked.contains(&o.layer))
        .filter(|o| o.bbox().grow(reach + 4.0).contains(q) || matches!(o.geom, Geom::Dim(_)))
        .map(|o| {
            // Filled things cover a lot, so lines on top of them go first.
            let extra = if matches!(o.geom, Geom::Curve(_) | Geom::Point(_) | Geom::Dim(_)) { 0.0 } else { reach * 0.99 };
            (o.distance(q) + extra, o.id)
        })
        .filter(|x| x.0 <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}

/// Blank of a layout under the mouse.
fn blank_at(d: &crate::doc::Derived, q: P2) -> Option<usize> {
    let mut boxes: Vec<(usize, BBox)> = vec![];
    for (o, owner) in d.objects.iter().zip(&d.owner) {
        let Some(n) = owner else { continue };
        match boxes.iter_mut().find(|b| b.0 == *n) {
            Some(b) => b.1 = b.1.union(o.bbox()),
            None => boxes.push((*n, o.bbox())),
        }
    }
    let list = |n: usize| d.objects.iter().zip(&d.owner).filter(move |x| *x.1 == Some(n)).filter_map(|x| x.0.as_curve().copied());
    boxes.into_iter().filter(|b| b.1.contains(q)).map(|b| b.0).find(|n| {
        let c: Vec<Curve> = list(*n).collect();
        tayya_geom::region::Graph::build(&c, 0.02).faces.iter().any(|f| f.region.contains(q))
    })
}

// ---- Mouse and keys ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn interact(
    app: &mut App,
    doc: &mut Doc,
    ui: &Ui,
    resp: &egui::Response,
    s: &Screen,
    d: &crate::doc::Derived,
    pick: Option<Pick>,
    under: Option<ObjId>,
    blank: Option<usize>,
) {
    let tool = doc.tool.tool;
    let (add, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.shift, i.modifiers.alt));
    let start = ui.input(|i| i.pointer.press_origin());
    let editable = doc.is_one_up();

    // With the space bar down the hand moves the drawing, see `view`.
    let hand = ui.input(|i| i.key_down(egui::Key::Space));
    if resp.drag_started_by(PointerButton::Primary) && !hand {
        if let Some(from) = start {
            app.drag = start_drag(app, doc, s, d, from, add);
        }
    }
    if resp.dragged_by(PointerButton::Primary) {
        if let (Some(q), Some(at)) = (resp.interact_pointer_pos(), pick) {
            keep_dragging(app, doc, q, at.p, alt);
        }
    }
    if resp.drag_stopped_by(PointerButton::Primary) {
        end_drag(app, doc, s, d, resp.interact_pointer_pos(), add);
    }

    if resp.clicked_by(PointerButton::Primary) {
        ui.memory_mut(|m| m.stop_text_input());
        match tool {
            Tool::Pan | Tool::ZoomWindow => {}
            Tool::Select if editable && app.prefs.simple => easy_click(app, doc, pick.map(|p| p.p), under, add),
            Tool::Select if editable => select_click(doc, under, add),
            Tool::Select => {
                if !add {
                    doc.sel_placed.clear();
                }
                if let Some(n) = blank {
                    if !doc.sel_placed.remove(&n) {
                        doc.sel_placed.insert(n);
                    }
                }
            }
            Tool::PlaceImage => {
                if let (Some(pic), Some(at)) = (app.picture.clone(), pick) {
                    let g = doc.picture(&pic, at.p);
                    doc.add_objects("Image", vec![object(g, doc.style)]);
                    doc.tool.start(Tool::Select);
                }
            }
            Tool::PasteAt => {
                if let Some(at) = pick {
                    app.paste_at(doc, at.p);
                }
            }
            _ => {
                if let Some(at) = pick {
                    let say = doc.click(at, under);
                    app.say(say);
                }
            }
        }
    }
    if resp.double_clicked_by(PointerButton::Primary) {
        match tool {
            Tool::Select if editable && !app.prefs.simple => {
                if let Some(id) = under {
                    match instance_of(id) {
                        Some(i) if doc.project.one_up(doc.active).is_some_and(|o| !o.restyled.contains_key(&id)) => app.open_component(doc, i),
                        _ => app.open_properties(),
                    }
                }
            }
            Tool::Spline => {
                // The double click also added its place twice.
                let n = doc.tool.picks.len();
                if n >= 2 && doc.tool.picks[n - 1].p.near(doc.tool.picks[n - 2].p, s.mm(3.0)) {
                    doc.tool.picks.pop();
                }
                let say = doc.enter(None);
                app.say(say);
            }
            _ => {}
        }
    }

    let typing = ui.ctx().egui_wants_keyboard_input();
    if typing || app.dialog_open() {
        return;
    }
    if ui.input(|i| i.key_pressed(Key::Enter)) {
        let say = doc.enter(pick.map(|p| p.p).or(app.mouse));
        app.say(say);
    }
    if tool == Tool::Component && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab)) {
        doc.tool.toggle("Mirror");
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        escape(app, doc);
    }
    // A number typed while drawing goes to the first live box.
    let typed: String = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect());
    let typed = typed.starts_with(|c: char| c.is_ascii_digit() || "-.(".contains(c)).then_some(typed);
    if let (Some(t), true) = (typed, tool != Tool::Select) {
        let order = ["Length", "Radius", "Width", "Diameter", "Distance", "Height", "Rotation", "Factor", "Sweep", "Radius X", "Radius Y", "dX", "X"];
        let i = order.iter().find_map(|k| doc.tool.fields.iter().position(|f| f.key == *k && f.kind == Kind::Live));
        if let Some(i) = i {
            doc.tool.focus = Some(i);
            app.typed = Some(t);
        }
    }
    let step = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
    for (k, v) in [(Key::ArrowLeft, pt(-1.0, 0.0)), (Key::ArrowRight, pt(1.0, 0.0)), (Key::ArrowUp, pt(0.0, 1.0)), (Key::ArrowDown, pt(0.0, -1.0))] {
        if ui.input(|i| i.key_pressed(k)) && tool == Tool::Select {
            let m = Xf::translate(v * step);
            if !doc.sel.is_empty() {
                let say = doc.transform_selection("Move", &[m], false);
                app.say(say);
            } else if !doc.sel_placed.is_empty() {
                move_blanks(doc, "Move", |_| m);
            }
        }
    }
}

/// Steps back: first the clicks, then the tool, then the selection.
pub fn escape(app: &mut App, doc: &mut Doc) {
    app.drag = Drag::None;
    if doc.tool.tool == Tool::Component && doc.placing.as_ref().is_some_and(|p| !p.to.is_empty()) {
        if let Some(p) = &mut doc.placing {
            p.to.clear();
        }
        doc.tool.picks.clear();
    } else if !doc.tool.picks.is_empty() {
        doc.tool.again();
    } else if doc.tool.tool != Tool::Select {
        doc.placing = None;
        doc.tool.start(Tool::Select);
    } else {
        doc.sel.clear();
        doc.sel_placed.clear();
    }
}

/// A click in the easy view: a size, a part of the box, a picture, or a line that was drawn.
fn easy_click(app: &mut App, doc: &mut Doc, at: Option<P2>, under: Option<ObjId>, add: bool) {
    let Some(q) = at else { return };
    if app.simple.to_side {
        crate::simple::put_on_side(app, doc, q);
        return;
    }
    let own = under.filter(|id| tayya_model::component::instance_of(*id).is_none());
    app.simple.part = None;
    if own.is_some() {
        select_click(doc, own, add);
        return;
    }
    doc.sel.clear();
    if app.simple.step != crate::simple::Step::Size {
        return;
    }
    // A click on a size puts the cursor in its box.
    let size = under.and_then(|id| doc.eval(doc.active).find(id).cloned());
    if let Some(Geom::Dim(d)) = size.map(|o| o.geom) {
        app.simple.focus = Some(d.label);
        return;
    }
    app.simple.part = crate::simple::side_at(doc, q).and_then(|s| s.1).filter(|i| crate::simple::has_sizes(doc, *i));
}

/// Shows what a click would take: the side under the mouse, and the part that is open.
fn mark_side(app: &mut App, doc: &mut Doc, p: &egui::Painter, s: &Screen, mouse: Option<P2>, c: &Palette) {
    let taking = app.simple.to_side || app.simple.step == crate::simple::Step::Size;
    let fill = |outline: &[P2], color: Color32| {
        let r = tayya_geom::poly::Region { outer: outline.to_vec(), holes: vec![] };
        let (points, tris) = tayya_geom::poly::triangulate(&r);
        let mut m = egui::Mesh::default();
        points.iter().for_each(|q| m.colored_vertex(s.to(*q), color));
        tris.iter().for_each(|t| m.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32));
        p.add(Shape::mesh(m));
    };
    if let Some(part) = app.simple.part {
        let ev = doc.eval(doc.active);
        for ((_, at), _) in ev.panels.iter().zip(&ev.panel_of).filter(|(_, i)| **i == part) {
            if let Some((o, _)) = crate::simple::side_at(doc, *at) {
                fill(&o, c.pick.gamma_multiply(0.16));
            }
        }
    }
    if let (Some(q), true) = (mouse, taking) {
        let side = crate::simple::side_at(doc, q);
        if let Some((o, _)) = side.filter(|s| app.simple.to_side || s.1.is_some_and(|i| crate::simple::has_sizes(doc, i))) {
            fill(&o, c.pick.gamma_multiply(0.09));
        }
    }
}

fn select_click(doc: &mut Doc, under: Option<ObjId>, add: bool) {
    if !add {
        doc.sel.clear();
    }
    if let Some(id) = under {
        if !doc.sel.remove(&id) {
            doc.sel.insert(id);
        }
    }
}

fn start_drag(app: &App, doc: &mut Doc, s: &Screen, d: &crate::doc::Derived, from: Pos2, add: bool) -> Drag {
    let p = s.from(from);
    match doc.tool.tool {
        Tool::ZoomWindow => return Drag::ZoomArea(from),
        Tool::Select => {}
        _ => return Drag::None,
    }
    if doc.is_one_up() {
        for o in doc.selected().into_iter().filter(|o| !o.is_generated()) {
            if let Some(grip) = grips(&o).iter().position(|g| s.to(*g).distance(from) < 7.0) {
                return Drag::Grip { before: o, grip };
            }
        }
        let under = hit(doc, &d.objects, p, s.mm(6.0));
        if let (Some(id), false) = (under, add) {
            if !doc.sel.contains(&id) {
                doc.sel = [id].into();
            }
            // Component lines stay where their parameters put them.
            let before: Vec<Object> = doc.selected();
            if before.iter().all(|o| !o.is_generated()) {
                return Drag::Move { from: p, before };
            }
        }
    } else if let Some(n) = blank_at(d, p) {
        if !doc.sel_placed.contains(&n) {
            if !add {
                doc.sel_placed.clear();
            }
            doc.sel_placed.insert(n);
        }
        if let Some(DrawingKind::Layout(l)) = doc.kind() {
            return Drag::Blanks { from: p, before: l.placed.clone() };
        }
    }
    let _ = app;
    Drag::Area { from, path: vec![from] }
}

fn keep_dragging(app: &mut App, doc: &mut Doc, q: Pos2, at: P2, copy: bool) {
    let id = doc.active;
    match &mut app.drag {
        Drag::Area { path, .. } => {
            if path.last().is_none_or(|l| l.distance(q) > 3.0) {
                path.push(q);
            }
        }
        Drag::Grip { before, grip } => {
            if let Some(new) = move_grip(before, *grip, at) {
                let oid = before.id;
                doc.change_running("Change shape", "grip", |p| {
                    if let Some(o) = p.one_up_mut(id).and_then(|one| one.free.iter_mut().find(|o| o.id == oid)) {
                        o.geom = new;
                    }
                });
            }
        }
        Drag::Move { from, before } => {
            let m = Xf::translate(at - *from);
            let list = before.clone();
            doc.change_running("Move", "move", |p| {
                let Some(one) = p.one_up_mut(id) else { return };
                for b in &list {
                    if let (Some(o), Some(n)) = (one.free.iter_mut().find(|o| o.id == b.id), b.transformed(&m).into_iter().next()) {
                        *o = n;
                    }
                }
            });
        }
        Drag::Blanks { from, before } => {
            let m = Xf::translate(at - *from);
            let (list, sel) = (before.clone(), doc.sel_placed.clone());
            doc.change_running(if copy { "Copy blanks" } else { "Move blanks" }, "blanks", |p| {
                let Some(DrawingKind::Layout(l)) = p.drawing_mut(id).map(|d| &mut d.kind) else { return };
                l.method = tayya_model::Method::Manual;
                l.placed = list.clone();
                for i in sel {
                    if let Some(b) = list.get(i) {
                        let moved = Placed { place: b.place.then(m), ..*b };
                        if copy {
                            l.placed.push(moved)
                        } else {
                            l.placed[i] = moved
                        }
                    }
                }
            });
        }
        Drag::ZoomArea(_) | Drag::None => {}
    }
}

pub fn move_blanks(doc: &mut Doc, what: &str, m: impl Fn(BBox) -> Xf) {
    let (id, sel) = (doc.active, doc.sel_placed.clone());
    let Some(DrawingKind::Layout(l)) = doc.kind().cloned() else { return };
    let blanks = doc.blanks_of(&l);
    doc.change(what, |p| {
        let Some(DrawingKind::Layout(l)) = p.drawing_mut(id).map(|d| &mut d.kind) else { return };
        l.method = tayya_model::Method::Manual;
        for i in sel {
            let Some(b) = l.placed.get_mut(i) else { continue };
            let area =
                blanks.iter().find(|x| x.id == b.source).map(|x| BBox::of(x.outlines.iter().flatten().map(|q| b.place.apply(*q)))).unwrap_or(BBox::EMPTY);
            b.place = b.place.then(m(area));
        }
    });
}

fn end_drag(app: &mut App, doc: &mut Doc, s: &Screen, d: &crate::doc::Derived, end: Option<Pos2>, add: bool) {
    let drag = std::mem::take(&mut app.drag);
    let Some(end) = end else { return };
    match drag {
        Drag::ZoomArea(from) => {
            zoom_to(doc, s, BBox::of([s.from(from), s.from(end)]));
            doc.tool.start(Tool::Select);
        }
        Drag::Area { from, path } => {
            let area = BBox::of([s.from(from), s.from(end)]);
            let lasso: Vec<P2> = path.iter().map(|q| s.from(*q)).collect();
            if !add {
                doc.sel.clear();
                doc.sel_placed.clear();
            }
            // To the right takes what lies inside, to the left also what is only touched.
            let touching = app.pick == PickMode::Crossing || (app.pick == PickMode::Auto && end.x < from.x);
            let fits = |o: &Object| {
                let b = o.bbox();
                match app.pick {
                    PickMode::Outside => !area.touches(&b),
                    PickMode::Lasso => points_of(o).iter().all(|q| tayya_geom::poly::contains(&lasso, *q)),
                    _ if area.contains_box(&b) => true,
                    _ => touching && crosses(o, &area),
                }
            };
            if doc.is_one_up() {
                let locked = doc.project.locked_layers.clone();
                let new: Vec<ObjId> = d
                    .objects
                    .iter()
                    .filter(|o| doc.project.is_shown(o) && !locked.contains(&o.layer) && app.filter.is_none_or(|f| f == o.style) && fits(o))
                    .map(|o| o.id)
                    .collect();
                doc.sel.extend(new);
            } else {
                let mut whole: std::collections::BTreeMap<usize, bool> = Default::default();
                for (o, owner) in d.objects.iter().zip(&d.owner) {
                    if let Some(n) = owner {
                        let e = whole.entry(*n).or_insert(!touching);
                        *e = if touching { *e || fits(o) } else { *e && fits(o) };
                    }
                }
                doc.sel_placed.extend(whole.into_iter().filter(|w| w.1).map(|w| w.0));
            }
        }
        _ => {}
    }
}

fn points_of(o: &Object) -> Vec<P2> {
    match o.as_curve() {
        Some(c) => c.flatten(0.5),
        None => o.bbox().corners().to_vec(),
    }
}

fn crosses(o: &Object, area: &BBox) -> bool {
    let Some(c) = o.as_curve() else { return area.touches(&o.bbox()) };
    if points_of(o).iter().any(|p| area.contains(*p)) {
        return true;
    }
    let q = area.corners();
    (0..4).any(|i| !c.intersect(&Curve::line(q[i], q[(i + 1) % 4])).is_empty())
}

// ---- Grips ------------------------------------------------------------------------------------

/// Points by which a selected object can be reshaped.
pub fn grips(o: &Object) -> Vec<P2> {
    match &o.geom {
        Geom::Curve(Curve::Bezier { p }) => p.to_vec(),
        Geom::Curve(Curve::Arc { c, r, .. }) if o.as_curve().is_some_and(Curve::is_closed) => {
            vec![*c, *c + pt(*r, 0.0), *c + pt(0.0, *r), *c - pt(*r, 0.0), *c - pt(0.0, *r)]
        }
        Geom::Curve(c) => vec![c.start(), c.end(), c.mid()],
        Geom::Point(p) => vec![*p],
        Geom::Text { at, .. } => vec![*at],
        Geom::Code(c) => c.corners()[..2].to_vec(),
        Geom::Picture(p) => [(0.5, 0.5), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0), (1.0, 0.0)].map(|q| p.place.apply(pt(q.0, q.1))).to_vec(),
        Geom::Dim(d) => vec![d.place],
        Geom::Hatch { .. } => vec![],
    }
}

fn move_grip(o: &Object, i: usize, to: P2) -> Option<Geom> {
    Some(match (&o.geom, i) {
        (Geom::Curve(Curve::Bezier { p }), i) => {
            let mut p = *p;
            p[i] = to;
            Geom::Curve(Curve::Bezier { p })
        }
        (Geom::Curve(c @ Curve::Arc { r, .. }), i) if c.is_closed() => {
            let Curve::Arc { c: m, .. } = c else { return None };
            Geom::Curve(if i == 0 { Curve::circle(to, *r) } else { Curve::circle(*m, m.dist(to).max(0.05)) })
        }
        (Geom::Curve(Curve::Line { a, b }), i) => Geom::Curve(match i {
            0 => Curve::line(to, *b),
            1 => Curve::line(*a, to),
            _ => {
                let d = to - a.lerp(*b, 0.5);
                Curve::line(*a + d, *b + d)
            }
        }),
        (Geom::Curve(c), i) => {
            // An arc keeps its other two points.
            let (a, m, b) = match i {
                0 => (to, c.mid(), c.end()),
                1 => (c.start(), c.mid(), to),
                _ => (c.start(), to, c.end()),
            };
            Geom::Curve(tayya_geom::arc_from_three_points(a, m, b)?)
        }
        (Geom::Point(_), _) => Geom::Point(to),
        (Geom::Text { height, angle, text, .. }, _) => Geom::Text { at: to, height: *height, angle: *angle, text: text.clone() },
        (Geom::Code(c), 0) => Geom::Code(Code { at: to, ..c.clone() }),
        // Braille has a fixed size, so its second grip only turns it.
        (Geom::Code(c), _) if c.is_braille() => Geom::Code(Code { angle: (to - c.at).angle(), ..c.clone() }),
        (Geom::Code(c), _) => Geom::Code(Code { size: (to - c.at).dot(P2::polar(1.0, c.angle)).max(3.0), ..c.clone() }),
        (Geom::Picture(p), i) => {
            let mid = p.place.apply(pt(0.5, 0.5));
            let m = if i == 0 {
                Xf::translate(to - mid)
            } else {
                // The opposite corner stays where it is.
                let corners = grips(o);
                let (here, base) = (corners[i], corners[(i + 1) % 4 + 1]);
                let k = ((to - base).dot((here - base).unit()) / here.dist(base)).max(0.02);
                Xf::about(base, Xf::scale(k, k))
            };
            Geom::Picture(tayya_model::Picture { place: p.place.then(m), ..p.clone() })
        }
        (Geom::Dim(d), _) => Geom::Dim(tayya_model::Dim { place: to, ..d.clone() }),
        _ => return None,
    })
}

// ---- Showing ----------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn preview(app: &mut App, doc: &mut Doc, p: &egui::Painter, s: &Screen, dark: bool, c: &Palette, pick: Option<Pick>, under: Option<ObjId>) {
    let tool = doc.tool.tool;
    let Some(at) = pick.map(|p| p.p) else { return };
    let mut list: Vec<Object> = vec![];
    let mut points: Vec<P2> = doc.tool.picks.iter().map(|p| p.p).collect();
    points.push(at);
    match tool {
        Tool::Component => list = doc.component_preview(at),
        Tool::PlaceImage => {
            if let Some(pic) = &app.picture {
                list.push(object(doc.picture(pic, at), doc.style));
            }
        }
        Tool::PasteAt => list = app.clip_at(at),
        Tool::Parallel if points.len() == 2 => list = doc.parallel(at),
        Tool::DimRadius | Tool::DimDiameter if points.len() == 2 => list = doc.object_dim(at),
        Tool::DimAngle if points.len() == 3 => list = doc.object_dim(at),
        Tool::Trim => {
            // The piece that would go is shown in the warning colour.
            let ev = doc.eval(doc.active);
            if let Some(o) = under.and_then(|id| ev.find(id)) {
                if let Some(k) = o.as_curve() {
                    let others: Vec<Curve> = ev.objects.iter().filter(|x| x.id != o.id).filter_map(|x| x.as_curve().copied()).collect();
                    let stay = tayya_model::edit::trim(k, &others, at);
                    let b = Brush { p, s: *s, project: &doc.project, dark, weight: 1.0 };
                    b.object(o, Look::Bad, None);
                    for q in stay {
                        b.curve(&q, Stroke::new(3.0, c.canvas), &[]);
                        b.object(&Object { geom: Geom::Curve(q), ..o.clone() }, Look::Normal, None);
                    }
                }
            }
        }
        Tool::Fillet | Tool::Chamfer if points.len() == 2 => {
            if let (Some((a, _)), Some(b)) = (doc.tool.picks[0].on, under) {
                let ev = doc.eval(doc.active);
                let get = |id| ev.find(id).and_then(|o: &Object| o.as_curve().copied());
                if let (Some(a), Some(b), true) = (get(a), get(b), a != b) {
                    let n = |k| doc.tool.num(k).unwrap_or(0.0);
                    let r = if tool == Tool::Fillet {
                        tayya_model::edit::fillet(&a, points[0], &b, at, n("Radius"))
                    } else {
                        tayya_model::edit::chamfer(&a, points[0], &b, at, n("Distance 1"), n("Distance 2"))
                    };
                    list.extend(r.into_iter().flat_map(|r| [r.0, r.1, r.2]).map(|k| Object::curve(doc.style, k)));
                }
            }
        }
        _ if matches!(tool.needs(), Needs::Selection(_)) && !doc.sel.is_empty() => {
            doc.note_selection_center();
            let picks = if tool == Tool::ArrayPolar || !doc.tool.picks.is_empty() { points.clone() } else { vec![] };
            let moves = doc.moves(&picks);
            let sel = doc.selected();
            list = moves.iter().take(400).flat_map(|m| sel.iter().flat_map(|o| o.transformed(m)).collect::<Vec<_>>()).collect();
            if let (Tool::Mirror | Tool::Translate, [a, b]) = (tool, points.as_slice()) {
                p.extend(Shape::dashed_line(&[s.to(*a), s.to(*b)], Stroke::new(1.0, c.pick), 5.0, 4.0));
            }
            if let (Tool::Rotate | Tool::Scale, [a, rest @ ..]) = (tool, points.as_slice()) {
                for q in rest {
                    p.extend(Shape::dashed_line(&[s.to(*a), s.to(*q)], Stroke::new(1.0, c.pick), 5.0, 4.0));
                }
            }
        }
        _ if matches!(tool.needs(), Needs::Points(_) | Needs::Many) => {
            let start = doc.tool.picks.first().copied().and_then(|k| doc.direction_at(&k));
            let mut picks = doc.tool.clone();
            picks.picks.push(Pick::at(at));
            list = shape(&picks, &points, start).into_iter().map(|g| object(g, doc.style)).collect();
        }
        _ => {}
    }
    let b = Brush { p, s: *s, project: &doc.project, dark, weight: 1.0 };
    let own = matches!(tool, Tool::Component);
    for o in &list {
        // Components keep their line colours, so cuts and creases can be told apart.
        b.object(o, if own || matches!(o.geom, Geom::Picture(_)) { Look::Normal } else { Look::Preview }, Some(&mut app.pictures));
    }
    for q in &points[..points.len() - 1] {
        p.circle_filled(s.to(*q), 3.0, c.pick);
    }
    if tool == Tool::Component {
        for (_, q) in doc.placing.iter().flat_map(|x| &x.to) {
            p.circle_filled(s.to(*q), 4.5, c.pick);
        }
    }
}

fn snap_mark(p: &egui::Painter, q: Pos2, snap: Snap, c: &Palette) {
    let st = Stroke::new(1.6, c.pick);
    let r = 5.0;
    let box_ = Rect::from_center_size(q, Vec2::splat(2.0 * r));
    match snap {
        Snap::End => drop(p.rect_stroke(box_, 0.0, st, StrokeKind::Middle)),
        Snap::Middle => drop(p.add(Shape::closed_line(vec![pos2(q.x, q.y - r), pos2(q.x + r, q.y + r), pos2(q.x - r, q.y + r)], st))),
        Snap::Center => drop(p.circle_stroke(q, r, st)),
        Snap::Quadrant => drop(p.add(Shape::closed_line(vec![pos2(q.x, q.y - r), pos2(q.x + r, q.y), pos2(q.x, q.y + r), pos2(q.x - r, q.y)], st))),
        Snap::Crossing | Snap::Grid => {
            p.line_segment([box_.left_top(), box_.right_bottom()], st);
            p.line_segment([box_.right_top(), box_.left_bottom()], st);
        }
        Snap::OnLine => drop(p.circle_filled(q, 3.0, c.pick)),
        Snap::Free => return,
    }
    if !matches!(snap, Snap::Grid | Snap::OnLine) {
        p.text(q + vec2(11.0, 14.0), Align2::LEFT_CENTER, tr(snap.label()), FontId::proportional(crate::theme::NOTE), c.muted);
    }
}

fn draw_drag(app: &App, p: &egui::Painter, _s: &Screen, now: Option<Pos2>, c: &Palette) {
    let Some(now) = now else { return };
    match &app.drag {
        Drag::Area { from, path } => {
            if app.pick == PickMode::Lasso {
                p.add(Shape::closed_line(path.clone(), Stroke::new(1.2, c.pick)));
                return;
            }
            let r = Rect::from_two_pos(*from, now);
            p.rect_filled(r, 0.0, c.pick.gamma_multiply(0.08));
            let q = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            if now.x < from.x {
                p.extend(Shape::dashed_line(&q, Stroke::new(1.2, c.pick), 5.0, 4.0));
            } else {
                p.rect_stroke(r, 0.0, Stroke::new(1.2, c.pick), StrokeKind::Middle);
            }
        }
        Drag::ZoomArea(from) => drop(p.rect_stroke(Rect::from_two_pos(*from, now), 0.0, Stroke::new(1.2, c.ink), StrokeKind::Middle)),
        _ => {}
    }
}

fn grid(p: &egui::Painter, s: &Screen, step: f64, c: &Palette) {
    let mut g = step.max(0.01);
    while g * s.view.scale < 9.0 {
        g *= if (g / step).log10().fract().abs() < 0.01 { 5.0 } else { 2.0 };
    }
    let b = s.seen();
    let mut x = (b.min.x / g).floor() * g;
    while x < b.max.x {
        p.vline(s.to(pt(x, 0.0)).x, s.rect.y_range(), Stroke::new(1.0, c.grid));
        x += g;
    }
    let mut y = (b.min.y / g).floor() * g;
    while y < b.max.y {
        p.hline(s.rect.x_range(), s.to(pt(0.0, y)).y, Stroke::new(1.0, c.grid));
        y += g;
    }
}

fn axes(p: &egui::Painter, s: &Screen, c: &Palette) {
    let o = s.to(pt(0.0, 0.0));
    let o = pos2(p.round_to_pixel_center(o.x), p.round_to_pixel_center(o.y));
    let teal = Stroke::new(1.0, if c.canvas.r() > 128 { Color32::from_rgb(0, 150, 150) } else { Color32::from_rgb(70, 170, 170) }.gamma_multiply(0.75));
    let r = s.rect;
    if r.x_range().contains(o.x) {
        p.extend(Shape::dashed_line(&[pos2(o.x, r.top()), pos2(o.x, r.bottom())], teal, 8.0, 5.0));
    }
    if r.y_range().contains(o.y) {
        p.extend(Shape::dashed_line(&[pos2(r.left(), o.y), pos2(r.right(), o.y)], teal, 8.0, 5.0));
    }
}

/// The small sheet in the corner that says which side of the board is up. A click turns it over.
fn side_marker(ui: &mut Ui, doc: &mut Doc, rect: Rect, c: &Palette) {
    let r = Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(74.0, 28.0));
    let resp = ui.interact(r, ui.scope_id().with("side"), Sense::click());
    let p = ui.painter_at(rect);
    p.rect(r, 4.0, if resp.hovered() { c.hover } else { c.canvas }, Stroke::new(1.0, c.line), StrokeKind::Inside);
    icons::draw(&p, Rect::from_center_size(r.left_center() + vec2(16.0, 0.0), Vec2::splat(18.0)), "side", c, false);
    p.text(
        r.left_center() + vec2(30.0, 0.0),
        Align2::LEFT_CENTER,
        tr(if doc.rear { "Rear" } else { "Front" }),
        FontId::proportional(crate::theme::TEXT),
        c.ink,
    );
    if resp.clicked() {
        doc.rear = !doc.rear;
    }
    let f = |v: f64| tayya_model::expr::show(v, 2);
    let m = doc.material().cloned().unwrap_or_default();
    let ev = doc.eval(doc.active);
    let b = ev.bbox();
    let size = if b.is_empty() { String::new() } else { format!("\nFlat size: {} × {} mm", f(b.w()), f(b.h())) };
    resp.on_hover_text(tr(format!("{}\n{}\nThickness: {} mm, {} g/m²{size}\nClick to see the other side", m.name, m.kind, f(m.thickness), f(m.grammage))));
}

/// The order and direction in which the machine cuts.
fn tool_path(b: &Brush, plan: &tayya_produce::Plan, c: &Palette) {
    let mut last = pt(0.0, 0.0);
    let mut n = 0;
    let mut numbers: Vec<egui::Pos2> = vec![];
    for pass in &plan.passes {
        for path in &pass.paths {
            let (Some(first), Some(end)) = (path.first(), path.last()) else { continue };
            b.p.extend(Shape::dashed_line(&[b.s.to(last), b.s.to(first.start())], Stroke::new(1.0, c.muted.gamma_multiply(0.7)), 4.0, 4.0));
            n += 1;
            let q = b.s.to(first.start());
            b.p.circle_filled(q, 2.8, c.pick);
            // Numbers that would run into each other stay away until you zoom in.
            if b.s.rect.contains(q) && numbers.len() < 400 && numbers.iter().all(|o| (o.x - q.x).abs() > 26.0 || (o.y - q.y).abs() > 13.0) {
                numbers.push(q);
                b.p.text(q + vec2(5.0, -5.0), Align2::LEFT_BOTTOM, n, FontId::proportional(10.0), c.muted);
            }
            let long = path.iter().max_by(|x, y| x.len().total_cmp(&y.len())).unwrap_or(first);
            let (m, u) = (long.mid(), long.tangent(0.5));
            let h = b.s.mm(5.0);
            if long.len() > h * 4.0 {
                let tri = [m + u * h, m - u * h + u.left() * (h * 0.7), m - u * h - u.left() * (h * 0.7)].map(|q| b.s.to(q));
                b.p.add(Shape::convex_polygon(tri.to_vec(), c.pick, Stroke::NONE));
            }
            last = end.end();
        }
    }
}

fn context_menu(app: &mut App, resp: &egui::Response) {
    use crate::command::Cmd;
    let Some(doc) = app.doc() else { return };
    let (one_up, layout) = (doc.is_one_up(), matches!(doc.kind(), Some(DrawingKind::Layout(_))));
    let has = !doc.sel.is_empty();
    let part = doc.sel.iter().find_map(|i| instance_of(*i));
    let mut open = None;
    let mut run = None;
    crate::mirror::context_menu(resp, |ui| {
        let mut item = |ui: &mut Ui, c: Cmd, on: bool| {
            // The easy view leaves out what can't be used now.
            if app.prefs.simple && !(on && app.can(c)) {
                return;
            }
            if crate::menus::menu_item(ui, app, c, on, None).clicked() {
                run = Some(c);
            }
        };
        if one_up {
            if let Some(i) = part {
                if ui.button(tr("Component parameters...")).clicked() {
                    open = Some(i);
                    ui.close();
                }
                item(ui, Cmd::Explode, true);
                ui.separator();
            }
            item(ui, Cmd::Properties, has);
            item(ui, Cmd::SelectConnected, has);
            if has || !app.prefs.simple {
                ui.separator();
            }
            for c in [Cmd::CutSel, Cmd::Copy] {
                item(ui, c, has);
            }
            item(ui, Cmd::Paste, true);
            item(ui, Cmd::Delete, has);
            if has || !app.prefs.simple {
                ui.separator();
            }
            for c in [Cmd::Translate, Cmd::Rotate, Cmd::Mirror] {
                item(ui, c, has);
            }
        }
        if layout {
            item(ui, Cmd::TurnPlaced, true);
            item(ui, Cmd::Delete, true);
        }
        if !app.prefs.simple || has || layout {
            ui.separator();
        }
        item(ui, Cmd::ZoomFit, true);
        item(ui, Cmd::ZoomSelected, has);
    });
    if let Some(i) = open {
        app.with_doc(|app, doc| app.open_component(doc, i));
    }
    app.queue.extend(run);
}
