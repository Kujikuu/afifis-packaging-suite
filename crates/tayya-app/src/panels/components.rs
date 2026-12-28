//! Component library: folders, pictures of the components, a preview, and the parts already used.

use crate::app::App;
use crate::command::Cmd;
use crate::doc::Doc;
use crate::lang::tr;
use crate::paint2d::{Brush, Look, Screen};
use crate::theme::pal;
use crate::tools::Tool;
use crate::widgets::{icon_button, list_row, note, section};
use eframe::egui::{self, pos2, vec2, Align2, FontId, Frame, Margin, Panel, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tayya_geom::BBox;
use tayya_model::{
    component::{instance_of, PointRef},
    expr::Values,
    ComponentDef, Object, Placement, Project,
};

/// The component with its starting sizes, for pictures.
pub fn sample(def: &ComponentDef) -> Arc<(Project, Vec<Object>)> {
    static MADE: OnceLock<Mutex<HashMap<String, Arc<(Project, Vec<Object>)>>>> = OnceLock::new();
    let all = MADE.get_or_init(Default::default);
    if let Some(s) = all.lock().unwrap_or_else(|e| e.into_inner()).get(&def.source) {
        return s.clone();
    }
    let mut v = Values { thickness: 0.5, ..Default::default() };
    // Parameters may use each other, so go over them twice.
    for _ in 0..2 {
        for p in &def.params {
            if let Ok(x) = tayya_model::expr::eval(&p.expr, &v) {
                v.vars.insert(p.name.clone(), x);
            }
        }
    }
    let gaps = def.default_gaps(&v);
    let built = def.build(1, &v, &[], &gaps, &mut vec![]);
    let made = Arc::new((Project::default(), built.objects.into_iter().filter(|o| o.style != tayya_model::style::ERASE).collect()));
    all.lock().unwrap_or_else(|e| e.into_inner()).insert(def.source.clone(), made.clone());
    made
}

pub fn draw_sample(ui: &Ui, r: Rect, def: &ComponentDef, border: f32) {
    let s = sample(def);
    let area = s.1.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    if area.is_empty() {
        return;
    }
    let p = ui.painter_at(r);
    let b = Brush { p: &p, s: Screen::fit(r, area, border), project: &s.0, dark: ui.visuals().dark_mode, weight: 0.85 };
    for o in &s.1 {
        b.object(o, Look::Normal, None);
    }
}

/// Built-in components and the person's own ones.
fn all_components(app: &App) -> Vec<Arc<ComponentDef>> {
    let mut v: Vec<Arc<ComponentDef>> = tayya_library::components().to_vec();
    v.extend(crate::dialogs::my_components());
    if let Some(d) = app.doc() {
        // Components that came inside the file.
        for (id, text) in &d.project.components {
            if !v.iter().any(|c| c.id == *id) {
                if let Ok(c) = ComponentDef::parse(text) {
                    v.push(Arc::new(c));
                }
            }
        }
    }
    v
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let all = all_components(app);
    let mut folders: Vec<String> = vec![];
    for d in &all {
        if !folders.contains(&d.folder) {
            folders.push(d.folder.clone());
        }
    }
    // Nothing picked means all of them, each folder under its name.
    let open = app.folder.first().filter(|f| folders.contains(f)).cloned();
    let short = |f: &str| f.rsplit('/').next().unwrap_or(f).to_string();
    Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.horizontal(|ui| {
            crate::widgets::combo("folder")
                .width(ui.available_width() - 40.0)
                .height(400.0)
                .selected_text(tr(open.as_deref().map_or("All components".into(), short)))
                .show_ui(ui, |ui| {
                    if list_row(ui, "All components", "folder", open.is_none(), 0.0).clicked() {
                        app.folder.clear();
                        ui.close();
                    }
                    for f in &folders {
                        if list_row(ui, f, "folder", open.as_ref() == Some(f), 0.0).clicked() {
                            app.folder = vec![f.clone()];
                            ui.close();
                        }
                    }
                });
            if icon_button(ui, "components", 26.0, false, "Component editor").clicked() {
                app.queue.push(Cmd::ComponentEditor);
            }
        });
    });

    let list: Vec<_> = all.iter().filter(|d| open.as_ref().is_none_or(|o| d.folder == *o)).cloned().collect();
    let picked = app.component.clone().and_then(|id| list.iter().find(|d| d.id == id).cloned());

    Panel::bottom("component preview").resizable(true).default_size(360.0).size_range(120.0..=620.0).frame(Frame::new().fill(c.panel)).show(ui, |ui| {
        let used = app.doc().and_then(|d| d.project.one_up(d.active)).map_or(0, |o| o.instances.len());
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(d) = &picked {
                Frame::new().inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                    section(ui, &d.title);
                    if !d.note.is_empty() {
                        note(ui, &d.note);
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
                    draw_sample(ui, r, d, 12.0);
                });
            }
            if used > 0 {
                Frame::new().inner_margin(Margin { left: 6, right: 6, top: 2, bottom: 8 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(1.0);
                        section(ui, "In this drawing");
                    });
                    app.with_doc(|app, d| used_parts(app, d, ui));
                });
            }
        });
    });

    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
            let cols = (ui.available_width() / 108.0).floor().max(2.0) as usize;
            let w = (ui.available_width() / cols as f32).floor();
            let size = vec2(w, 104.0);
            for f in folders.iter().filter(|f| open.as_ref().is_none_or(|o| o == *f)) {
                if open.is_none() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        note(ui, &short(f));
                    });
                }
                let mine: Vec<_> = list.iter().filter(|d| d.folder == *f).collect();
                for row in mine.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for d in row {
                            tile(app, ui, d, size, picked.as_ref().is_some_and(|p| p.id == d.id));
                        }
                    });
                }
            }
        });
    });
}

