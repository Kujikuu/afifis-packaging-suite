//! The picture for the client: the box in a photo studio, with a look at it before it is saved.

use super::{buttons, window, Dialog};
use crate::app::App;
use crate::doc::{Doc, Folded};
use crate::jobs::Done;
use crate::lang::tr;
use crate::simple::{choice, heading};
use crate::theme::pal;
use crate::widgets::{plain, primary};
use crate::{files, view3d};
use eframe::egui::{
    self, pos2, vec2, Color32, ColorImage, CornerRadius, Frame as Panel, Margin, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use tayya_fold::photo::{opened, parts_of, photo, pieces, settle, side_by_side, Finish, Lamp, Studio, Subject};
use tayya_fold::{sequence, Frame, Mesh};
use tayya_model::{Camera, Model3D};

/// What stands in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    One,
    FrontAndBack,
    OpenAndClosed,
}

/// Width and height of the picture, for a longer side of 1.
const SHAPES: [(&str, f64, f64); 3] = [("Square", 1.0, 1.0), ("Wide", 1.0, 2.0 / 3.0), ("Tall", 0.8, 1.0)];
/// Longer side of the saved picture in pixels, and how carefully it is made.
const FINE: (f64, usize) = (2400.0, 32);
const BACKGROUNDS: [[u8; 3]; 5] = [[255, 255, 255], [236, 236, 234], [214, 205, 192], [198, 208, 212], [48, 48, 50]];

#[derive(Clone, Debug, PartialEq)]
struct Setting {
    show: Show,
    /// How far the open box is closed, from 0 to 1.
    folded: f64,
    studio: Studio,
    shape: usize,
    camera: Camera,
}

pub struct ClientPicture {
    model: Model3D,
    folded: Arc<Folded>,
    name: String,
    set: Setting,
    /// Whether the box has more than one piece, such as a lid and a base.
    parts: bool,
    own: [u8; 3],
    shown: Option<TextureHandle>,
    /// The picture that is being made, and the setting that it shows.
    work: Option<Work>,
    made: Option<(Setting, usize)>,
}

struct Work {
    of: (Setting, usize),
    stop: Arc<AtomicBool>,
    share: Arc<AtomicU32>,
    rx: Receiver<Option<Frame>>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The quick looks, one after the other: part of the full size, and rays for each pixel.
const LOOKS: [(f64, usize); 3] = if cfg!(test) { [(0.1, 2), (0.1, 3), (0.1, 4)] } else { [(0.4, 6), (1.0, 10), (1.0, 48)] };

impl ClientPicture {
    pub fn open(app: &mut App) -> Option<ClientPicture> {
        let made = app.with_doc(|_, d: &mut Doc| {
            let id = d.active;
            let (model, folded) = (d.model(id)?.clone(), d.fold(id)?);
            (!folded.structure.panels.is_empty()).then(|| (model, folded, d.project.name.clone()))
        });
        let Some((model, folded, name)) = made.flatten() else {
            app.fail("Open the box in 3D first.");
            return None;
        };
        let parts = folded.setup.levels.is_some();
        let studio = Studio { background: Some(BACKGROUNDS[1]), finish: Finish::Plain, lamp: Lamp::Soft };
        let camera = Camera { yaw: model.camera.yaw, pitch: model.camera.pitch, ..Default::default() };
        let set = Setting { show: Show::One, folded: 0.2, studio, shape: 0, camera };
        Some(ClientPicture { model, folded, name, set, parts, own: [122, 30, 48], shown: None, work: None, made: None })
    }

