//! Arabic from right to left. Every window is laid out from left to right, and just before it is
//! drawn the whole picture is turned around like in a mirror: the panel on the right moves to the
//! left, lists start at the right. Texts, icons, pictures and drawings only move to their new
//! place, so they stay readable. The mouse goes the same way back.

use crate::lang::is_arabic;
use eframe::egui::{self, epaint, pos2, vec2, Context, Event, LayerId, Pos2, Rect, Shape, Stroke, Ui};
use epaint::{ClippedShape, TextShape};
use std::sync::{Arc, Mutex};

/// Lines of these widths are never drawn. They mark where something starts that isn't turned
/// around, and where it ends.
const START: f32 = -7001.0;
const END: f32 = -7002.0;
/// Width of the cursor in a text box, which belongs to the text before it.
pub const CURSOR: f32 = 1.51;

/// A place on the screen whose inside isn't turned around, only moved.
#[derive(Clone, Copy)]
struct Place {
    /// Where the widgets think it is.
    rect: Rect,
    /// How far it moves to the right on the screen.
    by: f32,
    layer: Option<LayerId>,
}

#[derive(Default)]
struct Places {
    next: Vec<(Rect, LayerId)>,
    seen: Vec<Place>,
}

static PLACES: Mutex<Places> = Mutex::new(Places { next: vec![], seen: vec![] });