fn tile(app: &mut App, ui: &mut Ui, d: &Arc<ComponentDef>, size: Vec2, on: bool) {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if ui.is_rect_visible(r) {
        let inner = r.shrink(2.0);
        if on || resp.hovered() {
            ui.painter().rect_filled(inner, 5.0, if on { c.accent_soft } else { c.hover });
        }
        draw_sample(ui, Rect::from_min_max(inner.min + vec2(6.0, 6.0), pos2(inner.right() - 6.0, inner.bottom() - 32.0)), d, 4.0);
        let g = {
            let mut job =
                egui::text::LayoutJob::simple(crate::lang::tr(d.title.as_str()), FontId::proportional(crate::theme::NOTE), c.ink, inner.width() - 8.0);
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            ui.painter().layout_job(job)
        };
        ui.painter().galley(pos2(inner.center().x, inner.bottom() - 30.0), g, c.ink);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &d.title));
    if resp.clicked() || resp.drag_started() {
        app.component = Some(d.id.clone());
        app.place(&d.id);
    }
    if resp.dragged() {
        if let Some(q) = ui.ctx().pointer_latest_pos().filter(|q| !r.contains(*q)) {
            // What is being dragged stays under the mouse until it reaches the drawing.
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dragged part")));
            let box_ = Rect::from_center_size(q + vec2(30.0, 24.0), vec2(70.0, 56.0));
            if !crate::shell::last_canvas().contains(q) {
                p.rect(box_, 5.0, c.panel, Stroke::new(1.0, c.line), StrokeKind::Inside);
                p.text(box_.center(), Align2::CENTER_CENTER, tr("+"), FontId::proportional(18.0), c.accent);
            }
        }
    }
    if resp.drag_stopped() {
        // Dropping a free component places it at once. Others catch their first point there.
        let at = ui.ctx().pointer_latest_pos().map(|q| crate::mirror::into_drawing(ui.ctx(), q)).filter(|q| crate::shell::last_canvas().contains(*q));
        app.with_doc(|app, doc| {
            let (Some(q), Some(v)) = (at, doc.views.now.get(&doc.active)) else { return };
            let s = Screen { rect: crate::shell::last_canvas(), view: *v, rear: doc.rear };
            let p = s.from(q);
            let near = doc.control_point(p, s.mm(14.0)).map_or(p, |x| x.1);
            if d.gaps.is_empty() || near != p {
                let say = doc.click(crate::tools::Pick::at(near), None);
                app.say(say);
            }
        });
    }
}

/// Components of the open drawing. Each one stands under the part it is attached to.
fn used_parts(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let ev = d.eval(d.active);
    let Some(one) = d.project.one_up(d.active) else { return };
    let list: Vec<(u32, String, Option<u32>)> = one
        .instances
        .iter()
        .map(|i| {
            let on = match &i.place {
                Placement::Free { .. } => None,
                Placement::Attached { to, .. } => to.iter().find_map(|r| if let PointRef::Of { instance, .. } = r { Some(*instance) } else { None }),
            };
            (i.id, i.component.clone(), on)
        })
        .collect();
    let area = |i: u32| ev.objects.iter().filter(|o| instance_of(o.id) == Some(i)).fold(BBox::EMPTY, |b, o| b.union(o.bbox())).center();
    let titles: Vec<_> = list.iter().map(|(i, comp, _)| (d.component(comp).map_or(comp.clone(), |x| x.title.clone()), area(*i))).collect();
    let names = tayya_model::naming::tell_apart(&titles);
    let depth = |mut i: u32| {
        let mut n = 0;
        while let Some(p) = list.iter().find(|x| x.0 == i).and_then(|x| x.2).filter(|_| n < 12) {
            i = p;
            n += 1;
        }
        n
    };
    // Every part right after the one that carries it.
    let mut order: Vec<usize> = vec![];
    let mut next: Vec<usize> = (0..list.len()).rev().filter(|&k| list[k].2.is_none()).collect();
    while let Some(k) = next.pop() {
        order.push(k);
        next.extend((0..list.len()).rev().filter(|&j| list[j].2 == Some(list[k].0)));
    }
    for k in order {
        let ((i, comp, _), name) = (&list[k], &names[k]);
        // An invisible helper would only raise questions.
        if comp == "beyond" {
            continue;
        }
        let i = *i;
        let on = d.sel.iter().any(|o| instance_of(*o) == Some(i));
        let r = list_row(ui, name, "", on, depth(i) as f32 * 14.0);
        if r.hovered() {
            app.pointed = Some(i);
        }
        if r.clicked() {
            d.tool.start(Tool::Select);
            d.placing = None;
            d.sel = ev.objects.iter().filter(|o| instance_of(o.id) == Some(i)).map(|o| o.id).collect();
        }
        if r.double_clicked() {
            app.open_component(d, i);
        }
        r.context_menu(|ui| {
            if ui.button(tr("Component parameters...")).clicked() {
                app.open_component(d, i);
                ui.close();
            }
            if ui.button(tr("Delete component")).clicked() {
                let say = d.delete_component(i);
                app.say(say);
                ui.close();
            }
        });
    }
}
