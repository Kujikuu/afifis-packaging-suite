//! Step 2: pictures and texts on the box.

use super::widgets::{size_box, wide_button};
use super::{heading, hint, parts};
use crate::app::App;
use crate::command::Cmd;
use crate::dialogs::{export, Kind};
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::widgets::check;
use eframe::egui::{Button, Id, RichText, Ui};
use tayya_geom::{pt, region::Graph, BBox, Xf, P2};
use tayya_io::{Format, Options};
use tayya_model::{CodeKind, Geom, ObjId, Object, Picture, Project};

pub fn code_name(kind: CodeKind) -> &'static str {
    match kind {
        CodeKind::Ean13 => "Barcode",
        CodeKind::Qr => "QR code",
        CodeKind::Braille => "Braille",
    }
}

fn code_icon(kind: CodeKind) -> &'static str {
    match kind {
        CodeKind::Ean13 => "barcode",
        CodeKind::Qr => "qr",
        CodeKind::Braille => "braille",
    }
}

/// Empty paper around a flat box on a page, both sides together, in mm.
const WIDEST_MARGIN: f64 = 60.0;

/// Whether there is anything on the box yet.
pub fn any(app: &App) -> bool {
    let on_box = |o: &Object| matches!(o.geom, Geom::Picture(_) | Geom::Text { .. } | Geom::Code(_));
    app.doc().and_then(|d| d.project.one_up(d.root()?)).is_some_and(|o| o.free.iter().any(on_box))
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let list: Vec<Object> = app
        .with_doc(|_, d| {
            let id = d.active;
            let all = d.eval(id);
            all.objects.iter().filter(|o| matches!(o.geom, Geom::Picture(_) | Geom::Text { .. } | Geom::Code(_))).cloned().collect()
        })
        .unwrap_or_default();
    let picked = list.iter().find(|o| app.doc().is_some_and(|d| d.sel.len() == 1 && d.sel.contains(&o.id))).cloned();

    if wide_button(ui, "image", if list.is_empty() { "Add your artwork" } else { "Add another picture" }).clicked() {
        app.queue.push(Cmd::Image);
    }
    if list.is_empty() {
        hint(ui, "A PDF, AI, SVG, PNG or JPEG. It covers the whole box, and you can move it after that. You can also drop the file on the window.");
        ui.add_space(8.0);
        heading(ui, "No artwork yet?");
        hint(ui, "Take the flat box into your design program as a template, draw on it, save it as a PDF, and add it here.");
        if wide_button(ui, "export", "Save the template").clicked() {
            let ctx = ui.ctx().clone();
            let id = app.doc().map_or(0, |d| d.active);
            export::quick(app, &ctx, id, Kind::Flat(Format::Pdf), Options { dims: false, artwork: false, ..Default::default() }, false, "template");
        }
        return;
    }
    for o in &list {
        let on = picked.as_ref().is_some_and(|p| p.id == o.id);
        let (icon, name) = match &o.geom {
            Geom::Picture(p) => ("image", p.name.clone()),
            Geom::Text { text, .. } => ("text", text.clone()),
            Geom::Code(k) => (code_icon(k.kind), k.data.replace('\n', " ")),
            _ => continue,
        };
        if crate::widgets::list_row(ui, &name, icon, on, 0.0).clicked() {
            app.with_doc(|_, d| d.sel = [o.id].into());
        }
    }
    let Some(o) = picked else {
        ui.add_space(4.0);
        return super::check::way_in(app, ui);
    };
    ui.add_space(6.0);
    match &o.geom {
        Geom::Picture(p) => picture(app, ui, o.id, p),
        Geom::Text { text, height, .. } => parts::text_fields(app, ui, o.id, text, *height),
        Geom::Code(k) => parts::code_fields(app, ui, o.id, k),
        _ => {}
    }
    ui.add_space(4.0);
    if wide_button(ui, "delete", "Delete").clicked() {
        app.queue.push(Cmd::Delete);
    }
    ui.add_space(4.0);
    super::check::way_in(app, ui);
}

fn picture(app: &mut App, ui: &mut Ui, id: ObjId, p: &Picture) {
    if app.simple.to_side {
        ui.label(RichText::new(tr("Click the side of the box that it belongs on.")).size(crate::theme::LARGE).color(pal(ui).accent));
        if ui.add(Button::new(tr("Cancel"))).clicked() {
            app.simple.to_side = false;
        }
        return;
    }
    heading(ui, "Place");
    if wide_button(ui, "zoom-fit", "Cover the whole box").clicked() {
        app.with_doc(|_, d| {
            let area = whole(d);
            place(d, id, |p| cover(p, area));
        });
    }
    if wide_button(ui, "rectangle", "Cover one side...").clicked() {
        app.simple.to_side = true;
    }
    let turn = wide_button(ui, "rotate", "Turn 90 degrees").clicked();
    if turn {
        app.with_doc(|_, d| {
            place(d, id, |p| {
                let mid = p.place.apply(pt(0.5, 0.5));
                p.place.then(Xf::about(mid, Xf::rotate(std::f64::consts::FRAC_PI_2)))
            });
        });
    }
    let w = p.place.apply_vec(pt(1.0, 0.0)).len();
    if let Some(v) = size_box(ui, Id::unique(("picture width", id)), "Width", w, "mm", false) {
        app.with_doc(|_, d| {
            place(d, id, |p| {
                let mid = p.place.apply(pt(0.5, 0.5));
                p.place.then(Xf::about(mid, Xf::scale(v / w, v / w)))
            });
        });
    }
    let mut inside = p.back_side;
    if check(ui, &mut inside, "On the inside of the box").changed() {
        app.with_doc(|_, d| change(d, id, |p| p.back_side = inside));
    }
    // A picture that was drawn for other sizes gets cut at the edges.
    let odd = app
        .with_doc(|_, d| {
            let b = whole(d);
            let k = (f64::from(p.px[0]) / f64::from(p.px[1]).max(1.0)) / (b.w() / b.h().max(1e-6));
            let covers = p.place.apply_vec(pt(1.0, 0.0)).len() >= b.w() * 0.99;
            covers && !(0.985..1.015).contains(&k)
        })
        .unwrap_or(false);
    if odd {
        hint(ui, "The picture is not in the same proportions as the flat box, so its edges fall outside. The template from Files has the right size.");
    }
}

