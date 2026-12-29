//! Pictures, text and codes painted onto the flat sheet, ready to be wrapped around the box.

use rayon::prelude::*;
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_model::{Geom, Layer, Marks, Object, Picture, Project};

/// One side of the sheet, with smaller copies for viewing from far away.
#[derive(Clone, Debug, Default)]
pub struct Texture {
    pub levels: Vec<Level>,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub w: usize,
    pub h: usize,
    /// Colour already multiplied by its opacity.
    pub px: Vec<[u8; 4]>,
}

#[derive(Clone, Debug, Default)]
pub struct Artwork {
    pub area: BBox,
    pub front: Option<Texture>,
    pub back: Option<Texture>,
}

/// Colours of a picture, spread out so reading them is quick.
pub fn decode(p: &Picture) -> Option<image::RgbaImage> {
    image::load_from_memory(&p.file).ok().map(|i| i.to_rgba8())
}

impl Artwork {
    /// `max_px` limits the longer side of the sheet picture.
    pub fn bake(project: &Project, objects: &[Object], area: BBox, max_px: usize) -> Artwork {
        let used = |back: bool| {
            objects.iter().any(|o| project.is_shown(o) && o.layer != Layer::Dimensions && matches!((&o.geom, back), (Geom::Picture(p), b) if p.back_side == b))
                || (!back && objects.iter().any(|o| project.is_shown(o) && matches!(o.geom, Geom::Code(_) | Geom::Text { .. })))
        };
        let side = |back: bool| used(back).then(|| paint(project, objects, area, max_px, back));
        Artwork { area, front: side(false), back: side(true) }
    }

