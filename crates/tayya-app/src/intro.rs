//! What is seen before the first box: the splash screen while the library loads, and once, the
//! very first time, a welcome with the choice of the language.

use crate::app::App;
use crate::brand::{self, Logo};
use crate::doc::Doc;
use crate::lang::tr;
use crate::simple::Step;
use crate::theme::{self, pal};
use crate::thumbs::{default_material, Source};
use crate::{icons, view3d};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, ColorImage, Context, FontId, Id, Key, LayerId, Order, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Ui, Vec2,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tayya_geom::{pt, Xf};
use tayya_model::{Camera, DrawingKind, Geom, Material, Model3D, Picture};

/// Seconds: the longest that the splash screen waits for pictures, and how long it takes to fade.
const LONGEST: f32 = 2.5;
const FADE: f32 = 0.28;

/// The splash screen. It goes away as soon as the library and its first pictures are ready.
pub struct Splash {
    since: Instant,
    library: Arc<AtomicBool>,
    /// How much of the line is filled. It only grows.
    done: f32,
    leaving: Option<Instant>,
}

impl Splash {
    pub fn new(ctx: &Context) -> Splash {
        let library = Arc::new(AtomicBool::new(false));
        let (ready, ctx) = (library.clone(), ctx.clone());
        std::thread::spawn(move || {
            tayya_library::designs();
            tayya_library::components();
            ready.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
        Splash { since: Instant::now(), library, done: 0.0, leaving: None }
    }

    /// While this is true nothing else has to be drawn.
    pub fn covers(&self) -> bool {
        self.leaving.is_none()
    }

    /// Draws it over everything. False when it is gone.
    pub fn show(&mut self, app: &mut App, ctx: &Context) -> bool {
        let part = if self.library.load(Ordering::Relaxed) {
            let list: Vec<Source> = if app.docs.is_empty() { tayya_library::popular().into_iter().take(16).map(Source::Library).collect() } else { vec![] };
            let ready = list.iter().filter(|s| app.thumbs.get(s).1.is_some()).count();
            0.3 + 0.7 * (ready + 1) as f32 / (list.len() + 1) as f32
        } else {
            0.12
        };
        self.done += (part - self.done).max(0.0) * 0.35;
        let hurry = ctx.input(|i| i.pointer.any_pressed() || i.key_pressed(Key::Escape));
        let ready = part > 0.99 && self.done > 0.97;
        if self.leaving.is_none() && (ready || hurry && part > 0.2 || self.since.elapsed().as_secs_f32() > LONGEST) {
            self.leaving = Some(Instant::now());
        }
        let gone = self.leaving.map_or(0.0, |t| t.elapsed().as_secs_f32() / FADE);
        if gone >= 1.0 {
            return false;
        }
        self.draw(ctx, 1.0 - gone * gone);
        ctx.request_repaint();
        true
    }

    fn draw(&self, ctx: &Context, seen: f32) {
        let all = ctx.content_rect();
        let p = ctx.layer_painter(LayerId::new(Order::Debug, Id::unique("splash")));
        let ink = |c: Color32| c.gamma_multiply(seen);
        p.rect_filled(all, 0.0, ink(brand::BLACK));
        let m = all.center() - vec2(0.0, 26.0);
        brand::draw(&p, Logo::Icon, m, 92.0, ink(brand::STONE));
        p.text(m + vec2(0.0, 98.0), Align2::CENTER_CENTER, brand::NAME, theme::strong(20.0), ink(brand::LIGHT));
        let line = Rect::from_center_size(pos2(m.x, all.bottom() - 64.0), vec2(180.0, 2.0));
        p.rect_filled(line, 1.0, ink(Color32::from_rgb(52, 52, 50)));
        // It fills in the direction that the language is read in.
        let mut full = line;
        if crate::lang::is_arabic() {
            full.min.x = line.right() - line.width() * self.done;
        } else {
            full.max.x = line.left() + line.width() * self.done;
        }
        crate::mirror::keep(&p, line, || p.rect_filled(full, 1.0, ink(brand::STONE)));
    }
}

/// The welcome of the first start.
pub struct Welcome {
    film: Arc<Film>,
    picture: Option<TextureHandle>,
}

/// A box that folds itself up, drawn on a thread of its own.
struct Film {
    frame: Mutex<Option<ColorImage>>,
    /// Size of the picture in pixels.
    size: Mutex<[usize; 2]>,
    stop: AtomicBool,
}

impl Welcome {
    pub fn new() -> Welcome {
        Welcome { film: Arc::new(Film { frame: Mutex::default(), size: Mutex::new([0, 0]), stop: AtomicBool::new(false) }), picture: None }
    }

    /// Fills the window. False when the person is ready to start.
    pub fn show(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let all = ui.max_rect();
        let half = Rect::from_min_max(all.min, pos2(all.left() + (all.width() * 0.5).round(), all.bottom()));
        self.the_box(ui, half);
        let right = Rect::from_min_max(half.right_top(), all.max);
        ui.painter().rect_filled(right, 0.0, pal(ui).panel);
        let column = Rect::from_center_size(right.center(), vec2(400.0_f32.min(right.width() - 60.0), 470.0));
        let mut stay = true;
        ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| stay = words(app, ui));
        if ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
            stay = false;
        }
        if !stay {
            self.film.stop.store(true, Ordering::Relaxed);
        }
        stay
    }

