//! Properties of objects, of the project and of its board.

use super::{buttons, padded, window};
use crate::app::App;
use crate::lang::tr;
use crate::theme::pal;
use crate::widgets::{edit_box, icon_button, note, number, plain, primary, section, Edit};
use eframe::egui::{self, vec2, Id, Margin, TextEdit, Ui};
use tayya_geom::{pt, Curve, P2};
use tayya_model::{component::base_id, expr::show as num, Code, CodeKind, FoldInfo, Geom, Layer, Material, ObjId, Object};

fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    note(ui, label);
    let r = ui.horizontal(add).inner;
    ui.end_row();
    r
}

fn point(ui: &mut Ui, key: &str, p: P2) -> Option<P2> {
    let (mut x, mut y) = (p.x, p.y);
    let a = number(ui, (key, 0), &mut x, 72.0);
    let b = number(ui, (key, 1), &mut y, 72.0);
    (a || b).then_some(pt(x, y))
}

/// Everything about the selected objects. Changes show at once and can be undone.
pub fn object(app: &mut App, ctx: &egui::Context) -> bool {
    let Some(list) = app.with_doc(|_, d| d.selected()).filter(|l| !l.is_empty()) else { return false };
    let title = if list.len() == 1 { "Object properties".to_string() } else { format!("Properties of {} objects", list.len()) };
    window(ctx, &title, vec2(430.0, 0.0), |ui| {
        padded(ui, |ui| {
            app.with_doc(|_, d| {
                let first = &list[0];
                egui::Grid::new("props").num_columns(2).spacing([14.0, 7.0]).min_col_width(110.0).show(ui, |ui| {
                    let same = list.iter().all(|o| o.style == first.style);
                    row(ui, "Style", |ui| {
                        let name = if same { d.project.style(first.style).name.clone() } else { "Several".into() };
                        let mut to = None;
                        crate::widgets::combo("object style").width(200.0).height(360.0).selected_text(tr(name)).show_ui(ui, |ui| {
                            for s in &d.project.styles {
                                if ui.selectable_label(same && s.id == first.style, tr(&s.name)).clicked() {
                                    to = Some(s.id);
                                }
                            }
                        });
                        if let Some(s) = to {
                            let sel = d.sel.clone();
                            d.restyle(&sel, s);
                        }
                    });
                    let own = list.iter().all(|o| !o.is_generated());
                    if own {
                        row(ui, "Layer", |ui| {
                            crate::widgets::combo("object layer").width(200.0).selected_text(tr(first.layer.label())).show_ui(ui, |ui| {
                                for l in Layer::ALL {
                                    if ui.selectable_label(l == first.layer, tr(l.label())).clicked() {
                                        let (id, sel) = (d.active, d.sel.clone());
                                        d.change("Layer", |p| {
                                            if let Some(o) = p.one_up_mut(id) {
                                                o.free.iter_mut().filter(|o| sel.contains(&o.id)).for_each(|o| o.layer = l);
                                            }
                                        });
                                    }
                                }
                            });
                        });
                    }
                    if list.len() == 1 {
                        if first.is_generated() {
                            facts(ui, first);
                        } else if let Some(g) = shape_fields(ui, first) {
                            set_geom(d, first.id, g);
                        }
                    }
                    if list.iter().all(|o| d.project.style(o.style).process.is_fold()) {
                        fold_fields(ui, d, &list);
                    }
                });
                if list.iter().any(Object::is_generated) {
                    note(ui, "Lines of a component get their size from its parameters.");
                }
            });
        });
        buttons(ui, |ui| !primary(ui, "Close").clicked())
    })
}

fn set_geom(d: &mut crate::doc::Doc, oid: ObjId, g: Geom) {
    let id = d.active;
    d.change("Object properties", |p| {
        if let Some(o) = p.one_up_mut(id).and_then(|x| x.free.iter_mut().find(|o| o.id == oid)) {
            o.geom = g;
        }
    });
}