    /// One sheet with the artwork of several boxes side by side, and how far each one moved. The
    /// first stays where it is. `boards` are the colours of a box, front and back, where it has a
    /// board of its own.
    pub fn joined(list: &[(&Artwork, Option<[[u8; 3]; 2]>)], max_px: usize) -> (Artwork, Vec<P2>) {
        const GAP: f64 = 5.0;
        let Some((first, others)) = list.split_first() else { return Default::default() };
        let (mut area, mut moves) = (first.0.area, vec![pt(0.0, 0.0)]);
        for (a, _) in others {
            let to = pt(area.max.x + GAP, first.0.area.min.y) - a.area.min;
            area = area.union(BBox { min: a.area.min + to, max: a.area.max + to });
            moves.push(to);
        }
        // As sharp as the sharpest one, if there is room for that.
        let sharp = |a: &Artwork| a.front.iter().chain(&a.back).map(|t| t.levels[0].w as f64 / a.area.w().max(1e-9)).fold(0.2, f64::max);
        let k = list.iter().map(|a| sharp(a.0)).fold(0.0, f64::max).min(max_px as f64 / area.w().max(area.h()).max(1e-6));
        let (w, h) = (((area.w() * k).ceil() as usize).max(1), ((area.h() * k).ceil() as usize).max(1));
        let side = |back: bool| {
            let of = |a: &'_ Artwork| if back { a.back.is_some() } else { a.front.is_some() };
            if !list.iter().any(|(a, b)| of(a) || b.is_some()) {
                return None;
            }
            let mut px = vec![[0u8; 4]; w * h];
            px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let py = area.max.y - (y as f64 + 0.5) / k;
                for ((a, board), to) in list.iter().zip(&moves) {
                    let own = BBox { min: a.area.min + *to, max: a.area.max + *to };
                    // A little over the edge, so that nothing shines through there.
                    if py < own.min.y - 1.0 || py > own.max.y + 1.0 {
                        continue;
                    }
                    let col = |v: f64| (((v - area.min.x) * k).max(0.0) as usize).min(w);
                    let tex = if back { a.back.as_ref() } else { a.front.as_ref() };
                    for (x, dst) in row.iter_mut().enumerate().take(col(own.max.x + 1.0)).skip(col(own.min.x - 1.0)) {
                        if let Some(b) = board {
                            let c = b[usize::from(back)];
                            *dst = [c[0], c[1], c[2], 255];
                        }
                        if let Some(t) = tex {
                            over(dst, a.sample(t, pt(area.min.x + (x as f64 + 0.5) / k, py) - *to, 1.0 / k));
                        }
                    }
                }
            });
            Some(shrink(Level { w, h, px }))
        };
        (Artwork { area, front: side(false), back: side(true) }, moves)
    }

    /// A copy with marks on the printed side: areas, or lines when `lines` is set.
    pub fn marked(&self, places: &[Vec<P2>], lines: bool, color: [u8; 3]) -> Artwork {
        let Some(first) = self.front.as_ref().and_then(|t| t.levels.first()) else { return self.clone() };
        let (w, h, mut px) = (first.w, first.h, first.px.clone());
        let k = w as f64 / self.area.w().max(1e-9);
        // Wide enough to be seen from a distance.
        let edge = self.area.w().max(self.area.h()) / 260.0;
        let c = color.map(|v| f32::from(v) / 255.0);
        for q in places {
            let size = BBox::of(q.iter().copied());
            // Small places keep a thin edge, so that what is in them can still be read.
            let edge = if lines { edge * 1.6 } else { (edge * 0.7).min(size.w().min(size.h()) * 0.12) };
            let b = size.grow(edge * 2.0);
            let x = |v: f64| (((v - self.area.min.x) * k).max(0.0) as usize).min(w);
            let y = |v: f64| (((self.area.max.y - v) * k).max(0.0) as usize).min(h);
            let sides: Vec<Curve> = (0..q.len() - usize::from(lines)).map(|i| Curve::line(q[i], q[(i + 1) % q.len()])).collect();
            for row in y(b.max.y)..y(b.min.y) {
                for col in x(b.min.x)..x(b.max.x) {
                    let p = pt(self.area.min.x + (col as f64 + 0.5) / k, self.area.max.y - (row as f64 + 0.5) / k);
                    let near = sides.iter().map(|s| s.nearest(p).1).fold(f64::INFINITY, f64::min);
                    let a = if near < edge {
                        1.0
                    } else if !lines && tayya_geom::poly::contains(q, p) {
                        0.3
                    } else {
                        continue;
                    };
                    over(&mut px[row * w + col], [c[0] * a, c[1] * a, c[2] * a, a]);
                }
            }
        }
        Artwork { front: Some(shrink(Level { w, h, px })), ..self.clone() }
    }

    /// Colour and opacity at a place on the sheet. `spread` is the size of one screen pixel in mm.
    pub fn sample(&self, tex: &Texture, p: P2, spread: f64) -> [f32; 4] {
        let l0 = &tex.levels[0];
        let k = l0.w as f64 / self.area.w().max(1e-9);
        let lod = (spread * k).max(1.0).log2().floor() as usize;
        let l = &tex.levels[lod.min(tex.levels.len() - 1)];
        let u = (p.x - self.area.min.x) / self.area.w() * l.w as f64 - 0.5;
        let v = (self.area.max.y - p.y) / self.area.h() * l.h as f64 - 0.5;
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = ((u - x0) as f32, (v - y0) as f32);
        let get = |x: f64, y: f64| {
            let x = (x.max(0.0) as usize).min(l.w - 1);
            let y = (y.max(0.0) as usize).min(l.h - 1);
            l.px[y * l.w + x]
        };
        let (a, b, c, d) = (get(x0, y0), get(x0 + 1.0, y0), get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0));
        std::array::from_fn(|i| {
            let top = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
            let low = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
            (top * (1.0 - fy) + low * fy) / 255.0
        })
    }
}