    /// Whether a picture of the present setting is on the screen.
    #[cfg(test)]
    pub fn has_picture(&self) -> bool {
        self.made.as_ref().is_some_and(|m| m.0 == self.set)
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        self.keep_up(ctx);
        window(ctx, "Picture for the client", vec2(1036.0, 690.0), |ui| {
            super::above_buttons(ui, |ui| {
                egui::Panel::right("studio settings")
                    .exact_size(326.0)
                    .resizable(false)
                    .frame(Panel::new().inner_margin(Margin { left: 18, right: 16, top: 6, bottom: 6 }))
                    .show(ui, |ui| self.settings(ui));
                egui::CentralPanel::default().frame(Panel::new().inner_margin(Margin::same(14))).show(ui, |ui| self.picture(ui));
            });
            buttons(ui, |ui| {
                let mut stay = true;
                if primary(ui, "Save picture...").clicked() {
                    stay = !self.save(app, ctx);
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }

    fn settings(&mut self, ui: &mut Ui) {
        let s = &mut self.set;
        heading(ui, "In the picture");
        let all = [Show::One, Show::FrontAndBack, Show::OpenAndClosed];
        if let Some(i) = choice(ui, &["One box", "Front and back", "Open and closed"], all.iter().position(|x| *x == s.show).unwrap_or(0)) {
            s.show = all[i];
        }
        if s.show == Show::OpenAndClosed && !self.parts {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                crate::widgets::note(ui, "Opened");
                ui.spacing_mut().slider_width = 150.0;
                crate::theme::slider(ui, egui::Slider::new(&mut s.folded, 0.0..=1.0).show_value(false));
                crate::widgets::note(ui, "Closed");
            });
        }
        ui.add_space(6.0);
        heading(ui, "Background");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for c in BACKGROUNDS {
                if swatch(ui, Some(c), s.studio.background == Some(c), "").clicked() {
                    s.studio.background = Some(c);
                }
            }
            if swatch(ui, None, s.studio.background.is_none(), "See-through, with the shadow only").clicked() {
                s.studio.background = None;
            }
            // Any other colour.
            if ui.color_edit_button_srgb(&mut self.own).changed() {
                s.studio.background = Some(self.own);
            }
        });
        ui.add_space(6.0);
        heading(ui, "Coat on the print");
        let all = [Finish::Plain, Finish::Matte, Finish::Gloss];
        if let Some(i) = choice(ui, &["No coat", "Matte", "Gloss"], all.iter().position(|x| *x == s.studio.finish).unwrap_or(0)) {
            s.studio.finish = all[i];
        }
        ui.add_space(6.0);
        heading(ui, "Lighting");
        if let Some(i) = choice(ui, &["Soft shadow", "Clear shadow"], usize::from(s.studio.lamp == Lamp::Clear)) {
            s.studio.lamp = [Lamp::Soft, Lamp::Clear][i];
        }
        ui.add_space(6.0);
        heading(ui, "Shape of the picture");
        if let Some(i) = choice(ui, &SHAPES.map(|s| s.0), s.shape) {
            s.shape = i;
        }
    }

    fn picture(&mut self, ui: &mut Ui) {
        let c = pal(ui);
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let (_, w, h) = SHAPES[self.set.shape];
        let k = f64::from(area.width() - 2.0).min(f64::from(area.height() - 24.0) / (h / w)) / w;
        let r = Rect::from_center_size(area.center() - vec2(0.0, 11.0), vec2((w * k) as f32, (h * k) as f32));
        crate::mirror::keep_live(ui, r, |ui| {
            let resp = ui.interact(r, ui.scope_id().with("studio picture"), Sense::click_and_drag());
            let d = resp.drag_delta();
            if d != egui::Vec2::ZERO {
                self.set.camera.yaw -= f64::from(d.x) * 0.4;
                // Never from under the floor.
                self.set.camera.pitch = (self.set.camera.pitch + f64::from(d.y) * 0.4).clamp(1.0, 85.0);
            }
            if self.set.studio.background.is_none() {
                checks(ui, r);
            }
            if let Some(t) = &self.shown {
                ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, c.line), StrokeKind::Outside);
        });
        let px = f64::from(ui.ctx().pixels_per_point());
        self.next_look(ui.ctx(), ((w * k * px) as usize, (h * k * px) as usize));
        let line = Rect::from_min_size(pos2(r.left(), r.bottom() + 7.0), vec2(r.width(), 16.0));
        let g = crate::rtl::line(ui.painter(), &tr("Drag to turn it"), egui::FontId::proportional(crate::theme::NOTE), c.muted);
        ui.painter().galley(line.min, g, c.muted);
        // How far the picture on the screen is from the best one.
        if let Some(w) = &self.work {
            let share = f32::from_bits(w.share.load(Ordering::Relaxed));
            let bar = Rect::from_min_size(line.right_top() + vec2(-90.0, 6.0), vec2(90.0, 3.0));
            ui.painter().rect_filled(bar, 1.5, c.button);
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(90.0 * share, 3.0)), 1.5, c.muted);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
    }

    /// Takes what is ready.
    fn keep_up(&mut self, ctx: &egui::Context) {
        let Some(got) = self.work.as_ref().and_then(|w| w.rx.try_recv().ok()) else { return };
        let Some(w) = self.work.take() else { return };
        let Some(f) = got else { return };
        let image = ColorImage::from_rgba_unmultiplied([f.w, f.h], &f.rgba);
        match &mut self.shown {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.shown = Some(ctx.load_texture("studio", image, TextureOptions::LINEAR)),
        }
        self.made = Some(w.of.clone());
        ctx.request_repaint();
    }

    /// Starts the next better look at the same setting, or a quick one at a new setting.
    fn next_look(&mut self, ctx: &egui::Context, (w, h): (usize, usize)) {
        if w < 20 || h < 20 {
            return;
        }
        let next = match &self.made {
            Some((s, n)) if *s == self.set => n + 1,
            _ => 0,
        };
        if next >= LOOKS.len() || self.work.as_ref().is_some_and(|w| w.of.0 == self.set || w.of.1 == 0) {
            return;
        }
        let (part, rays) = LOOKS[next];
        let size = ((w as f64 * part) as usize, (h as f64 * part) as usize);
        let (tx, rx) = channel();
        let (stop, share) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (m, f, set, c) = (self.model.clone(), self.folded.clone(), self.set.clone(), ctx.clone());
        let (halt, tell) = (stop.clone(), share.clone());
        std::thread::spawn(move || {
            let frame = take(&m, &f, &set, size, rays, &halt, &|k| tell.store(k.to_bits(), Ordering::Relaxed));
            let _ = tx.send(frame);
            c.request_repaint();
        });
        self.work = Some(Work { of: (self.set.clone(), next), stop, share, rx });
    }

