//! Puts drawing objects on the screen. Used by the drawing area, previews and thumbnails.

use crate::doc::View2;
use crate::theme;
use eframe::egui::{self, epaint, pos2, Color32, Painter, Pos2, Rect, Shape, Stroke, TextureHandle};
use std::collections::HashMap;
use tayya_geom::{pt, BBox, Curve, P2};
use tayya_model::{Geom, Marks, Object, Picture, Project};

/// Takes drawing millimetres to screen points and back.
#[derive(Clone, Copy)]
pub struct Screen {
    pub rect: Rect,
    pub view: View2,
    /// Looks at the drawing from behind.
    pub rear: bool,
}

impl Screen {
    pub fn fit(rect: Rect, area: BBox, border: f32) -> Screen {
        let k = f64::from((rect.width() - 2.0 * border).max(10.0)) / area.w().max(1e-3);
        let j = f64::from((rect.height() - 2.0 * border).max(10.0)) / area.h().max(1e-3);
        Screen { rect, view: View2 { center: area.center(), scale: k.min(j) }, rear: false }
    }
    pub fn to(&self, p: P2) -> Pos2 {
        let c = self.rect.center();
        let dx = (p.x - self.view.center.x) * self.view.scale * if self.rear { -1.0 } else { 1.0 };
        pos2(c.x + dx as f32, c.y - ((p.y - self.view.center.y) * self.view.scale) as f32)
    }
    pub fn from(&self, p: Pos2) -> P2 {
        let c = self.rect.center();
        let dx = f64::from(p.x - c.x) / self.view.scale * if self.rear { -1.0 } else { 1.0 };
        pt(self.view.center.x + dx, self.view.center.y - f64::from(p.y - c.y) / self.view.scale)
    }
    /// Drawing millimetres in so many screen points.
    pub fn mm(&self, points: f32) -> f64 {
        f64::from(points) / self.view.scale
    }
    pub fn seen(&self) -> BBox {
        BBox::of([self.from(self.rect.min), self.from(self.rect.max)])
    }
}

/// Pictures that were already sent to the graphics card.
#[derive(Default)]
pub struct Pictures {
    /// By the place of the file in memory. The file is kept, so no other one can take that place.
    map: HashMap<usize, (std::sync::Arc<Vec<u8>>, Option<TextureHandle>)>,
}

impl Pictures {
    fn get(&mut self, ctx: &egui::Context, p: &Picture) -> Option<TextureHandle> {
        let key = std::sync::Arc::as_ptr(&p.file) as usize;
        if !self.map.contains_key(&key) {
            // Files that only this list still holds are gone from every drawing.
            self.map.retain(|_, (f, _)| std::sync::Arc::strong_count(f) > 1);
            let load = || {
                let mut img = tayya_fold::artwork::decode(p)?;
                if img.width().max(img.height()) > 2048 {
                    img = image::imageops::thumbnail(
                        &img,
                        2048 * img.width() / img.width().max(img.height()),
                        2048 * img.height() / img.width().max(img.height()),
                    );
                }
                let size = [img.width() as usize, img.height() as usize];
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &img);
                Some(ctx.load_texture(&p.name, pixels, egui::TextureOptions::LINEAR))
            };
            self.map.insert(key, (p.file.clone(), load()));
        }
        self.map.get(&key)?.1.clone()
    }
}

/// How one object should look this time.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Normal,
    Hovered,
    Selected,
    /// Part of something that isn't being edited.
    Faint,
    /// Not made yet.
    Preview,
    Bad,
}

pub struct Brush<'a> {
    pub p: &'a Painter,
    pub s: Screen,
    pub project: &'a Project,
    pub dark: bool,
    /// Scales line widths; thumbnails use thinner lines.
    pub weight: f32,
}