/// A black bar of a code. It can be turned.
fn bar(px: &mut [[u8; 4]], w: usize, h: usize, q: &[P2; 4]) {
    let area = BBox::of(*q);
    let (x0, x1) = (area.min.x.round().max(0.0) as usize, (area.max.x.round().max(0.0) as usize).min(w));
    let (y0, y1) = (area.min.y.round().max(0.0) as usize, (area.max.y.round().max(0.0) as usize).min(h));
    for y in y0..y1 {
        for x in x0..x1 {
            if tayya_geom::poly::contains(q, pt(x as f64 + 0.5, y as f64 + 0.5)) {
                px[y * w + x] = [20, 20, 20, 255];
            }
        }
    }
}

/// A raised dot of braille: light from the upper left, and a shadow on the other side.
fn dot(px: &mut [[u8; 4]], w: usize, h: usize, at: P2, r: f64) {
    let r = r.max(0.8);
    let (x0, x1) = ((at.x - r).max(0.0) as usize, ((at.x + r).ceil().max(0.0) as usize).min(w));
    let (y0, y1) = ((at.y - r).max(0.0) as usize, ((at.y + r).ceil().max(0.0) as usize).min(h));
    for y in y0..y1 {
        for x in x0..x1 {
            let d = (pt(x as f64 + 0.5, y as f64 + 0.5) - at) * (1.0 / r);
            if d.dot(d) <= 1.0 {
                // From -1 on the lit side to 1 on the dark side.
                let dark = (d.x + d.y) / std::f64::consts::SQRT_2;
                let (shade, much) = if dark > -0.2 { (0.0, 0.18 + 0.4 * dark.max(0.0)) } else { (255.0, -0.7 * dark) };
                blend(&mut px[y * w + x], shade, much);
            }
        }
    }
}

/// Lays black (0) or white (255) over a pixel. `much` goes from 0 to 1.
fn blend(p: &mut [u8; 4], shade: f64, much: f64) {
    let below = f64::from(p[3]) / 255.0 * (1.0 - much);
    let all = much + below;
    for c in &mut p[..3] {
        *c = ((shade * much + f64::from(*c) * below) / all.max(1e-6)).round() as u8;
    }
    p[3] = (all * 255.0).round() as u8;
}

fn paint(project: &Project, objects: &[Object], area: BBox, max_px: usize, back: bool) -> Texture {
    let k = max_px as f64 / area.w().max(area.h()).max(1e-6);
    let (w, h) = (((area.w() * k).ceil() as usize).max(1), ((area.h() * k).ceil() as usize).max(1));
    let mut px = vec![[0u8; 4]; w * h];
    // From drawing to picture pixels: y goes down there.
    let to_px = Xf { a: k, b: 0.0, c: 0.0, d: -k, e: -area.min.x * k, f: area.max.y * k };
    for o in objects.iter().filter(|o| project.is_shown(o)) {
        match &o.geom {
            Geom::Picture(p) if p.back_side == back => {
                if let Some(img) = decode(p) {
                    place_picture(&mut px, w, h, &img, &p.place.then(to_px));
                }
            }
            Geom::Code(c) if !back => match c.marks() {
                Ok(Marks::Bars(bars)) => bars.iter().for_each(|b| bar(&mut px, w, h, &b.map(|p| to_px.apply(p)))),
                Ok(Marks::Dots(dots, r)) => dots.iter().for_each(|p| dot(&mut px, w, h, to_px.apply(*p), r * k)),
                Err(_) => {}
            },
            Geom::Text { at, height, angle, text } if !back => {
                let c = project.style(o.style).color;
                draw_text(&mut px, w, h, text, to_px.apply(*at), height * k, *angle, c);
            }
            _ => {}
        }
    }
    shrink(Level { w, h, px })
}