    fn save(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let name = files::safe_name(&self.name);
        let mut dlg = rfd::FileDialog::new().add_filter("PNG picture", &["png"]).set_file_name(format!("{name}, {}.png", tr("Picture").to_lowercase()));
        if let Some(p) = app.doc().and_then(|d| d.path.as_ref()?.parent().map(std::path::Path::to_path_buf)) {
            dlg = dlg.set_directory(p);
        }
        let Some(path) = dlg.save_file() else { return false };
        let path = if path.extension().is_none() { path.with_extension("png") } else { path };
        self.work = None;
        let (m, f, set) = (self.model.clone(), self.folded.clone(), self.set.clone());
        let (_, w, h) = SHAPES[set.shape];
        let size = ((FINE.0 * w) as usize, (FINE.0 * h) as usize);
        app.jobs.start(ctx, "Taking the picture", move |stop| {
            let frame = take(&m, &f, &set, size, FINE.1, stop, &|_| {}).ok_or("Cancelled")?;
            Ok(Done::Files(vec![(path, tayya_fold::export::png(&frame)?)]))
        });
        true
    }
}

/// Puts the boxes in the studio and takes the picture.
fn take(m: &Model3D, f: &Folded, set: &Setting, size: (usize, usize), rays: usize, stop: &AtomicBool, tell: &(dyn Fn(f32) + Sync)) -> Option<Frame> {
    let total = sequence::total_time(&f.phases);
    let piece_of = parts_of(&f.structure, &f.setup);
    let closed = || {
        let mut body = view3d::body_at(m, f, total);
        if f.setup.levels.is_some() {
            settle(&mut body, &piece_of);
        }
        body
    };
    let boxes: Vec<(Mesh, f64)> = match set.show {
        Show::One => vec![(closed(), 0.0)],
        Show::FrontAndBack => vec![(closed(), 0.0), (closed(), 180.0)],
        // A lid lies next to its base.
        Show::OpenAndClosed if f.setup.levels.is_some() => {
            let open = view3d::body_at(m, f, total);
            pieces(&open, &piece_of).into_iter().chain([closed()]).map(|b| (b, 0.0)).collect()
        }
        Show::OpenAndClosed => {
            let shut = closed();
            let angles = opened(&f.structure, &f.setup, &sequence::state_at(&f.phases, total), &shut, set.folded);
            // Things without a lid are shown half folded.
            let open = angles.map_or_else(|| view3d::body_at(m, f, total * set.folded), |a| view3d::body_with(m, f, &a, total));
            vec![(open, 0.0), (shut, 0.0)]
        }
    };
    let list: Vec<(&Mesh, f64)> = boxes.iter().map(|b| (&b.0, b.1)).collect();
    let subject = Subject {
        mesh: side_by_side(&list, &set.camera),
        artwork: m.show_images.then_some(&f.artwork),
        front: f.material.front,
        back: f.material.back,
        flute: f.material.is_corrugated().then_some(f.material.real_thickness * 2.0),
    };
    photo(&subject, &set.studio, &set.camera, size, rays, stop, tell)
}

/// A round button with a colour, or with small squares for no colour.
fn swatch(ui: &mut Ui, color: Option<[u8; 3]>, on: bool, hint: &str) -> egui::Response {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let inner = r.shrink(4.0);
    match color {
        Some([a, b, d]) => _ = ui.painter().rect_filled(inner, 5.0, Color32::from_rgb(a, b, d)),
        None => {
            for (i, j) in [(0, 0), (1, 1), (2, 0), (0, 2), (2, 2)] {
                let at = inner.min + vec2(i as f32, j as f32) * (inner.width() / 3.0);
                ui.painter().rect_filled(Rect::from_min_size(at, inner.size() / 3.0), CornerRadius::ZERO, c.line);
            }
        }
    }
    ui.painter().rect_stroke(inner, 5.0, Stroke::new(1.0, c.line), StrokeKind::Outside);
    if on {
        ui.painter().rect_stroke(r, 7.0, Stroke::new(1.6, c.accent), StrokeKind::Inside);
    }
    let name = color.map_or("No background".into(), |[a, b, d]| format!("Background {a} {b} {d}"));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    if hint.is_empty() {
        resp
    } else {
        resp.on_hover_text(tr(hint))
    }
}

/// The small squares that stand for nothing.
fn checks(ui: &Ui, r: Rect) {
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, Color32::WHITE);
    let side = 10.0;
    for j in 0..(r.height() / side) as i32 + 1 {
        for i in (j % 2..(r.width() / side) as i32 + 1).step_by(2) {
            p.rect_filled(Rect::from_min_size(r.min + vec2(i as f32, j as f32) * side, vec2(side, side)), 0.0, Color32::from_gray(232));
        }
    }
}

pub fn open(app: &mut App) {
    app.dialog = ClientPicture::open(app).map(|p| Dialog::Studio(Box::new(p)));
}