impl Brush<'_> {
    pub fn curve(&self, c: &Curve, stroke: Stroke, dash: &[f32]) {
        let tol = 0.2 / self.s.view.scale;
        let pts: Vec<Pos2> = c.flatten(tol).into_iter().map(|q| self.s.to(q)).collect();
        self.line(pts, stroke, dash);
    }
    pub fn line(&self, pts: Vec<Pos2>, stroke: Stroke, dash: &[f32]) {
        if pts.len() < 2 {
            return;
        }
        // Dashes that nobody can see would only cost time.
        let len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        if dash.is_empty() || len < dash[0] * 1.5 || len > 60_000.0 {
            self.p.add(Shape::line(pts, stroke));
            return;
        }
        let (on, off): (Vec<f32>, Vec<f32>) = dash.chunks(2).map(|c| (c[0], c.get(1).copied().unwrap_or(c[0]))).unzip();
        self.p.extend(Shape::dashed_line_with_offset(&pts, stroke, &on, &off, 0.0));
    }

    pub fn stroke(&self, o: &Object, look: Look) -> (Stroke, Vec<f32>) {
        let c = theme::of(self.dark);
        let s = self.project.style(o.style);
        let base = theme::drawing_color(s.color, self.dark);
        let w = s.weight * self.weight;
        let color = match look {
            Look::Normal => base,
            Look::Faint => base.gamma_multiply(0.45),
            Look::Preview => c.pick,
            // Under the mouse a line keeps its colour and only gets the band behind it.
            Look::Hovered => base,
            Look::Selected => c.pick,
            Look::Bad => c.bad,
        };
        let width = match look {
            Look::Selected => w + 1.2,
            Look::Hovered => w + 0.8,
            Look::Bad => w + 0.8,
            _ => w,
        };
        (Stroke::new(width, color), s.pattern.iter().map(|d| d * self.weight.max(0.6)).collect())
    }

    pub fn object(&self, o: &Object, look: Look, pictures: Option<&mut Pictures>) {
        let (stroke, dash) = self.stroke(o, look);
        match &o.geom {
            Geom::Curve(c) => {
                if matches!(look, Look::Selected | Look::Hovered) {
                    self.curve(c, Stroke::new(stroke.width + 5.0, theme::of(self.dark).halo), &[]);
                }
                self.curve(c, stroke, &dash);
            }
            Geom::Point(p) => {
                let q = self.s.to(*p);
                let r = 4.0;
                self.p.line_segment([pos2(q.x - r, q.y), pos2(q.x + r, q.y)], stroke);
                self.p.line_segment([pos2(q.x, q.y - r), pos2(q.x, q.y + r)], stroke);
            }
            Geom::Text { at, height, angle, text } => {
                self.text(text, *at, *height, *angle, stroke.color, false);
                if matches!(look, Look::Selected | Look::Hovered) {
                    self.frame(o.bbox(), stroke.color);
                }
            }
            Geom::Dim(d) => {
                let size = dim_size(&self.s, self.weight);
                let mut s = d.shape(size);
                let label = tayya_io::dim_text(self.project, d);
                s.fit_text(label.chars().count() as f64 * size * 0.56, size);
                let thin = Stroke::new(stroke.width.min(1.4), stroke.color);
                for (a, b) in &s.lines {
                    self.p.line_segment([self.s.to(*a), self.s.to(*b)], thin);
                }
                for a in &s.arcs {
                    self.curve(a, thin, &[]);
                }
                for (tip, dir) in &s.arrows {
                    let (back, side) = (*tip - *dir * (size * 0.8), dir.left() * (size * 0.18));
                    let tri = vec![self.s.to(*tip), self.s.to(back + side), self.s.to(back - side)];
                    self.p.add(Shape::convex_polygon(tri, stroke.color, Stroke::NONE));
                }
                self.text(&label, s.text_at, size, s.text_angle, stroke.color, true);
            }
            Geom::Picture(p) => {
                let corners = [pt(0.0, 1.0), pt(1.0, 1.0), pt(1.0, 0.0), pt(0.0, 0.0)].map(|q| self.s.to(p.place.apply(q)));
                let front = p.back_side == self.s.rear;
                if let (Some(t), true) = (pictures.and_then(|c| c.get(self.p.ctx(), p)), front) {
                    let mut m = epaint::Mesh::with_texture(t.id());
                    let tint = if look == Look::Faint { Color32::from_white_alpha(110) } else { Color32::WHITE };
                    for (pos, uv) in corners.iter().zip([pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)]) {
                        m.vertices.push(epaint::Vertex { pos: *pos, uv, color: tint });
                    }
                    m.indices = vec![0, 1, 2, 0, 2, 3];
                    self.p.add(Shape::mesh(m));
                }
                if look != Look::Normal || !front {
                    self.p.add(Shape::closed_line(corners.to_vec(), Stroke::new(1.0, stroke.color)));
                }
            }
            Geom::Code(k) => {
                let ink = match look {
                    // Braille isn't printed, so it keeps the colour of its style.
                    Look::Normal if k.is_braille() => stroke.color,
                    Look::Normal if self.dark => Color32::from_gray(225),
                    Look::Normal => Color32::BLACK,
                    _ => stroke.color,
                };
                match k.marks() {
                    Ok(Marks::Bars(bars)) => {
                        // One mesh, so that no thin gaps show between bars that touch.
                        let mut m = epaint::Mesh::default();
                        for (i, b) in bars.iter().enumerate() {
                            b.iter().for_each(|p| m.colored_vertex(self.s.to(*p), ink));
                            let i = i as u32 * 4;
                            m.add_triangle(i, i + 1, i + 2);
                            m.add_triangle(i, i + 2, i + 3);
                        }
                        self.p.add(Shape::mesh(m));
                    }
                    Ok(Marks::Dots(dots, r)) => {
                        let r = (self.s.to(pt(r, 0.0)) - self.s.to(pt(0.0, 0.0))).length();
                        dots.iter().for_each(|p| _ = self.p.circle_filled(self.s.to(*p), r.max(0.6), ink));
                    }
                    Err(_) => self.outline(&k.corners(), theme::of(self.dark).bad),
                }
                if matches!(look, Look::Selected | Look::Hovered) {
                    self.outline(&k.corners(), stroke.color);
                }
            }
            Geom::Hatch { outline, angle_deg, spacing } => {
                // Far away the lines would run together, so show fewer.
                let step = spacing.max(self.s.mm(4.0));
                for c in tayya_io::hatch(outline, *angle_deg, step) {
                    self.curve(&c, Stroke::new(stroke.width * 0.8, stroke.color), &[]);
                }
            }
        }
    }

    pub fn frame(&self, b: BBox, color: Color32) {
        let r = Rect::from_two_pos(self.s.to(b.min), self.s.to(b.max)).expand(3.0);
        let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        self.p.extend(Shape::dashed_line(&c, Stroke::new(1.0, color), 3.0, 2.0));
    }

    /// A dashed line around something that may be turned.
    pub fn outline(&self, corners: &[P2], color: Color32) {
        let mid = corners.iter().fold(pos2(0.0, 0.0), |a, p| a + self.s.to(*p).to_vec2() / corners.len() as f32);
        // A little room, so that the line doesn't touch the bars.
        let mut c: Vec<_> = corners.iter().map(|p| self.s.to(*p)).map(|p| p + (p - mid).normalized() * 4.0).collect();
        c.extend(c.first().copied());
        self.p.extend(Shape::dashed_line(&c, Stroke::new(1.0, color), 3.0, 2.0));
    }

    /// `angle` in radians. The place is the left end of the base line, or its middle.
    pub fn text(&self, text: &str, at: P2, height: f64, angle: f64, color: Color32, centered: bool) {
        let px = (height * self.s.view.scale) as f32;
        if px < 2.5 || text.is_empty() {
            return;
        }
        let galley = crate::rtl::line(self.p, text, egui::FontId::proportional(px.min(400.0)), color);
        let turn = -angle as f32;
        let ascent = galley.rows.first().map_or(px, |r| r.pos.y + r.row.glyphs.first().map_or(px, |g| g.pos.y));
        let q = self.s.to(at);
        let half = if centered { galley.size().x / 2.0 } else { 0.0 };
        // Corner of the text block, turned around the place it stands on.
        let off = egui::vec2(-half, -ascent);
        let (s, c) = turn.sin_cos();
        let pos = pos2(q.x + off.x * c - off.y * s, q.y + off.x * s + off.y * c);
        if centered {
            // Dimensions stay readable on artwork.
            let c = |x: f32, y: f32| pos2(pos.x + x * c - y * s, pos.y + x * s + y * c);
            let (w, h) = (galley.size().x + 2.0, galley.size().y - 2.0);
            let back = if self.dark { Color32::from_black_alpha(170) } else { Color32::from_white_alpha(215) };
            self.p.add(Shape::convex_polygon(vec![c(-2.0, 1.0), c(w, 1.0), c(w, h), c(-2.0, h)], back, Stroke::NONE));
        }
        self.p.add(epaint::TextShape::new(pos, galley, color).with_angle(turn));
    }
}