/// Adds the smaller copies.
fn shrink(first: Level) -> Texture {
    let mut levels = vec![first];
    while let Some(l) = levels.last().filter(|l| l.w > 2 && l.h > 2) {
        let (nw, nh) = (l.w / 2, l.h / 2);
        let px = (0..nw * nh)
            .map(|i| {
                let (x, y) = (i % nw * 2, i / nw * 2);
                let q = [l.px[y * l.w + x], l.px[y * l.w + x + 1], l.px[(y + 1) * l.w + x], l.px[(y + 1) * l.w + x + 1]];
                std::array::from_fn(|c| (q.iter().map(|p| u32::from(p[c])).sum::<u32>() / 4) as u8)
            })
            .collect();
        levels.push(Level { w: nw, h: nh, px });
    }
    Texture { levels }
}

fn over(dst: &mut [u8; 4], src: [f32; 4]) {
    for i in 0..4 {
        dst[i] = (src[i] * 255.0 + f32::from(dst[i]) * (1.0 - src[3])).round().clamp(0.0, 255.0) as u8;
    }
}

fn place_picture(px: &mut [[u8; 4]], w: usize, h: usize, img: &image::RgbaImage, place: &Xf) {
    let inv = place.inverse();
    let b = BBox::of([pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|p| place.apply(p)));
    let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
    // How many picture pixels fall into one sheet pixel. Average that many.
    let step = (inv.apply_vec(pt(1.0, 0.0)).x.hypot(inv.apply_vec(pt(1.0, 0.0)).y) * iw).max(1.0);
    let n = (step.ceil() as usize).clamp(1, 6);
    px.par_chunks_mut(w).enumerate().take(h).for_each(|(y, row)| {
        if (y as f64) < b.min.y - 1.0 || y as f64 > b.max.y + 1.0 {
            return;
        }
        for (x, dst) in row.iter_mut().enumerate() {
            if (x as f64) < b.min.x - 1.0 || x as f64 > b.max.x + 1.0 {
                continue;
            }
            let mut sum = [0f32; 4];
            for sy in 0..n {
                for sx in 0..n {
                    let q = inv.apply(pt(x as f64 + (sx as f64 + 0.5) / n as f64, y as f64 + (sy as f64 + 0.5) / n as f64));
                    if !(0.0..1.0).contains(&q.x) || !(0.0..1.0).contains(&q.y) {
                        continue;
                    }
                    let c = img.get_pixel((q.x * iw) as u32, (((1.0 - q.y) * ih) as u32).min(img.height() - 1)).0;
                    let a = f32::from(c[3]) / 255.0;
                    for i in 0..3 {
                        sum[i] += f32::from(c[i]) / 255.0 * a;
                    }
                    sum[3] += a;
                }
            }
            if sum[3] > 0.0 {
                over(dst, sum.map(|v| v / (n * n) as f32));
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_text(px: &mut [[u8; 4]], w: usize, h: usize, text: &str, at: P2, size: f64, angle: f64, color: [u8; 3]) {
    // Paint it straight and big, then turn it into place.
    let (cover, tw, th) = tayya_text::paint(text, size);
    let base = size * 1.2;
    let m = Xf::translate(pt(0.0, -base)).then(Xf::rotate(-angle)).then(Xf::translate(at));
    let inv = m.inverse();
    let b = BBox::of([pt(0.0, 0.0), pt(tw as f64, 0.0), pt(tw as f64, th as f64), pt(0.0, th as f64)].map(|p| m.apply(p)));
    for y in b.min.y.max(0.0) as usize..(b.max.y.max(0.0) as usize + 1).min(h) {
        for x in b.min.x.max(0.0) as usize..(b.max.x.max(0.0) as usize + 1).min(w) {
            let q = inv.apply(pt(x as f64 + 0.5, y as f64 + 0.5));
            if q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < tw && (q.y as usize) < th {
                let a = cover[q.y as usize * tw + q.x as usize];
                if a > 0.0 {
                    let c = color.map(|v| f32::from(v) / 255.0 * a);
                    over(&mut px[y * w + x], [c[0], c[1], c[2], a]);
                }
            }
        }
    }
}