    fn the_box(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, brand::STONE);
        let k = ui.ctx().pixels_per_point();
        let size = [(r.width() * k) as usize, (r.height() * k) as usize];
        let first = {
            let mut s = self.film.size.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *s, size) == [0, 0]
        };
        if first {
            let (film, ctx) = (self.film.clone(), ui.ctx().clone());
            std::thread::spawn(move || fold(&film, &ctx));
        }
        if let Some(image) = self.film.frame.lock().ok().and_then(|mut f| f.take()) {
            match &mut self.picture {
                Some(t) => t.set(image, TextureOptions::LINEAR),
                None => self.picture = Some(ui.ctx().load_texture("welcome", image, TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.picture {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            crate::mirror::keep(ui.painter(), r, || _ = ui.painter().image(t.id(), r, whole, Color32::WHITE));
        }
    }
}

fn words(app: &mut App, ui: &mut Ui) -> bool {
    let c = pal(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.label(egui::RichText::new(tr("Welcome")).font(theme::strong(34.0)));
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tr("From box size to print files in five steps.")).size(16.0).color(c.muted));
    ui.add_space(26.0);
    for (i, s) in Step::ALL.into_iter().enumerate() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let at = Rect::from_center_size(pos2(r.left() + 11.0, r.center().y), Vec2::splat(22.0));
        icons::draw_in(ui.painter(), at, ["flat", "image", "box3d", "layout", "folder"][i], c.ink);
        let g = crate::rtl::line(ui.painter(), &tr(s.name()), FontId::proportional(theme::HEAD), c.ink);
        ui.painter().galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, c.ink);
    }
    ui.add_space(26.0);
    // Each language is offered in its own words.
    let half = vec2((ui.available_width() - 10.0) / 2.0, 48.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (name, arabic) in [("العربية", true), ("English", false)] {
            let (r, resp) = ui.allocate_exact_size(half, Sense::click());
            let on = app.prefs.arabic == arabic;
            let edge = if on { Stroke::new(2.0, c.ink) } else { Stroke::new(1.0, if resp.hovered() { c.muted } else { c.line }) };
            ui.painter().rect(r, 8.0, c.panel, edge, StrokeKind::Inside);
            let g = crate::rtl::line(ui.painter(), name, if on { theme::strong(theme::HEAD) } else { FontId::proportional(theme::HEAD) }, c.ink);
            ui.painter().galley(r.center() - g.size() / 2.0, g, c.ink);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
            if resp.clicked() {
                app.prefs.arabic = arabic;
                crate::lang::set_arabic(arabic);
            }
        }
    });
    ui.add_space(10.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    ui.painter().rect_filled(r, 8.0, if resp.hovered() { c.accent.gamma_multiply(0.86) } else { c.accent });
    let g = crate::rtl::line(ui.painter(), &tr("Choose a box"), theme::strong(theme::HEAD), c.on_accent);
    ui.painter().galley(r.center() - g.size() / 2.0, g, c.on_accent);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Choose a box"));
    !resp.clicked()
}

