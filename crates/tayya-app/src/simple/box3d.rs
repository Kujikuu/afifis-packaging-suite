//! The box in 3D: a small live picture beside the flat drawing, and step 3 with the folding.

use super::widgets::{choice, size_box, wide_button};
use super::{fact, heading, hint, Step};
use crate::app::App;
use crate::command::Cmd;
use crate::dialogs::{export, Kind};
use crate::lang::tr;
use crate::theme::pal;
use crate::view3d;
use crate::widgets::{check, icon_button};
use eframe::egui::{self, pos2, vec2, Color32, ColorImage, Id, Rect, Sense, TextureHandle, TextureOptions, Ui};
use tayya_io::Options;
use tayya_model::{expr::show as num, Camera, Shading};

/// The small picture, kept until something changes.
#[derive(Default)]
pub struct Preview {
    picture: Option<TextureHandle>,
    key: String,
    /// The newest state, and since when it stands still.
    wanted: (String, f64),
    turn: (f64, f64),
}

impl Preview {
    /// Turns the small box so that it is seen from there.
    pub fn look_from(&mut self, yaw: f64, pitch: f64) {
        let usual = Camera::default();
        self.turn = (yaw - usual.yaw, pitch - usual.pitch);
    }
}

pub fn preview(app: &mut App, ui: &mut Ui, high: f32) {
    let r = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), high));
    crate::mirror::keep_live(ui, r, |ui| small_box(app, ui, high));
}

fn small_box(app: &mut App, ui: &mut Ui, high: f32) {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click_and_drag());
    ui.painter().rect_filled(r, 0.0, Color32::from_rgb(c.canvas3d[0], c.canvas3d[1], c.canvas3d[2]));
    let d = resp.drag_delta();
    app.simple.preview.turn.0 -= f64::from(d.x) * 0.5;
    app.simple.preview.turn.1 = (app.simple.preview.turn.1 + f64::from(d.y) * 0.5).clamp(-80.0, 60.0);
    if let Some(root) = app.doc().and_then(|d| d.root()) {
        redraw(app, ui, root, high, resp.dragged());
    }
    if let Some(t) = &app.simple.preview.picture {
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if resp.on_hover_text(tr("Drag to turn it. Click to open it in 3D.")).clicked() {
        app.go_to_step(Step::Box3d);
    }
}

/// Folds the box again after a change, once the change has settled for a moment.
fn redraw(app: &mut App, ui: &Ui, root: u32, high: f32, turning: bool) {
    let now = ui.input(|i| i.time);
    let k = ui.ctx().pixels_per_point();
    let (w, h) = ((ui.min_rect().width() * k) as usize, (high * k) as usize);
    let (doc, version) = (app.at, app.doc().map_or(0, |d| d.version));
    let turn = app.simple.preview.turn;
    let key = format!("{doc} {root} {version} {w} {h} {turn:?} {} {}", ui.visuals().dark_mode, app.simple.check.key());
    let p = &mut app.simple.preview;
    if p.key == key || w < 20 {
        return;
    }
    if p.wanted.0 != key {
        p.wanted = (key.clone(), now);
    }
    let calm = turning || p.picture.is_none() || now - p.wanted.1 > 0.09;
    if !calm {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        return;
    }
    let bg = pal(ui).canvas3d;
    let Some(id) = app.quiet_model(root) else { return };
    let made = app.with_doc(|_, d| Some((d.model(id)?.clone(), d.fold(id)?))).flatten();
    let Some((m, f)) = made else { return };
    let usual = Camera::default();
    let cam = Camera { yaw: usual.yaw + turn.0, pitch: (usual.pitch + turn.1).clamp(-89.0, 89.0), ..usual };
    let marked = app.simple.check.marked(&f, version);
    let pic = view3d::picture_with(&m, &f, marked.as_deref(), f64::MAX, w, h, Some(bg), &cam);
    let image = ColorImage::from_rgba_unmultiplied([pic.w, pic.h], &pic.rgba);
    let p = &mut app.simple.preview;
    p.key = key;
    match &mut p.picture {
        Some(t) => t.set(image, TextureOptions::LINEAR),
        None => p.picture = Some(ui.ctx().load_texture("small box", image, TextureOptions::LINEAR)),
    }
}