fn facts(ui: &mut Ui, o: &Object) {
    if let Some(c) = o.as_curve() {
        row(ui, "Length", |ui| ui.label(tr(format!("{} mm", num(c.len(), 3)))));
        if let Curve::Arc { r, .. } = c {
            row(ui, "Radius", |ui| ui.label(tr(format!("{} mm", num(*r, 3)))));
        }
    }
}

/// Boxes for the shape itself. Gives the new shape when one of them changed.
fn shape_fields(ui: &mut Ui, o: &Object) -> Option<Geom> {
    let mut out = None;
    match &o.geom {
        Geom::Curve(Curve::Line { a, b }) => {
            if let Some(p) = row(ui, "Start", |ui| point(ui, "a", *a)) {
                out = Some(Geom::Curve(Curve::line(p, *b)));
            }
            if let Some(p) = row(ui, "End", |ui| point(ui, "b", *b)) {
                out = Some(Geom::Curve(Curve::line(*a, p)));
            }
            let (mut l, mut an) = (a.dist(*b), (*b - *a).angle().to_degrees());
            if row(ui, "Length", |ui| number(ui, "len", &mut l, 72.0)) && l > 0.0 {
                out = Some(Geom::Curve(Curve::line(*a, *a + (*b - *a).unit() * l)));
            }
            if row(ui, "Angle", |ui| number(ui, "ang", &mut an, 72.0)) {
                out = Some(Geom::Curve(Curve::line(*a, *a + P2::polar(a.dist(*b), an.to_radians()))));
            }
        }
        Geom::Curve(Curve::Arc { c, r, start, sweep }) => {
            if let Some(p) = row(ui, "Center", |ui| point(ui, "c", *c)) {
                out = Some(Geom::Curve(Curve::Arc { c: p, r: *r, start: *start, sweep: *sweep }));
            }
            let mut v = *r;
            if row(ui, "Radius", |ui| number(ui, "r", &mut v, 72.0)) && v > 0.0 {
                out = Some(Geom::Curve(Curve::Arc { c: *c, r: v, start: *start, sweep: *sweep }));
            }
            if !o.as_curve().is_some_and(Curve::is_closed) {
                let (mut s, mut w) = (start.to_degrees(), sweep.to_degrees());
                let a = row(ui, "Start angle", |ui| number(ui, "s", &mut s, 72.0));
                let b = row(ui, "Sweep", |ui| number(ui, "w", &mut w, 72.0));
                if (a || b) && w.abs() > 0.01 {
                    out = Some(Geom::Curve(Curve::Arc { c: *c, r: *r, start: s.to_radians(), sweep: w.clamp(-360.0, 360.0).to_radians() }));
                }
            }
        }
        Geom::Curve(Curve::Bezier { p }) => {
            for (i, n) in ["Start", "Control 1", "Control 2", "End"].iter().enumerate() {
                if let Some(q) = row(ui, n, |ui| point(ui, n, p[i])) {
                    let mut p = *p;
                    p[i] = q;
                    out = Some(Geom::Curve(Curve::Bezier { p }));
                }
            }
        }
        Geom::Point(p) => out = row(ui, "Place", |ui| point(ui, "p", *p)).map(Geom::Point),
        Geom::Text { at, height, angle, text } => {
            let (mut h, mut a) = (*height, angle.to_degrees());
            let make = |at: P2, h: f64, a: f64, t: String| Some(Geom::Text { at, height: h.max(0.2), angle: a.to_radians(), text: t });
            if let (_, Edit::Done(t)) = row(ui, "Text", |ui| edit_box(ui, Id::unique("object text"), text, text, 220.0, true, None)) {
                out = make(*at, h, a, t);
            }
            if row(ui, "Height", |ui| number(ui, "h", &mut h, 72.0)) || row(ui, "Angle", |ui| number(ui, "a", &mut a, 72.0)) {
                out = make(*at, h, a, text.clone());
            }
            if let Some(p) = row(ui, "Place", |ui| point(ui, "p", *at)) {
                out = make(p, h, a, text.clone());
            }
        }
        Geom::Code(k) => {
            let (label, wide) = match k.kind {
                CodeKind::Qr => ("Content", "Width"),
                CodeKind::Ean13 => ("Number", "Width"),
                CodeKind::Braille => ("Text", "Dot spacing"),
            };
            if let (_, Edit::Done(t)) = row(ui, label, |ui| edit_box(ui, Id::unique("object code"), &k.data, &k.data, 220.0, true, None)) {
                out = Some(Geom::Code(Code { data: t, ..k.clone() }));
            }
            let (mut s, mut a) = (k.size, k.angle.to_degrees());
            if row(ui, wide, |ui| number(ui, "s", &mut s, 72.0)) | row(ui, "Angle", |ui| number(ui, "a", &mut a, 72.0)) {
                out = Some(Geom::Code(Code { size: s.max(1.0), angle: a.to_radians(), ..k.clone() }));
            }
            if let Some(p) = row(ui, "Place", |ui| point(ui, "p", k.at)) {
                out = Some(Geom::Code(Code { at: p, ..k.clone() }));
            }
            if let Err(e) = k.marks() {
                let c = pal(ui);
                row(ui, "", |ui| ui.label(egui::RichText::new(tr(e)).color(c.bad)));
            }
        }
        Geom::Hatch { outline, angle_deg, spacing } => {
            let (mut a, mut s) = (*angle_deg, *spacing);
            let x = row(ui, "Angle", |ui| number(ui, "a", &mut a, 72.0));
            let y = row(ui, "Spacing", |ui| number(ui, "s", &mut s, 72.0));
            if x || y {
                out = Some(Geom::Hatch { outline: outline.clone(), angle_deg: a, spacing: s.max(0.2) });
            }
        }
        Geom::Picture(p) => {
            let mut back = p.back_side;
            row(ui, "File", |ui| ui.label(tr(&p.name)));
            row(ui, "Pixels", |ui| ui.label(tr(format!("{} x {}", p.px[0], p.px[1]))));
            let w = p.place.apply_vec(pt(1.0, 0.0)).len();
            row(ui, "Resolution", |ui| ui.label(tr(format!("{} dpi", num(f64::from(p.px[0]) / (w / 25.4).max(1e-6), 0)))));
            if row(ui, "Side", |ui| crate::widgets::check(ui, &mut back, "On the back of the board").changed()) {
                out = Some(Geom::Picture(tayya_model::Picture { back_side: back, ..p.clone() }));
            }
        }
        Geom::Dim(x) => {
            if let (_, Edit::Done(t)) = row(ui, "Label", |ui| edit_box(ui, Id::unique("object label"), &x.label, &x.label, 180.0, true, None)) {
                out = Some(Geom::Dim(tayya_model::Dim { label: t, ..x.clone() }));
            }
            row(ui, "", |ui| note(ui, "A parameter name is shown with the value."));
        }
    }
    out
}

