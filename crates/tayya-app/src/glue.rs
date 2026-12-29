//! Where glue goes: worked out from the folded box, then shown on the flat box and in 3D, and
//! written into a file for the machine that glues it.

use crate::doc::Doc;
use crate::paint2d::{Brush, Look};
use eframe::egui::Stroke;
use std::sync::Arc;
use tayya_fold::glue::{glued, Glued};
use tayya_fold::{mesh::Setup, sequence, Structure};
use tayya_geom::poly::Region;
use tayya_geom::{pt, BBox, Curve, P2};
use tayya_model::{style, DrawingId, Geom, Layer, Object};

impl Doc {
    /// Every glued place of a flat box, with room left at the edges.
    pub fn glue(&mut self, id: DrawingId) -> Arc<Vec<Glued>> {
        let gap = self.project.one_up(id).map_or(0.0, |o| o.glue_gap());
        if let Some((v, g)) = self.glued.get(&id) {
            if *v == self.version {
                return g.clone();
            }
        }
        let g = Arc::new(self.find_glue(id, gap));
        self.glued.insert(id, (self.version, g.clone()));
        g
    }

    /// The same up to a distance of its own from the edges.
    pub fn find_glue(&mut self, id: DrawingId, gap: f64) -> Vec<Glued> {
        let ev = self.eval(id);
        let marks = tayya_produce::glue_marks(&self.project, &ev.objects, &ev.panels);
        if marks.is_empty() {
            return vec![];
        }
        // The box may fold in a way of its own.
        if let Some(f) = self.project.model_of(id).and_then(|m| self.fold(m)) {
            let closed = sequence::state_at(&f.phases, f64::MAX);
            return glued(&f.structure, &f.setup, &closed, f.material.real_thickness, &marks, gap);
        }
        let t = self.project.one_up(id).map_or(0.4, |o| o.material.real_thickness);
        let mut s = Structure::build(&self.project, &ev.objects, t);
        s.describe(&ev);
        let phases = sequence::auto_phases(&s, &|_| String::new());
        glued(&s, &Setup::new(&s, None), &sequence::state_at(&phases, f64::MAX), t, &marks, gap)
    }
}

/// The outlines of the glue as lines on their own layer, each with a word on its side of the board.
pub fn lines(glue: &[Glued]) -> Vec<Object> {
    let mut out = Vec::new();
    for g in glue {
        for r in &g.on.shape {
            out.extend(rings(r).map(|c| Object { layer: Layer::Annotation, ..Object::curve(style::GLUE, c) }));
            out.push(label(r, if g.on.front { "Glue, printed side" } else { "Glue, inner side" }));
        }
    }
    out
}

fn rings(r: &Region) -> impl Iterator<Item = Curve> + '_ {
    std::iter::once(&r.outer).chain(&r.holes).flat_map(|ring| (0..ring.len()).map(|i| Curve::line(ring[i], ring[(i + 1) % ring.len()])))
}

/// Words along the longer side of an area, small enough to stay in it.
fn label(r: &Region, text: &str) -> Object {
    let b = BBox::of(r.outer.iter().copied());
    let (long, short) = (b.w().max(b.h()), b.w().min(b.h()));
    let height = (long / (text.len() as f64 * 0.75)).min(short * 0.45).min(3.5);
    let upright = b.h() > b.w();
    let half = text.len() as f64 * height * 0.27;
    let mid = b.center();
    let at = if upright { pt(mid.x + height * 0.4, mid.y - half) } else { pt(mid.x - half, mid.y - height * 0.4) };
    let geom = Geom::Text { at, height, angle: if upright { std::f64::consts::FRAC_PI_2 } else { 0.0 }, text: text.into() };
    Object { id: 0, style: style::GLUE, layer: Layer::Annotation, geom, fold: None, hidden: false }
}

/// On the flat box: hatched where the glue goes, and only an outline where it sticks to.
pub fn paint(brush: &Brush, glue: &[Glued]) {
    let color = brush.stroke(&Object::curve(style::GLUE, Curve::line(P2::default(), pt(1.0, 0.0))), Look::Normal).0.color;
    for g in glue {
        for r in &g.on.shape {
            let hatch = Geom::Hatch { outline: r.outer.clone(), angle_deg: 45.0, spacing: 1.5 };
            brush.object(&Object { id: 0, style: style::GLUE, layer: Layer::Annotation, geom: hatch, fold: None, hidden: false }, Look::Normal, None);
            rings(r).for_each(|c| brush.curve(&c, Stroke::new(1.4, color), &[]));
        }
        for r in g.to.iter().flat_map(|t| &t.shape) {
            rings(r).for_each(|c| brush.curve(&c, Stroke::new(1.0, color.gamma_multiply(0.7)), &[3.0, 3.0]));
        }
    }
}