/// Step 3: folding, looking from all sides, the product inside, and pictures of it.
pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    heading(ui, "Fold it");
    app.with_doc(|_, d| {
        let id = d.active;
        let Some(f) = d.fold(id) else { return };
        let total = tayya_fold::sequence::total_time(&f.phases);
        let look = d.looks.entry(id).or_default();
        let mut t = look.time.min(total) / total.max(1e-6);
        ui.horizontal(|ui| {
            let playing = look.speed != 0.0;
            if icon_button(ui, if playing { "pause" } else { "play" }, 34.0, false, if playing { "Pause" } else { "Play" }).clicked() {
                if playing {
                    look.speed = 0.0;
                } else {
                    if look.time >= total {
                        look.time = 0.0;
                    }
                    look.speed = 1.0;
                }
            }
            ui.spacing_mut().slider_width = 230.0;
            if crate::theme::slider(ui, egui::Slider::new(&mut t, 0.0..=1.0).show_value(false)).changed() {
                (look.time, look.speed) = (t * total, 0.0);
            }
        });
    });
    heading(ui, "Look at it from");
    for row in [[Cmd::ViewIso, Cmd::ViewFront, Cmd::ViewBack], [Cmd::ViewTop, Cmd::ViewLeft, Cmd::ViewRight]] {
        ui.columns(3, |col| {
            for (ui, c) in col.iter_mut().zip(row) {
                let name = if c == Cmd::ViewIso { "Corner" } else { c.name() };
                if ui.add_sized([92.0, 30.0], egui::Button::new(tr(name))).clicked() {
                    app.queue.push(c);
                }
            }
        });
    }
    heading(ui, "Show it as");
    let shade = app.doc().and_then(|d| d.model(d.active)).map_or(Shading::SolidWired, |m| m.shading);
    let all = [Shading::SolidWired, Shading::Solid, Shading::Transparent];
    let now = all.iter().position(|s| *s == shade).unwrap_or(9);
    if let Some(i) = choice(ui, &["With edges", "Plain", "See-through"], now) {
        app.queue.push([Cmd::ShadeWired, Cmd::ShadeSolid, Cmd::ShadeTransparent][i]);
    }
    glue(app, ui);
    heading(ui, "In and around the box");
    let any = app.doc().and_then(|d| d.model(d.active)).is_some_and(|m| !m.goods.is_empty());
    if !any {
        hint(ui, "Put a bottle, a can or your own 3D model in the box, and let the box take its size.");
    }
    app.with_doc(|app, d| crate::panels::goods::easy(app, d, ui));
    ui.add_space(6.0);
    heading(ui, "Show it to the customer");
    let id = app.doc().map_or(0, |d| d.active);
    if wide_button(ui, "image", "Picture for the client").clicked() {
        app.queue.push(Cmd::ClientPicture);
    }
    for (icon, name, kind) in [("video", "Save a film of the folding", Kind::Video), ("export", "Save a 3D page for the phone", Kind::Web)] {
        if wide_button(ui, icon, name).clicked() {
            export::quick(app, &ctx, id, kind, Options::default(), false, "3D");
        }
    }
}

/// The switch and the distance, in the easy view.
fn glue(app: &mut App, ui: &mut Ui) {
    let found = app.with_doc(|_, d| {
        let id = d.root()?;
        let one = d.project.one_up(id)?;
        let (on, gap) = (one.show_glue, one.glue_gap());
        Some((id, on, gap, d.glue(id)))
    });
    let Some((id, mut on, gap, glue)) = found.flatten() else { return };
    if glue.is_empty() && !on {
        return;
    }
    ui.add_space(4.0);
    if check(ui, &mut on, "Show where glue goes").changed() {
        app.queue.push(Cmd::ToggleGlue);
    }
    if !on {
        return;
    }
    if let Some(v) = size_box(ui, Id::unique("glue gap"), "Distance from the edges", gap, "mm", false) {
        app.with_doc(|_, d| {
            d.change("Distance of the glue", |p| {
                if let Some(o) = p.one_up_mut(id) {
                    o.glue_gap = Some(v.clamp(0.0, 50.0));
                }
            });
        });
    }
    let area: f64 = glue.iter().map(tayya_fold::glue::Glued::area).sum();
    fact(ui, "Glued area", &format!("{} cm²", num(area / 100.0, 1)), false);
}