/// Height of dimension text in millimetres, so that it stays readable at any zoom.
pub fn dim_size(s: &Screen, weight: f32) -> f64 {
    s.mm(11.5 * weight.max(0.5))
}

/// A text that the program wrote itself, such as Gripper beside a sheet, in the language of the
/// screen. Files keep it as it is.
pub fn translated(o: &Object) -> Object {
    let mut o = o.clone();
    if let Geom::Text { text, .. } = &mut o.geom {
        *text = crate::lang::tr(text.as_str());
    }
    o
}

/// A small picture of a drawing that fills the given area.
pub fn thumbnail(p: &Painter, rect: Rect, project: &Project, objects: &[Object], dark: bool) {
    crate::mirror::keep(p, rect, || small(p, rect, project, objects, dark));
}

fn small(p: &Painter, rect: Rect, project: &Project, objects: &[Object], dark: bool) {
    let shown = objects.iter().filter(|o| project.is_shown(o) && !matches!(o.geom, Geom::Dim(_)));
    let area = shown.clone().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    if area.is_empty() {
        return;
    }
    let b = Brush { p: &p.with_clip_rect(rect), s: Screen::fit(rect, area, 4.0), project, dark, weight: 0.75 };
    for o in shown {
        b.object(o, Look::Normal, None);
    }
}