fn fold_fields(ui: &mut Ui, d: &mut crate::doc::Doc, list: &[Object]) {
    let mut f: FoldInfo = list[0].fold.unwrap_or_default();
    let mut step = f64::from(f.step);
    let a = row(ui, "Fold angle", |ui| number(ui, "fold", &mut f.angle, 72.0));
    let b = row(ui, "Folding step", |ui| number(ui, "step", &mut step, 72.0));
    let c = row(ui, "Moved inwards", |ui| {
        let r = number(ui, "inset", &mut f.inset, 72.0);
        note(ui, "board thicknesses");
        r
    });
    if a || b || c {
        f.angle = f.angle.clamp(-180.0, 180.0);
        f.step = step.round().clamp(0.0, 99.0) as i32;
        let (id, ids) = (d.active, d.sel.clone());
        d.change("Fold settings", |p| {
            if let Some(one) = p.one_up_mut(id) {
                for i in ids {
                    one.refolded.insert(base_id(i), f);
                }
            }
        });
    }
}

pub fn project(app: &mut App, ctx: &egui::Context) -> bool {
    window(ctx, "Project properties", vec2(480.0, 0.0), |ui| {
        padded(ui, |ui| {
            app.with_doc(|_, d| {
                let i = d.project.info.clone();
                egui::Grid::new("project info").num_columns(2).spacing([14.0, 7.0]).min_col_width(96.0).show(ui, |ui| {
                    let fields = [
                        ("Title", i.title),
                        ("Customer", i.customer),
                        ("Company", i.company),
                        ("Author", i.author),
                        ("Keywords", i.keywords),
                        ("Description", i.description),
                    ];
                    for (k, (n, mut t)) in fields.into_iter().enumerate() {
                        let now = t.clone();
                        let r = row(ui, n, |ui| {
                            let mut order = crate::rtl::layouter(egui::FontId::proportional(crate::theme::TEXT), pal(ui).ink);
                            let e = if n == "Description" { TextEdit::multiline(&mut t).desired_rows(4) } else { TextEdit::singleline(&mut t) };
                            let e = e.layouter(&mut order).desired_width(320.0).margin(Margin::symmetric(6, 4));
                            crate::theme::field(ui, |ui| crate::rtl::edit(ui, Id::unique(("info", k)), &now, e))
                        });
                        if r.changed() {
                            d.change_running("Project properties", "info", |p| {
                                let i = &mut p.info;
                                *[&mut i.title, &mut i.customer, &mut i.company, &mut i.author, &mut i.keywords, &mut i.description][k] = t;
                            });
                        }
                    }
                });
                if let Some(p) = &d.path {
                    ui.add_space(4.0);
                    note(ui, &p.display().to_string());
                }
            });
        });
        buttons(ui, |ui| !primary(ui, "Close").clicked())
    })
}

