//! Collects what an importer reads and finishes it: scale, style, layer and notes.

use crate::guess::Look;
use crate::Imported;
use std::collections::BTreeMap;
use tayya_geom::{Curve, Xf, P2};
use tayya_model::style::*;
use tayya_model::{Geom, Layer, Object, StyleId};

/// Files with more objects than this are cut off, so that a broken one can't fill the memory.
const MAX_OBJECTS: usize = 2_000_000;

#[derive(Default)]
pub struct Sink {
    objects: Vec<(Object, bool)>,
    /// Filled shapes without an outline: only kept when the file has no lines at all.
    fills: Vec<(Object, bool)>,
    fill_count: usize,
    pub notes: Vec<String>,
    skipped: BTreeMap<String, usize>,
    broken: usize,
    pub full: bool,
}

impl Sink {
    /// Adds a line. Its style is worked out from the look.
    pub fn curve(&mut self, look: &Look, c: Curve) {
        let style = look.style();
        self.push(Object::curve(style.unwrap_or(PLOTTING), c), style.is_none());
    }
    pub fn styled(&mut self, style: StyleId, geom: Geom) {
        self.push(Object { geom, ..Object::curve(style, Curve::line(P2::default(), P2::default())) }, false);
    }
    /// Adds a filled shape that has no outline of its own.
    pub fn fill(&mut self, look: &Look, curves: &[Curve]) {
        self.fill_count += 1;
        let style = look.style();
        if self.fills.len() < MAX_OBJECTS / 4 {
            self.fills.extend(curves.iter().map(|c| (Object::curve(style.unwrap_or(PLOTTING), *c), style.is_none())));
        }
    }
    fn push(&mut self, o: Object, unknown: bool) {
        if self.objects.len() >= MAX_OBJECTS {
            self.full = true;
        } else {
            self.objects.push((o, unknown));
        }
    }
    /// Counts something that can't be imported.
    pub fn skip(&mut self, what: &str) {
        *self.skipped.entry(what.into()).or_default() += 1;
    }
    pub fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }

    /// `m` takes file coordinates to mm.
    pub fn finish(mut self, m: &Xf) -> Result<Imported, String> {
        if self.objects.is_empty() {
            self.objects = std::mem::take(&mut self.fills);
        } else if self.fill_count > 0 {
            self.note(format!("Skipped {} without an outline", count(self.fill_count, "filled shape")));
        }
        let cut_known = self.objects.iter().any(|(o, unknown)| !unknown && o.style == CUTTING);
        let lines_unknown = self.objects.iter().filter(|(o, u)| *u && o.as_curve().is_some()).count();
        if lines_unknown > 0 {
            let lines = count(lines_unknown, "line");
            self.note(if cut_known {
                format!("{lines} had no known layer or colour and became Plotting")
            } else {
                format!("Nothing in the file says what {lines} should be, so the style is Cutting")
            });
        }
        let mut out = Vec::with_capacity(self.objects.len());
        for (mut o, unknown) in std::mem::take(&mut self.objects) {
            if unknown && !cut_known && o.as_curve().is_some() {
                o.style = CUTTING;
            }
            o.layer = layer_of(&o);
            for mut t in o.transformed(m) {
                if let Geom::Curve(c) = &mut t.geom {
                    *c = crate::fit::round(*c);
                }
                if is_sound(&t) {
                    out.push(t)
                } else {
                    self.broken += 1
                }
            }
        }
        if self.full {
            self.note("The file is too big, so only the first part of it was imported");
        }
        if self.broken > 0 {
            self.note(format!("Left out {} with no length or with impossible numbers", count(self.broken, "object")));
        }
        for (what, n) in std::mem::take(&mut self.skipped) {
            self.note(format!("Skipped {}", count(n, &what)));
        }
        if out.is_empty() {
            let why = if self.notes.is_empty() { String::new() } else { format!(" ({})", self.notes.join(". ")) };
            return Err(format!("There are no lines to import in this file{why}"));
        }
        Ok(Imported { objects: out, notes: self.notes })
    }
}

fn layer_of(o: &Object) -> Layer {
    match (&o.geom, o.style) {
        (Geom::Picture(_), _) => Layer::Artwork,
        (_, DIMENSIONS) => Layer::Dimensions,
        (_, ANNOTATION) | (Geom::Text { .. }, _) => Layer::Annotation,
        (_, AXES | SHEET) => Layer::Auxiliary,
        _ => Layer::Structural,
    }
}

/// Real numbers, not endless, and something to see.
fn is_sound(o: &Object) -> bool {
    let b = o.bbox();
    let fine = [b.min.x, b.min.y, b.max.x, b.max.y].iter().all(|v| v.is_finite() && v.abs() < 1e7);
    fine && match &o.geom {
        Geom::Curve(c) => !c.is_empty(),
        Geom::Text { text, height, .. } => !text.trim().is_empty() && *height > 0.0,
        _ => true,
    }
}

/// "1 line", "3 lines".
pub fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}