/// Folds a black box with the logo on it, once, and keeps the last picture sharp.
fn fold(film: &Film, ctx: &Context) {
    let Some((model, f)) = own_box() else { return };
    let total = tayya_fold::sequence::total_time(&f.phases);
    let start = Instant::now();
    let mut last = ([0, 0], false);
    while !film.stop.load(Ordering::Relaxed) {
        let t = ((start.elapsed().as_secs_f64() - 0.35) / 3.6).clamp(0.0, 1.0);
        let full = *film.size.lock().unwrap_or_else(|e| e.into_inner());
        if last == (full, true) {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        // Slow at both ends. The pictures on the way may be smaller, so that they come quickly.
        let eased = t * t * (3.0 - 2.0 * t);
        let small = if t < 1.0 { (full[0].max(full[1]) as f64 / 640.0).max(1.0) } else { 1.0 };
        let (w, h) = ((full[0] as f64 / small) as usize, (full[1] as f64 / small) as usize);
        let camera = Camera { yaw: -12.0 - 22.0 * eased, pitch: 10.0 + 11.0 * eased, zoom: 0.66 + 0.06 * eased, ..Default::default() };
        let s = brand::STONE;
        let pic = view3d::picture(&model, &f, total * eased, w.max(2), h.max(2), Some([s.r(), s.g(), s.b()]), &camera);
        if let Ok(mut slot) = film.frame.lock() {
            *slot = Some(ColorImage::from_rgba_unmultiplied([pic.w, pic.h], &pic.rgba));
        }
        last = (full, t >= 1.0);
        ctx.request_repaint();
    }
}

fn own_box() -> Option<(Model3D, Arc<crate::doc::Folded>)> {
    let design = tayya_library::designs().iter().find(|d| d.code == "A20.20.03.03")?;
    let board = Material { front: [24, 24, 24], back: [232, 232, 229], ..default_material(design.board) };
    let (mut project, id) = Source::Library(design).open(Some(&board)).ok()?;
    for (name, size) in [("L", "95"), ("B", "42"), ("H", "130")] {
        project.params.set(name, size);
    }
    let mut doc = Doc::new(project, id);
    let front = front_of(&mut doc)?;
    let (w, h) = (54.0, 54.0 / f64::from(Logo::Icon.shape()));
    let picture = Picture {
        name: "logo".into(),
        px: Logo::Icon.pixels(),
        file: Arc::new(Logo::Icon.in_color(brand::STONE)),
        place: Xf::scale(w, h).then(Xf::translate(front - pt(w, h) * 0.5)),
        back_side: false,
        master: None,
    };
    doc.add_objects("Logo", vec![crate::act::object(Geom::Picture(picture), doc.style)]);
    let m = doc.project.add_drawing("3D", DrawingKind::Model3D(Model3D::new(id)));
    let folded = doc.fold(m)?;
    Some((Model3D { shading: tayya_model::Shading::Solid, ..Model3D::new(id) }, folded))
}

/// The middle of the front: the large side that the lid hangs on.
fn front_of(doc: &mut Doc) -> Option<tayya_geom::P2> {
    let ev = doc.eval(doc.active);
    let corner = ev.panels.iter().find(|p| p.0 == "Main panel 3")?.1;
    let (outline, _) = crate::simple::side_at(doc, corner)?;
    Some(tayya_geom::BBox::of(outline).center())
}