/// Makes a change to the size of the box. Pictures that cover the whole box go on covering it.
/// Comes with the same words as `Doc::change_typed`, so both are one step of undo.
pub fn resize(d: &mut Doc, what: &str, key: &str, f: impl FnOnce(&mut Project)) {
    let root = d.active;
    let was = whole(d);
    d.change_typed(what, key, f);
    let now = whole(d);
    if was.is_empty() || now.is_empty() {
        return;
    }
    let near = |a: &Xf, b: &Xf| [(a.a, b.a), (a.b, b.b), (a.c, b.c), (a.d, b.d), (a.e, b.e), (a.f, b.f)].iter().all(|(a, b)| (a - b).abs() < 1e-6);
    let covers = |o: &Object| matches!(&o.geom, Geom::Picture(p) if near(&p.place, &cover(p, was)));
    if !d.project.one_up(root).is_some_and(|o| o.free.iter().any(covers)) {
        return;
    }
    d.change_typed(what, key, |p| {
        for o in p.one_up_mut(root).into_iter().flat_map(|o| &mut o.free).filter(|o| covers(o)) {
            if let Geom::Picture(p) = &mut o.geom {
                p.place = cover(p, now);
            }
        }
    });
}

fn whole(d: &mut Doc) -> BBox {
    let id = d.active;
    d.eval(id).bbox()
}

/// Puts a picture over an area without changing its proportions. Nothing of the area stays empty.
pub fn cover(p: &Picture, area: BBox) -> Xf {
    // A page that was drawn for this box is already in the right size.
    if let Some(m) = &p.master {
        let fits = |w: f64, h: f64, more: f64| w > area.w() - 1.0 && w < area.w() + more && h > area.h() - 1.0 && h < area.h() + more;
        let whole = BBox { min: pt(0.0, 0.0), max: m.size };
        let drawn_for = [(m.trim, 1.0), (whole, WIDEST_MARGIN)].into_iter().find(|(b, more)| fits(b.w(), b.h(), *more));
        if let Some((b, _)) = drawn_for {
            return Xf::scale(m.size.x, m.size.y).then(Xf::translate(area.center() - b.center()));
        }
    }
    let k = f64::from(p.px[1].max(1)) / f64::from(p.px[0].max(1));
    let w = area.w().max(area.h() / k);
    // A few pixels more or less are only rounding in the file.
    let (w, h) = if (area.h() / area.w() / k - 1.0).abs() < 0.015 { (area.w(), area.h()) } else { (w, w * k) };
    Xf::scale(w, h).then(Xf::translate(area.center() - pt(w, h) * 0.5))
}

fn change(d: &mut Doc, id: ObjId, f: impl FnOnce(&mut Picture)) {
    let root = d.active;
    d.change("Change picture", |p| {
        let Some(o) = p.one_up_mut(root).and_then(|o| o.free.iter_mut().find(|o| o.id == id)) else { return };
        if let Geom::Picture(p) = &mut o.geom {
            f(p);
        }
    });
}
fn place(d: &mut Doc, id: ObjId, f: impl FnOnce(&Picture) -> Xf) {
    change(d, id, |p| p.place = f(p));
}

/// The side of the box around a point: its outline and the part that it belongs to.
pub fn side_at(d: &mut Doc, q: P2) -> Option<(Vec<P2>, Option<u32>)> {
    let id = d.active;
    let ev = d.eval(id);
    let lines: Vec<_> = ev.objects.iter().filter(|o| d.project.style(o.style).process.is_structural()).filter_map(|o| o.as_curve().copied()).collect();
    let g = Graph::build(&lines, 0.02);
    let f = g.faces.iter().find(|f| f.region.contains(q))?;
    let part = ev.panels.iter().zip(&ev.panel_of).find(|((_, p), _)| f.region.contains(*p)).map(|x| *x.1);
    Some((f.region.outer.clone(), part))
}

/// The chosen picture goes on the side that was clicked.
pub fn put_on_side(app: &mut App, d: &mut Doc, q: P2) {
    app.simple.to_side = false;
    let Some((outline, _)) = side_at(d, q) else { return };
    let area = BBox::of(outline.iter().copied());
    if let Some(id) = d.sel.first().copied() {
        place(d, id, |p| cover(p, area));
    }
}