/// Numbers that somebody wants to keep with a board, and use in formulas and in the cost.
fn extra(ui: &mut Ui, m: &mut Material) {
    let mut gone = None;
    for i in 0..m.extra.len() {
        ui.horizontal(|ui| {
            let (name, v) = &mut m.extra[i];
            if let (_, Edit::Done(t)) = edit_box(ui, Id::unique(("own number", i)), name, name, 110.0, true, None) {
                // A formula has to be able to name it.
                let t: String = t.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
                if !t.is_empty() {
                    *name = t;
                }
            }
            number(ui, ("own value", i), v, 70.0);
            note(ui, &format!("{}{name}", tayya_model::params::BOARD));
            if icon_button(ui, "delete", 24.0, false, "Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        m.extra.remove(i);
    }
    if ui
        .button(tr("Add a number of your own"))
        .on_hover_text(tr("Keep any value with the board, like its strength or its supplier's price, and use it in formulas."))
        .clicked()
    {
        let free = (1..).map(|i| format!("X{i}")).find(|n| m.extra.iter().all(|e| e.0 != *n)).unwrap();
        m.extra.push((free, 0.0));
    }
}

pub fn material(app: &mut App, ctx: &egui::Context, m: &mut Material) -> bool {
    window(ctx, "Material", vec2(480.0, 0.0), |ui| {
        padded(ui, |ui| {
            super::wizard::board_fields(ui, &app.prefs.all_materials(), m);
            section(ui, "Cost and library");
            ui.horizontal(|ui| {
                note(ui, "Price");
                number(ui, "price", &mut m.price_per_kg, 60.0);
                note(ui, "per kg");
            });
            extra(ui, m);
            ui.horizontal(|ui| {
                note(ui, "Save as");
                let r = edit_box(ui, Id::unique("board own name"), &m.name, &m.name, 170.0, true, None);
                if let Edit::Done(t) = r.1 {
                    m.name = t;
                }
                if ui.button(tr("Add to my boards")).clicked() {
                    app.prefs.materials.retain(|x| x.name != m.name);
                    app.prefs.materials.push(m.clone());
                    app.tell(format!("{} is in your boards now", m.name));
                }
            });
        });
        buttons(ui, |ui| {
            let mut stay = true;
            if primary(ui, "OK").clicked() {
                app.with_doc(|_, d| {
                    let (Some(root), new) = (d.root(), m.clone()) else { return };
                    d.change("Material", |p| {
                        if let Some(o) = p.one_up_mut(root) {
                            o.material = new;
                        }
                    });
                });
                app.prefs.last_material = Some(m.clone());
                stay = false;
            }
            if plain(ui, "Cancel").clicked() {
                stay = false;
            }
            stay
        })
    })
}
