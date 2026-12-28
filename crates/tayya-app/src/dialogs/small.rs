//! Short questions and messages, and the design check.

use super::{buttons, padded, window};
use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::widgets::{list_row, note, number, plain, primary};
use eframe::egui::{self, vec2, ScrollArea};
use std::collections::BTreeSet;
use std::path::PathBuf;
use tayya_geom::region::Graph;
use tayya_model::{ObjId, Object, Process};

pub fn unsaved(app: &mut App, ctx: &egui::Context) -> bool {
    let name = app.doc().map_or(String::new(), |d| d.title().trim_end_matches(" *").to_string());
    let mut stay = window(ctx, "Save changes?", vec2(430.0, 0.0), |ui| {
        padded(ui, |ui| ui.label(tr(format!("{name} has changes that aren't saved."))));
        buttons(ui, |ui| {
            let mut stay = true;
            if primary(ui, "Save").clicked() && app.save(false) {
                app.close_now();
                stay = false;
            }
            if plain(ui, "Don't save").clicked() {
                app.close_now();
                stay = false;
            }
            if plain(ui, "Cancel").clicked() {
                app.stay();
                stay = false;
            }
            stay
        })
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.stay();
        stay = false;
    }
    stay
}

pub fn rescue(app: &mut App, ctx: &egui::Context, list: &[PathBuf]) -> bool {
    window(ctx, "Projects from last time", vec2(460.0, 0.0), |ui| {
        padded(ui, |ui| {
            ui.label(tr("The program closed before these projects were saved:"));
            for p in list {
                ui.label(egui::RichText::new(tr(p.file_stem().unwrap_or_default().to_string_lossy())).font(theme::strong(theme::TEXT)));
            }
        });
        buttons(ui, |ui| {
            let mut stay = true;
            if primary(ui, "Open them").clicked() {
                for p in list {
                    app.open_path(p);
                    // They have no place of their own yet, so saving asks for one.
                    if let Some(d) = app.doc_mut().filter(|d| d.path.as_deref() == Some(p)) {
                        (d.path, d.dirty) = (None, true);
                        d.project.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    }
                    app.prefs.recent.retain(|r| r != p);
                }
                // This run looks after them from here on.
                app.save_copies();
                crate::safety::discard(list);
                stay = false;
            }
            if plain(ui, "Discard").clicked() {
                crate::safety::discard(list);
                stay = false;
            }
            stay
        })
    })
}

pub fn contour(app: &mut App, ctx: &egui::Context, v: &mut f64) -> bool {
    window(ctx, "Contour around selection", vec2(380.0, 0.0), |ui| {
        padded(ui, |ui| {
            ui.horizontal(|ui| {
                note(ui, "Distance");
                number(ui, "distance", v, 70.0);
                note(ui, "mm, outwards");
            });
        });
        buttons(ui, |ui| {
            let mut stay = true;
            if primary(ui, "Draw contour").clicked() {
                let d = v.clamp(-500.0, 500.0);
                let say = app.with_doc(|_, x| x.contour(d)).flatten();
                app.say(say);
                stay = false;
            }
            if plain(ui, "Bleed of the whole box").on_hover_text(tr("Keeps following the box when its size changes")).clicked() {
                let d = v.clamp(0.0, 100.0);
                app.with_doc(|_, x| {
                    let id = x.active;
                    x.change("Bleed", |p| {
                        if let Some(o) = p.one_up_mut(id) {
                            o.bleed = d;
                        }
                    });
                });
                stay = false;
            }
            stay
        })
    })
}

/// One thing that the design check found, and the objects it is about.
pub struct Finding {
    pub text: String,
    pub serious: bool,
    pub objects: BTreeSet<ObjId>,
}

/// Looks for what usually goes wrong at the die maker's.
pub fn check(d: &mut Doc) -> Vec<Finding> {
    let mut out = vec![];
    let Some(root) = d.root() else { return out };
    let ev = d.eval(root);
    let bad = |text: String| Finding { text, serious: true, objects: BTreeSet::new() };
    out.extend(ev.problems.iter().cloned().map(bad));
    let lines: Vec<&Object> = ev.objects.iter().filter(|o| d.project.style(o.style).process.is_structural() && o.as_curve().is_some()).collect();
    if lines.is_empty() {
        out.push(bad("The drawing has no cutting or creasing lines yet".into()));
        return out;
    }
    let curves: Vec<_> = lines.iter().filter_map(|o| o.as_curve().copied()).collect();

    let short: BTreeSet<ObjId> = lines.iter().zip(&curves).filter(|(_, c)| c.len() < 0.5).map(|(o, _)| o.id).collect();
    if !short.is_empty() {
        out.push(Finding { text: format!("{} lines are shorter than 0.5 mm", short.len()), serious: false, objects: short });
    }
    let mut twice = BTreeSet::new();
    for (i, a) in curves.iter().enumerate() {
        for (j, b) in curves.iter().enumerate().skip(i + 1) {
            let same = (a.start().near(b.start(), 0.01) && a.end().near(b.end(), 0.01)) || (a.start().near(b.end(), 0.01) && a.end().near(b.start(), 0.01));
            if same && a.mid().dist(b.at(b.nearest(a.mid()).0)) < 0.01 && (a.len() - b.len()).abs() < 0.02 {
                twice.insert(lines[j].id);
            }
        }
    }
    if !twice.is_empty() {
        out.push(Finding { text: format!("{} lines lie on top of another one", twice.len()), serious: true, objects: twice });
    }
    // A cut that ends in the middle of nowhere is either a slit or a mistake.
    let mut open = BTreeSet::new();
    for (i, c) in curves.iter().enumerate() {
        if c.is_closed() || d.project.style(lines[i].style).process != Process::Cut {
            continue;
        }
        let free = [c.start(), c.end()].iter().any(|p| !curves.iter().enumerate().any(|(j, k)| j != i && k.nearest(*p).1 < 0.05));
        if free {
            open.insert(lines[i].id);
        }
    }
    if !open.is_empty() {
        out.push(Finding { text: format!("{} cuts have an end that touches nothing. That is fine for slits.", open.len()), serious: false, objects: open });
    }
    out.extend(codes(d));
    let g = Graph::build(&curves, 0.02);
    if g.faces.is_empty() {
        out.push(bad("The outline isn't closed, so the box can't be cut out or folded".into()));
    }
    let three = d.project.drawings.iter().find(|x| matches!(&x.kind, tayya_model::DrawingKind::Model3D(m) if m.source == root)).map(|x| x.id);
    if let Some(f) = three.and_then(|i| d.fold(i)) {
        out.extend(f.structure.problems.iter().cloned().map(bad));
    }
    let list: Vec<(String, u32)> = d
        .project
        .drawings
        .iter()
        .filter(|x| x.kind.source().is_some() && !matches!(x.kind, tayya_model::DrawingKind::Model3D(_)))
        .map(|x| (x.name.clone(), x.id))
        .collect();
    for (name, id) in list {
        for p in &d.derive(id).problems {
            out.push(bad(format!("{name}: {p}")));
        }
    }
    out
}

/// What is wrong with barcodes, QR codes and braille. Dots that are too near a cut or a crease get
/// flat, or crack the board.
pub fn codes(d: &mut Doc) -> Vec<Finding> {
    use tayya_model::{braille::*, Geom, Marks};
    let mut out = vec![];
    let Some(root) = d.root() else { return out };
    let ev = d.eval(root);
    let is_line = |o: &&Object| d.project.style(o.style).process.is_structural();
    let lines: Vec<tayya_geom::Curve> = ev.objects.iter().filter(is_line).filter_map(|o| o.as_curve().copied()).collect();
    for o in ev.objects.iter() {
        let Geom::Code(k) = &o.geom else { continue };
        let mut say = |text: String| out.push(Finding { text, serious: true, objects: [o.id].into() });
        match k.marks() {
            Err(e) => say(e),
            Ok(Marks::Dots(dots, r)) => {
                let near = dots.iter().flat_map(|p| lines.iter().map(|c| c.nearest(*p).1 - r)).fold(f64::INFINITY, f64::min);
                if near < FREE - 0.05 {
                    say(format!("The braille is {near:.1} mm from a cut or a crease. It needs {FREE:.0} mm."));
                }
                if (k.size - PITCH).abs() > 0.05 {
                    say(format!("The braille dots should be {PITCH} mm apart"));
                }
            }
            Ok(Marks::Bars(_)) => {}
        }
    }
    out
}

pub fn findings(app: &mut App, ctx: &egui::Context, list: &[Finding]) -> bool {
    window(ctx, "Design check", vec2(560.0, 0.0), |ui| {
        let c = pal(ui);
        let mut stay = true;
        padded(ui, |ui| {
            if list.is_empty() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                    crate::icons::draw(ui.painter(), r, "check", c, false);
                    ui.label(tr("No problems found."));
                });
            }
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for f in list {
                    let r = list_row(ui, &f.text, if f.serious { "warning" } else { "inspect" }, false, 0.0).on_hover_text(tr(&f.text));
                    if r.clicked() && !f.objects.is_empty() {
                        if let Some(root) = app.doc().and_then(Doc::root) {
                            app.go_to_drawing(root);
                        }
                        app.with_doc(|_, d| d.sel = f.objects.clone());
                        app.queue.push(crate::command::Cmd::ZoomSelected);
                        stay = false;
                    }
                }
            });
        });
        stay & buttons(ui, |ui| !primary(ui, "Close").clicked())
    })
}