fn places<R>(f: impl FnOnce(&mut Places) -> R) -> R {
    f(&mut PLACES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Draws something that keeps its own left and right, such as an icon.
pub fn keep<R>(p: &egui::Painter, r: Rect, draw: impl FnOnce() -> R) -> R {
    if !is_arabic() {
        return draw();
    }
    let mark = |w| p.add(Shape::LineSegment { points: [r.min, r.max], stroke: Stroke { width: w, color: egui::Color32::WHITE } });
    mark(START);
    let out = draw();
    mark(END);
    out
}

/// The same for a place that also takes the mouse, such as a drawing.
pub fn keep_live<R>(ui: &mut Ui, r: Rect, draw: impl FnOnce(&mut Ui) -> R) -> R {
    if is_arabic() {
        places(|x| x.next.push((r, ui.layer_id())));
    }
    let p = ui.painter().clone();
    keep(&p, r, || draw(ui))
}

/// Turns a point of the window into one of the drawing under it, for things dropped on a drawing.
pub fn into_drawing(ctx: &Context, q: Pos2) -> Pos2 {
    if !is_arabic() {
        return q;
    }
    let x = ctx.content_rect().width() - q.x;
    places(|p| p.seen.iter().find(|p| p.layer.is_some() && p.rect.translate(vec2(p.by, 0.0)).contains(pos2(x, q.y))).map_or(q, |p| pos2(x - p.by, q.y)))
}

/// A menu for the right button on a drawing. Its place is one of the window, not of the drawing.
pub fn context_menu(r: &egui::Response, add: impl FnOnce(&mut Ui)) {
    let popup = egui::Popup::context_menu(r);
    if !is_arabic() {
        popup.show(add);
        return;
    }
    let id = r.id.with("menu place");
    if let Some(q) = r.interact_pointer_pos().filter(|_| r.secondary_clicked()) {
        let by = places(|p| p.seen.iter().find(|p| p.layer.is_some() && p.rect.contains(q)).map_or(0.0, |p| p.by));
        let at = pos2(r.ctx.content_rect().width() - (q.x + by), q.y);
        r.ctx.data_mut(|d| d.insert_temp(id, at));
    }
    let at = r.ctx.data(|d| d.get_temp::<Pos2>(id)).unwrap_or(r.rect.center());
    popup.at_position(at).show(add);
}

/// Turns the picture and the mouse around while the interface is Arabic.
#[derive(Default)]
pub struct Mirror {
    /// While a button is down, the mouse stays in the place where it went down.
    held: Option<Option<Place>>,
}

impl egui::Plugin for Mirror {
    fn debug_name(&self) -> &'static str {
        "right to left"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        if !is_arabic() {
            self.held = None;
            return;
        }
        let w = input.screen_rect.unwrap_or(ctx.content_rect()).width();
        let seen = places(|p| p.seen.clone());
        let find = |q: Pos2| {
            let top = ctx.layer_id_at(pos2(w - q.x, q.y));
            let on = |p: &&Place| p.rect.translate(vec2(p.by, 0.0)).contains(q) && p.layer.is_none_or(|l| top.is_none_or(|t| t == l));
            seen.iter().find(on).copied()
        };
        let turn = |q: Pos2, place: Option<Place>| pos2(place.map_or(w - q.x, |p| q.x - p.by), q.y);
        let mut over = None;
        for e in &mut input.events {
            match e {
                Event::PointerMoved(q) => {
                    over = self.held.unwrap_or_else(|| find(*q));
                    *q = turn(*q, over);
                }
                Event::PointerButton { pos, pressed, .. } => {
                    if *pressed && self.held.is_none() {
                        self.held = Some(find(*pos));
                    }
                    over = self.held.flatten();
                    *pos = turn(*pos, over);
                    if !*pressed {
                        self.held = None;
                    }
                }
                Event::Touch { pos, .. } => *pos = turn(*pos, find(*pos)),
                Event::MouseWheel { delta, .. } => {
                    let live = ctx.pointer_latest_pos().is_some_and(|q| places(|p| p.seen.iter().any(|p| p.layer.is_some() && p.rect.contains(q))));
                    if over.is_none() && !live {
                        delta.x = -delta.x;
                    }
                }
                _ => {}
            }
        }
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut egui::FullOutput) {
        if !is_arabic() {
            output.shapes.iter_mut().for_each(|s| words(&mut s.shape));
            return;
        }
        let w = ctx.content_rect().width();
        let mut seen: Vec<Place> = places(|p| std::mem::take(&mut p.next))
            .into_iter()
            .map(|(rect, layer)| Place { rect, by: w - rect.right() - rect.left(), layer: Some(layer) })
            .collect();
        turn_all(&mut output.shapes, w, &mut seen);
        places(|p| p.seen = seen);
        if let Some(ime) = &mut output.platform_output.ime {
            ime.rect = flip_rect(ime.rect, w);
            ime.cursor_rect = flip_rect(ime.cursor_rect, w);
        }
    }
}

/// Puts Arabic words in their right order.
fn words(s: &mut Shape) {
    match s {
        Shape::Text(t) => t.galley = crate::rtl::fix(t.galley.clone()),
        Shape::Vec(v) => v.iter_mut().for_each(words),
        _ => {}
    }
}

fn flip_rect(r: Rect, w: f32) -> Rect {
    Rect::from_min_max(pos2(w - r.right(), r.top()), pos2(w - r.left(), r.bottom()))
}

fn turn_all(shapes: &mut [ClippedShape], w: f32, seen: &mut Vec<Place>) {
    // How deep the shape is in kept things, and how far the outermost one moves.
    let (mut depth, mut by) = (0, 0.0);
    // The rows of the last text, for the cursor in it.
    let mut rows: Vec<Place> = vec![];
    for s in shapes {
        let clip = s.clip_rect;
        s.clip_rect = flip_rect(clip, w);
        if let Shape::LineSegment { points: [a, b], stroke } = &s.shape {
            if stroke.width == START {
                if depth == 0 {
                    by = w - b.x - a.x;
                }
                depth += 1;
                s.shape = Shape::Noop;
                continue;
            }
            if stroke.width == END {
                depth -= 1;
                s.shape = Shape::Noop;
                continue;
            }
            if stroke.width == CURSOR && !rows.is_empty() {
                let near = |r: &&Place| (r.rect.center().y - (a.y + b.y) / 2.0).abs();
                let row = rows.iter().min_by(|a, b| near(a).total_cmp(&near(b))).map_or(0.0, |r| r.by);
                s.shape.translate(vec2(row, 0.0));
                continue;
            }
        }
        if depth > 0 {
            words(&mut s.shape);
            s.shape.translate(vec2(by, 0.0));
            continue;
        }
        if let Shape::Text(t) = &mut s.shape {
            let r = t.visual_bounding_rect();
            if r.right() > clip.right() + 2.0 && !t.galley.job.text.chars().any(tayya_text::is_arabic) {
                // A long number or formula shows the same part of itself as before.
                let by = s.clip_rect.left() - clip.left();
                rows = vec![Place { rect: r, by, layer: None }];
                t.pos.x += by;
                seen.extend(&rows);
                continue;
            }
            rows = turn_text(t, w);
            // Text boxes cut their text close around it. The mouse has to find the same letters.
            if clip.height() < t.galley.rect.height() + 6.0 && clip.intersects(t.visual_bounding_rect()) {
                seen.extend(&rows);
            }
            continue;
        }
        turn(&mut s.shape, w);
    }
}

/// Moves a text, with each of its rows against the right side. Gives where the rows were.
fn turn_text(t: &mut TextShape, w: f32) -> Vec<Place> {
    let mut g = crate::rtl::fix(t.galley.clone());
    let old = t.pos;
    let r = g.rect;
    t.pos.x = w - (old.x + r.max.x) - r.min.x;
    let ends: Vec<(Rect, f32)> = g.rows.iter().map(|x| (x.rect(), r.min.x + r.max.x - x.rect().max.x)).collect();
    if ends.iter().any(|(q, x)| (q.min.x - x).abs() > 0.01) {
        let g = Arc::make_mut(&mut g);
        for (row, (q, x)) in g.rows.iter_mut().zip(&ends) {
            row.pos.x += x - q.min.x;
        }
    }
    t.galley = g;
    ends.iter().map(|(q, x)| Place { rect: q.translate(old.to_vec2()), by: t.pos.x + x - (old.x + q.min.x), layer: None }).collect()
}

fn turn(s: &mut Shape, w: f32) {
    let x = |p: &mut Pos2| p.x = w - p.x;
    match s {
        Shape::Noop => {}
        Shape::Vec(v) => v.iter_mut().for_each(|s| turn(s, w)),
        Shape::Circle(c) => x(&mut c.center),
        Shape::Ellipse(e) => {
            x(&mut e.center);
            e.angle = -e.angle;
        }
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(x),
        Shape::Band(_) => {
            let r = s.visual_bounding_rect();
            s.translate(vec2(w - r.right() - r.left(), 0.0));
        }
        Shape::Path(p) => {
            // The tick of a check box is the same in both languages.
            let tick = !p.closed && matches!(p.points[..], [a, b, c] if a.x < b.x && b.x < c.x && b.y > a.y && a.y > c.y);
            if tick {
                let by = w - p.points[0].x - p.points[2].x;
                p.points.iter_mut().for_each(|q| q.x += by);
            } else {
                p.points.iter_mut().for_each(x);
            }
        }
        Shape::Rect(r) => {
            let picture = r.brush.is_some();
            r.rect = flip_rect(r.rect, w);
            if !picture {
                let c = &mut r.corner_radius;
                std::mem::swap(&mut c.nw, &mut c.ne);
                std::mem::swap(&mut c.sw, &mut c.se);
            }
        }
        Shape::Text(t) => {
            turn_text(t, w);
        }
        Shape::Mesh(m) => {
            let picture = m.texture_id != egui::TextureId::default();
            let b = m.calc_bounds();
            for v in &mut Arc::make_mut(m).vertices {
                v.pos.x = if picture { v.pos.x + w - b.right() - b.left() } else { w - v.pos.x };
            }
        }
        Shape::QuadraticBezier(b) => b.points.iter_mut().for_each(x),
        Shape::CubicBezier(b) => b.points.iter_mut().for_each(x),
        Shape::Callback(c) => c.rect = flip_rect(c.rect, w),
        Shape::Clear(r) => *r = flip_rect(*r, w),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, FontId};

    fn clipped(shape: Shape) -> ClippedShape {
        ClippedShape { clip_rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 500.0)), shape, transform_after_tessellation: Default::default() }
    }

    #[test]
    fn boxes_change_sides_and_what_is_kept_only_moves() {
        let mark = |width| Shape::LineSegment { points: [pos2(100.0, 0.0), pos2(300.0, 100.0)], stroke: Stroke { width, color: Color32::WHITE } };
        let line = Shape::LineSegment { points: [pos2(110.0, 10.0), pos2(200.0, 10.0)], stroke: Stroke::new(1.0, Color32::RED) };
        let mut s: Vec<ClippedShape> = [line.clone(), mark(START), line, mark(END)].map(clipped).into();
        turn_all(&mut s, 1000.0, &mut vec![]);
        let ends = |s: &ClippedShape| if let Shape::LineSegment { points: [a, b], .. } = &s.shape { (a.x, b.x) } else { panic!() };
        assert_eq!(ends(&s[0]), (890.0, 800.0));
        // The kept part goes from 100..300 to 700..900.
        assert_eq!(ends(&s[2]), (710.0, 800.0));
        assert!(s[1].shape == Shape::Noop && s[3].shape == Shape::Noop);
    }

    #[test]
    fn rows_of_a_text_end_at_the_right() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        ctx.run_ui(Default::default(), |ui| {
            let g = ui.painter().layout("a long first row\nshort".into(), FontId::proportional(crate::theme::LARGE), Color32::BLACK, 900.0);
            let mut t = TextShape::new(pos2(40.0, 20.0), g, Color32::BLACK);
            let rows = turn_text(&mut t, 1000.0);
            for r in &t.galley.rows {
                assert!((t.pos.x + r.rect().right() - 960.0).abs() < 0.6);
            }
            // The mouse finds the same letters again.
            assert!((rows[1].rect.left() + rows[1].by - (t.pos.x + t.galley.rows[1].rect().left())).abs() < 0.01);
        })
        .drop_without_applying_deltas();
    }
}
