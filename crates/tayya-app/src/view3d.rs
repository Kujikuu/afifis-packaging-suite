//! The 3D window: turning the box around, picking panels, playing the folding.

use crate::app::App;
use crate::doc::{panel_name, Doc, Folded};
use crate::lang::tr;
use crate::theme;
use crate::tools::Tool;
use eframe::egui::{self, vec2, Align2, Color32, ColorImage, FontId, Key, PointerButton, Pos2, Rect, Sense, Shape, Stroke, TextureOptions, Ui};
use tayya_fold::{mesh, render, sequence, v3, Artwork, Frame, Mesh, Scene, View, V3};
use tayya_geom::{pt, P2};
use tayya_model::{expr::show as num, Camera, DrawingId, DrawingKind, HingeKey, Model3D, Phase};

pub fn show(app: &mut App, ui: &mut Ui) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    app.canvas = rect;
    let c = theme::pal(ui);
    let dark = ui.visuals().dark_mode;
    let bg = c.canvas3d;
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(bg[0], bg[1], bg[2]));
    let Some(mut doc) = app.take_doc() else { return };
    let id = doc.active;
    let Some(folded) = doc.fold(id) else {
        app.put_doc(doc);
        return;
    };
    let total = sequence::total_time(&folded.phases);
    let mut look = doc.looks.remove(&id).unwrap_or_default();
    look.time = look.time.clamp(0.0, total);

    // Playing.
    if look.speed != 0.0 {
        let dt = f64::from(ui.input(|i| i.stable_dt)).min(0.1);
        look.time += dt * look.speed;
        let over = look.time > total || look.time < 0.0;
        if over && look.looped {
            look.time = if look.speed > 0.0 { 0.0 } else { total };
        } else if over {
            look.time = look.time.clamp(0.0, total);
            look.speed = 0.0;
        }
        ui.ctx().request_repaint();
    }

    // Turning, moving, zooming.
    let mut cam = camera_now(&doc, id, &folded.phases, look.time);
    let start = cam;
    let d = resp.drag_delta();
    if resp.dragged_by(PointerButton::Primary) && doc.tool.tool != Tool::Pan {
        cam.yaw -= f64::from(d.x) * 0.4;
        cam.pitch = (cam.pitch + f64::from(d.y) * 0.4).clamp(-89.0, 89.0);
    }
    if resp.dragged_by(PointerButton::Middle)
        || resp.dragged_by(PointerButton::Secondary)
        || (doc.tool.tool == Tool::Pan && resp.dragged_by(PointerButton::Primary))
    {
        cam.pan[0] += f64::from(d.x / rect.width());
        cam.pan[1] += f64::from(d.y / rect.height());
    }
    if resp.contains_pointer() {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
        if app.trackpad && zoom == 1.0 {
            cam.pan[0] += f64::from(scroll.x / rect.width());
            cam.pan[1] += f64::from(scroll.y / rect.height());
        }
        let k = f64::from(if zoom != 1.0 || app.trackpad { zoom } else { (scroll.y * 0.004).exp() });
        cam.zoom = (cam.zoom * k).clamp(0.05, 60.0);
    }
    let moved = cam != start;
    if moved {
        set_camera(&mut doc, id, cam);
    }

    let m = doc.model(id).cloned().unwrap_or_else(|| Model3D::new(0));
    let mut body = body_at(&m, &folded, look.time);
    if doc.project.one_up(m.source).is_some_and(|o| o.show_glue) {
        tayya_fold::glue::add(&mut body, &doc.glue(m.source), folded.material.real_thickness);
    }
    let (center, radius) = frame_of(&folded, &body);
    let view = View::new(&cam, center, radius, f64::from(rect.width()), f64::from(rect.height()));

    // Only drawn again when something changed. A quick coarse picture while it moves.
    let busy = moved || look.speed != 0.0 || resp.is_pointer_button_down_on() && resp.dragged();
    let ppp = f64::from(ui.ctx().pixels_per_point());
    let k = if busy { (ppp * app.speed3d).min(ppp) } else { ppp };
    let (w, h) = (((f64::from(rect.width()) * k) as usize).max(16), ((f64::from(rect.height()) * k) as usize).max(16));
    let key = format!("{} {id} {:?} {:.4} {w} {h} {busy} {:?} {dark} {}", doc.version, cam, look.time, look.panel, app.simple.check.key());
    if look.drawn.as_deref() != Some(&key) || look.texture.is_none() {
        let big = View::new(&cam, center, radius, w as f64, h as f64);
        let t0 = std::time::Instant::now();
        let marked = app.simple.check.marked(&folded, doc.version);
        let mut scene = scene(&m, &folded, &body, big, Some(bg), look.panel, if busy { 1 } else { 2 });
        scene.artwork = marked.as_deref().or(scene.artwork);
        let f = render(&scene, w, h);
        if busy {
            // Aim for smooth movement on slow computers too.
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            app.speed3d = (app.speed3d
                * if ms > 45.0 {
                    0.85
                } else if ms < 18.0 {
                    1.08
                } else {
                    1.0
                })
            .clamp(0.35, 1.0);
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &f.rgba);
        match &mut look.texture {
            Some(t) => t.set(img, TextureOptions::LINEAR),
            None => look.texture = Some(ui.ctx().load_texture("model", img, TextureOptions::LINEAR)),
        }
        look.drawn = Some(key);
        if busy {
            ui.ctx().request_repaint();
        }
    }
    if let Some(t) = &look.texture {
        ui.painter().image(t.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    }

    let to = |p: V3| {
        let q = view.project(p).0;
        rect.min + vec2(q.x as f32, q.y as f32)
    };
    let p = ui.painter_at(rect);

    // Picking.
    let mouse = resp.hover_pos();
    let found = mouse.and_then(|q| tayya_fold::render::pick(&body, &view, pt(f64::from(q.x - rect.min.x), f64::from(q.y - rect.min.y))));
    if doc.tool.tool == Tool::Measure3D {
        measure(&mut doc, &mut look, &folded, &body, found, &resp, &p, &to, c);
    } else if resp.clicked_by(PointerButton::Primary) {
        look.panel = found.map(|f| f.0);
        if doc.tool.tool == Tool::Base {
            if let Some((i, _, _)) = found {
                let key = folded.structure.panels[i].key;
                doc.change("Set base panel", |p| edit_model(p, id, |m| m.base = Some(key)));
                doc.tool.start(Tool::Select);
            }
        }
    }
    if let Some((i, _, _)) = found.filter(|_| !resp.dragged() && doc.tool.tool != Tool::Measure3D) {
        resp.clone().on_hover_text(tr(panel_name(&m, &folded.structure, i)));
    }

    if let Some(i) = look.panel.filter(|i| *i < folded.structure.panels.len()) {
        let q = tayya_geom::poly::inner_point(&folded.structure.panels[i].region.outer);
        let at = to(body.places[i].at(q, 0.0));
        tag(&p, at, &panel_name(&m, &folded.structure, i), c);
    }
    for pair in &m.measures {
        let ends: Vec<V3> = pair.iter().filter_map(|(k, q)| Some(body.places.get(folded.structure.panel_by_key(*k)?)?.at(*q, 0.0))).collect();
        if let [a, b] = ends[..] {
            dimension(&p, to(a), to(b), &num((b - a).len(), 1), c);
        }
    }
    if m.show_overall {
        overall(&p, &body, &view, &to, c);
    }
    if folded.structure.panels.is_empty() {
        p.text(rect.center(), Align2::CENTER_CENTER, tr("The drawing has no closed outline to fold yet"), FontId::proportional(crate::theme::LARGE), c.muted);
    }
    if !ui.ctx().egui_wants_keyboard_input() && !app.dialog_open() {
        if ui.input(|i| i.key_pressed(Key::Space)) {
            look.speed = if look.speed != 0.0 { 0.0 } else { 1.0 };
            if look.speed > 0.0 && look.time >= total {
                look.time = 0.0;
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if doc.tool.tool == Tool::Select {
                look.panel = None;
            }
            look.corners.clear();
            doc.tool.start(Tool::Select);
        }
    }
    doc.looks.insert(id, look);
    app.put_doc(doc);
}

/// Everything that the renderer needs for one picture.
pub fn scene<'a>(m: &Model3D, f: &'a Folded, body: &'a Mesh, view: View, bg: Option<[u8; 3]>, highlight: Option<usize>, quality: usize) -> Scene<'a> {
    Scene {
        mesh: body,
        view,
        shading: m.shading,
        artwork: m.show_images.then_some(&f.artwork),
        front: f.material.front,
        back: f.material.back,
        flute: f.material.is_corrugated().then_some(f.material.real_thickness * 2.0),
        background: bg,
        floor: true,
        highlight,
        quality,
    }
}

/// The box and its contents at a moment of the folding.
pub fn body_at(m: &Model3D, f: &Folded, time: f64) -> Mesh {
    body_with(m, f, &sequence::state_at(&f.phases, time), time)
}

/// The same with fold angles of its own. The products stand as they do at that moment.
pub fn body_with(m: &Model3D, f: &Folded, angles: &sequence::Angles, time: f64) -> Mesh {
    let t = f.material.real_thickness;
    let mut body = mesh::build(&f.structure, &f.setup, angles, t, &m.hidden);
    tayya_fold::goods::add(&mut body, &f.structure, &f.setup, &f.phases, &f.goods, &f.parts, time, t);
    body
}

/// The closed box, with its top open when that shows what is in it.
pub fn body_to_show(m: &Model3D, f: &Folded) -> Mesh {
    let inside = f.goods.iter().any(|g| !g.hidden && g.spot == tayya_model::goods::Spot::Inside);
    let closed = sequence::state_at(&f.phases, f64::MAX);
    let empty = || mesh::build(&f.structure, &f.setup, &closed, f.material.real_thickness, &m.hidden);
    let open = if inside { tayya_fold::photo::opened(&f.structure, &f.setup, &closed, &empty(), 0.15) } else { None };
    body_with(m, f, &open.unwrap_or(closed), f64::MAX)
}

/// The box of a small picture: a little open when that tells more about how it closes.
pub fn body_in_library(m: &Model3D, f: &Folded) -> Mesh {
    let closed = sequence::state_at(&f.phases, f64::MAX);
    let whole = mesh::build(&f.structure, &f.setup, &closed, f.material.real_thickness, &m.hidden);
    let part = tayya_fold::photo::telling(&f.structure, &f.setup, &closed, &whole);
    if part < 1.0 && f.goods.is_empty() {
        body_at(m, f, sequence::total_time(&f.phases) * part)
    } else {
        body_to_show(m, f)
    }
}

/// A web page that shows the box, to send to somebody.
pub fn web_page(m: &Model3D, f: &Folded, name: &str) -> Result<String, String> {
    let (total, t) = (sequence::total_time(&f.phases), f.material.real_thickness);
    let count = ((total * tayya_fold::web::MOMENTS).ceil() as usize).max(1);
    let moments: Vec<Mesh> = (0..=count)
        .map(|i| {
            let time = total * i as f64 / count as f64;
            let mut body = mesh::build_in_parts(&f.structure, &f.setup, &sequence::state_at(&f.phases, time), t, &m.hidden, Some(3));
            tayya_fold::goods::add(&mut body, &f.structure, &f.setup, &f.phases, &f.goods, &f.parts, time, t);
            body
        })
        .collect();
    let art = m.show_images.then_some(&f.artwork);
    let c = crate::brand::BLACK;
    let words = tayya_fold::web::Words {
        play: crate::lang::tr("Play"),
        pause: crate::lang::tr("Pause"),
        views: ["Corner", "Front", "Back", "Top"].map(crate::lang::tr),
        see_through: crate::lang::tr("See-through"),
        button: [c.r(), c.g(), c.b()],
        logo: include_str!("../assets/logo/web.svg"),
    };
    tayya_fold::web::page(&moments, total, f.material.front, f.material.back, art, &m.camera, name, &words)
}

/// A PDF page in which Adobe Acrobat can turn the box.
pub fn pdf(m: &Model3D, f: &Folded, time: f64, name: &str) -> Result<Vec<u8>, String> {
    let body = body_at(m, f, time);
    let names = tayya_fold::prc::Names { outside: tr("Outside"), inside: tr("Inside"), edges: tr("Cut edges"), lines: tr("Lines"), product: tr("Product") };
    let art = m.show_images.then_some(&f.artwork);
    let model = tayya_fold::prc::write(name, &tayya_fold::prc::parts(&body, f.material.front, f.material.back, art, &names));

    let [_, _, w, h] = tayya_io::pdf_3d::PLACE;
    let (middle, radius) = frame_of(f, &body);
    let view = |name: &str, yaw: f64, pitch: f64, see_through: bool| {
        let camera = Camera { yaw, pitch, perspective: true, ..Default::default() };
        let (camera, distance, angle) = View::new(&camera, middle, radius, w, h).for_pdf(w.min(h));
        tayya_io::pdf_3d::View { name: tr(name), camera, distance, angle, see_through }
    };
    let corner = Camera::default();
    let views = [
        view("Corner", corner.yaw, corner.pitch, false),
        view("Front", 0.0, 0.0, false),
        view("Back", 180.0, 0.0, false),
        view("Top", 0.0, 89.0, false),
        view("See-through", corner.yaw, corner.pitch, true),
    ];
    // Three dots for each point on the paper print well.
    let shot = picture(m, f, time, (w * 3.0) as usize, (h * 3.0) as usize, Some([255; 3]), &corner);
    let poster = tayya_fold::export::jpeg(&shot)?;
    let hint = tr("Open this page in Adobe Acrobat Reader on a computer, then click the box to turn it.");
    tayya_io::pdf_3d::write(&tayya_io::pdf_3d::Scene { title: name, hint: &hint, model: &model, poster: &poster, views: &views })
}

/// The middle and size of the closed box, so the view stands still while it folds.
fn frame_of(f: &Folded, now: &Mesh) -> (V3, f64) {
    let _ = f;
    ((now.min + now.max) * 0.5, (now.max - now.min).len() / 2.0)
}

/// A finished picture at any moment, for exports and previews.
pub fn picture(m: &Model3D, f: &Folded, time: f64, w: usize, h: usize, bg: Option<[u8; 3]>, cam: &Camera) -> Frame {
    picture_with(m, f, None, time, w, h, bg, cam)
}

/// The same with other artwork on the box, when there is any.
#[allow(clippy::too_many_arguments)]
pub fn picture_with(m: &Model3D, f: &Folded, art: Option<&Artwork>, time: f64, w: usize, h: usize, bg: Option<[u8; 3]>, cam: &Camera) -> Frame {
    picture_of(&body_at(m, f, time), m, f, art, w, h, bg, cam)
}

#[allow(clippy::too_many_arguments)]
pub fn picture_of(body: &Mesh, m: &Model3D, f: &Folded, art: Option<&Artwork>, w: usize, h: usize, bg: Option<[u8; 3]>, cam: &Camera) -> Frame {
    let (center, radius) = frame_of(f, body);
    let view = View::new(cam, center, radius, w as f64, h as f64);
    let mut scene = scene(m, f, body, view, bg, None, 2);
    scene.artwork = art.or(scene.artwork);
    render(&scene, w, h)
}

/// The step's own camera while the animation is in that step, moving smoothly from the last one.
fn camera_now(doc: &Doc, id: DrawingId, phases: &[Phase], time: f64) -> Camera {
    let own = doc.model(id).map(|m| m.camera).unwrap_or_default();
    let mut cam = own;
    let mut t = time;
    for s in phases.iter().flat_map(|p| &p.steps) {
        if t <= 0.0 {
            break;
        }
        if let Some(v) = s.view {
            let k = (t / s.time.max(1e-6)).min(1.0);
            cam = Camera {
                yaw: cam.yaw + (v.yaw - cam.yaw) * k,
                pitch: cam.pitch + (v.pitch - cam.pitch) * k,
                zoom: cam.zoom + (v.zoom - cam.zoom) * k,
                pan: [cam.pan[0] + (v.pan[0] - cam.pan[0]) * k, cam.pan[1] + (v.pan[1] - cam.pan[1]) * k],
                perspective: cam.perspective,
            };
        }
        t -= s.time;
    }
    cam
}

/// The camera is kept in the file, but turning the view is not a step to undo.
pub fn set_camera(doc: &mut Doc, id: DrawingId, cam: Camera) {
    edit_model(&mut doc.project, id, |m| {
        m.camera = cam;
        // A step with its own camera would pull the view back at once.
        if m.phases.iter().flat_map(|p| &p.steps).any(|s| s.view.is_some()) {
            for s in m.phases.iter_mut().flat_map(|p| &mut p.steps) {
                s.view = s.view.map(|_| cam);
            }
        }
    });
}

pub fn edit_model(p: &mut tayya_model::Project, id: DrawingId, f: impl FnOnce(&mut Model3D)) {
    if let Some(DrawingKind::Model3D(m)) = p.drawing_mut(id).map(|d| &mut d.kind) {
        f(m);
    }
}

/// The fold line that moves a panel.
pub fn hinge_of(f: &Folded, panel: usize) -> Option<HingeKey> {
    f.setup.trees.iter().flat_map(|t| &t.0.links).find(|l| l.0 == panel).map(|l| f.structure.hinges[l.1].key)
}

/// Makes the automatic folding steps the person's own, so that they can be changed.
pub fn own_phases(m: &mut Model3D, f: &Folded) {
    if m.phases.is_empty() {
        m.phases = f.phases.clone();
    }
}

/// Sets the angle at which a fold ends. It goes into the step that already moves it.
pub fn set_fold(m: &mut Model3D, f: &Folded, h: HingeKey, angle: f64, step: Option<usize>) {
    own_phases(m, f);
    let mut steps: Vec<_> = m.phases.iter_mut().flat_map(|p| &mut p.steps).collect();
    let at = step.or_else(|| steps.iter().rposition(|s| s.folds.iter().any(|x| x.0 == h))).unwrap_or(steps.len().saturating_sub(1));
    if let Some(s) = steps.get_mut(at) {
        match s.folds.iter_mut().find(|x| x.0 == h) {
            Some(x) => x.1 = angle,
            None => s.folds.push((h, angle)),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn measure(
    doc: &mut Doc,
    look: &mut crate::doc::Look3,
    f: &Folded,
    body: &Mesh,
    found: Option<(usize, V3, P2)>,
    resp: &egui::Response,
    p: &egui::Painter,
    to: &dyn Fn(V3) -> Pos2,
    c: &theme::Palette,
) {
    let id = doc.active;
    if let Some((i, _, flat)) = found {
        // Corners of the panel are what people measure between.
        let corners = tayya_geom::region::simplify(&f.structure.panels[i].region.outer, 0.2);
        let q = corners.into_iter().min_by(|a, b| a.dist(flat).total_cmp(&b.dist(flat))).unwrap_or(flat);
        let at = to(body.places[i].at(q, 0.0));
        p.circle_stroke(at, 5.0, Stroke::new(1.6, c.pick));
        if resp.clicked() {
            look.corners.push((f.structure.panels[i].key, q));
        }
    }
    for (k, q) in &look.corners {
        if let Some(i) = f.structure.panel_by_key(*k) {
            p.circle_filled(to(body.places[i].at(*q, 0.0)), 4.0, c.pick);
        }
    }
    if let [a, b] = look.corners[..] {
        doc.change("Measure in 3D", |p| edit_model(p, id, |m| m.measures.push([a, b])));
        look.corners.clear();
    }
}

fn tag(p: &egui::Painter, at: Pos2, text: &str, c: &theme::Palette) {
    let g = p.layout_no_wrap(tr(text), FontId::proportional(crate::theme::TEXT), c.ink);
    let r = Rect::from_center_size(at, g.size() + vec2(12.0, 6.0));
    p.rect(r, 4.0, c.panel.gamma_multiply(0.94), Stroke::new(1.0, c.pick), egui::StrokeKind::Outside);
    p.galley(r.min + vec2(6.0, 3.0), g, c.ink);
}

fn dimension(p: &egui::Painter, a: Pos2, b: Pos2, text: &str, c: &theme::Palette) {
    let st = Stroke::new(1.2, c.pick);
    p.line_segment([a, b], st);
    let u = (b - a).normalized();
    for (q, d) in [(a, u), (b, -u)] {
        let n = vec2(-d.y, d.x);
        p.add(Shape::convex_polygon(vec![q, q + d * 8.0 + n * 2.6, q + d * 8.0 - n * 2.6], c.pick, Stroke::NONE));
    }
    let g = p.layout_no_wrap(tr(text), FontId::proportional(crate::theme::TEXT), c.ink);
    let r = Rect::from_center_size(a + (b - a) * 0.5, g.size() + vec2(8.0, 3.0));
    p.rect_filled(r, 3.0, c.panel.gamma_multiply(0.92));
    p.galley(r.min + vec2(4.0, 1.5), g, c.ink);
}

/// Length, width and height of the box as it stands now, along the edges nearest to the eye.
fn overall(p: &egui::Painter, m: &Mesh, view: &View, to: &dyn Fn(V3) -> Pos2, c: &theme::Palette) {
    let (lo, hi) = (m.min, m.max);
    if hi.x < lo.x {
        return;
    }
    let e = view.eye();
    let gap = (hi - lo).len() * 0.05;
    let (nx, ny) = (if e.x > (lo.x + hi.x) / 2.0 { hi.x + gap } else { lo.x - gap }, if e.y > (lo.y + hi.y) / 2.0 { hi.y + gap } else { lo.y - gap });
    let (fx, fy) = (if nx > hi.x { lo.x - gap } else { hi.x + gap }, ny);
    dimension(p, to(v3(lo.x, ny, lo.z)), to(v3(hi.x, ny, lo.z)), &num(hi.x - lo.x, 1), c);
    dimension(p, to(v3(nx, lo.y, lo.z)), to(v3(nx, hi.y, lo.z)), &num(hi.y - lo.y, 1), c);
    dimension(p, to(v3(fx, fy, lo.z)), to(v3(fx, fy, hi.z)), &num(hi.z - lo.z, 1), c);
}
