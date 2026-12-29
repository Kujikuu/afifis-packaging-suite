use crate::artwork::Artwork;
use crate::math::{v3, V3};
use crate::mesh::{Mesh, Surface, Tri, Wire};
use rayon::prelude::*;
use tayya_geom::{pt, P2};
use tayya_model::{Camera, Shading};

/// The camera worked out for one picture size.
#[derive(Clone, Copy, Debug)]
pub struct View {
    right: V3,
    up: V3,
    ahead: V3,
    center: V3,
    /// Distance from the eye to the centre.
    dist: f64,
    /// Pixels for one millimetre at the centre.
    scale: f64,
    mid: P2,
    yaw: f64,
}

impl View {
    pub fn new(cam: &Camera, center: V3, radius: f64, w: f64, h: f64) -> View {
        let (y, p) = (cam.yaw.to_radians(), cam.pitch.clamp(-89.9, 89.9).to_radians());
        let ahead = v3(-p.cos() * y.sin(), p.cos() * y.cos(), -p.sin());
        let right = v3(y.cos(), y.sin(), 0.0);
        let up = right.cross(ahead);
        let radius = radius.max(1.0);
        View {
            right,
            up,
            ahead,
            center,
            dist: radius * if cam.perspective { 5.0 } else { 2000.0 },
            scale: cam.zoom * 0.42 * w.min(h) / radius,
            mid: pt(w / 2.0 + cam.pan[0] * w, h / 2.0 + cam.pan[1] * h),
            yaw: y,
        }
    }
    /// Screen place, and nearness: bigger is closer to the eye.
    pub fn project(&self, p: V3) -> (P2, f64) {
        let d = p - self.center;
        let k = self.dist / (self.dist + d.dot(self.ahead)).max(self.dist * 0.05);
        (pt(self.mid.x + d.dot(self.right) * self.scale * k, self.mid.y - d.dot(self.up) * self.scale * k), k)
    }
    /// Eye ray through a pixel: start and direction.
    pub fn ray(&self, q: P2) -> (V3, V3) {
        let eye = self.center - self.ahead * self.dist;
        let dir = self.ahead * self.dist + self.right * ((q.x - self.mid.x) / self.scale) + self.up * ((self.mid.y - q.y) / self.scale);
        (eye, dir.unit())
    }
    /// Size of a pixel at a place, in mm.
    pub fn mm_per_pixel(&self, p: V3) -> f64 {
        let k = self.dist / (self.dist + (p - self.center).dot(self.ahead)).max(self.dist * 0.05);
        1.0 / (self.scale * k).max(1e-9)
    }
    pub fn eye(&self) -> V3 {
        self.center - self.ahead * self.dist
    }
    /// The camera as a 3D PDF wants it: the directions to the left, up and ahead, then the place of the eye.
    /// With it come the distance to the middle and how wide it sees, in degrees.
    pub fn for_pdf(&self, smaller_side: f64) -> ([f64; 12], f64, f64) {
        let rows = [self.right * -1.0, self.up, self.ahead, self.eye()].map(|v| [v.x, v.y, v.z]);
        let half = smaller_side / 2.0 / self.scale;
        (std::array::from_fn(|i| rows[i / 3][i % 3]), self.dist, 2.0 * (half / self.dist).atan().to_degrees())
    }
    fn zoomed(&self, s: f64) -> View {
        View { scale: self.scale * s, mid: self.mid * s, ..*self }
    }
}

pub struct Scene<'a> {
    pub mesh: &'a Mesh,
    pub view: View,
    pub shading: Shading,
    pub artwork: Option<&'a Artwork>,
    pub front: [u8; 3],
    pub back: [u8; 3],
    /// Waves in the cut edge of corrugated board: length of one wave in mm.
    pub flute: Option<f64>,
    /// `None` leaves the background see-through.
    pub background: Option<[u8; 3]>,
    pub floor: bool,
    /// Panel drawn in the highlight colour.
    pub highlight: Option<usize>,
    /// 1 is quick, 2 gives smooth edges.
    pub quality: usize,
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

const HIGHLIGHT: [f32; 3] = [0.36, 0.62, 0.98];

struct Raster<'a> {
    tri: &'a Tri,
    p: [P2; 3],
    k: [f64; 3],
    inv_area: f64,
    y0: usize,
    y1: usize,
}

pub fn render(s: &Scene, w: usize, h: usize) -> Frame {
    let q = s.quality.max(1);
    let (bw, bh) = (w * q, h * q);
    let view = s.view.zoomed(q as f64);
    let list: Vec<Raster> = s
        .mesh
        .tris
        .iter()
        .filter_map(|t| {
            let v = t.p.map(|p| view.project(p));
            let p = v.map(|v| v.0);
            let area = (p[1] - p[0]).cross(p[2] - p[0]);
            let (lo, hi) = (p.iter().map(|p| p.y).fold(f64::MAX, f64::min), p.iter().map(|p| p.y).fold(f64::MIN, f64::max));
            (area.abs() > 1e-9 && hi >= 0.0 && lo < bh as f64).then(|| Raster {
                tri: t,
                p,
                k: v.map(|v| v.1),
                inv_area: 1.0 / area,
                y0: lo.max(0.0) as usize,
                y1: (hi.ceil().max(0.0) as usize).min(bh - 1),
            })
        })
        .collect();
    let light = Light::new(s.mesh, view.yaw);
    let bg = s.background.map(|c| c.map(|v| f32::from(v) / 255.0));
    let clear = bg.map_or([0.0; 4], |c| [c[0], c[1], c[2], 1.0]);
    let mut color = vec![clear; bw * bh];
    let mut depth = vec![0f32; bw * bh];
    // Panel seen in each pixel.
    let mut seen = vec![u32::MAX; bw * bh];
    let band = (bh / (rayon::current_num_threads() * 4)).max(8);
    let solid = matches!(s.shading, Shading::Solid | Shading::SolidWired);

    let mut order: Vec<usize> = (0..list.len()).collect();
    if s.shading == Shading::Transparent {
        // Far ones first, so near ones are laid over them.
        order.sort_by(|&a, &b| list[a].k.iter().sum::<f64>().total_cmp(&list[b].k.iter().sum::<f64>()));
    }
    color.par_chunks_mut(bw * band).zip(depth.par_chunks_mut(bw * band)).zip(seen.par_chunks_mut(bw * band)).enumerate().for_each(|(n, ((col, dep), see))| {
        let top = n * band;
        let rows = col.len() / bw;
        let mut who = vec![u32::MAX; col.len()];
        if s.floor && solid {
            for y in 0..rows {
                for x in 0..bw {
                    let a = light.floor_shade(&view, pt(x as f64 + 0.5, (top + y) as f64 + 0.5));
                    if a > 0.003 {
                        let c = &mut col[y * bw + x];
                        for i in 0..3 {
                            c[i] = c[i] * (1.0 - a) + 0.08 * a;
                        }
                        c[3] = c[3] + (1.0 - c[3]) * a;
                    }
                }
            }
        }
        if s.shading != Shading::Wireframe {
            // Products stay solid when the board is see-through, so they come first.
            let (goods, board): (Vec<usize>, Vec<usize>) = order.iter().partition(|&&i| list[i].tri.surface == Surface::Goods);
            for &i in goods.iter().chain(&board) {
                let t = &list[i];
                if t.y1 < top || t.y0 >= top + rows {
                    continue;
                }
                if !solid && t.tri.surface == Surface::Goods {
                    each_pixel(t, bw, top, rows, |at, w, k| {
                        if k > dep[at] {
                            dep[at] = k;
                            let c = shade(s, t, w, &light, &view, false);
                            col[at] = [c[0], c[1], c[2], 1.0];
                        }
                    });
                    continue;
                }
                each_pixel(t, bw, top, rows, |at, w, k| {
                    if solid {
                        if k > dep[at] {
                            dep[at] = k;
                            who[at] = i as u32;
                        }
                    } else if k > dep[at] {
                        let c = shade(s, t, w, &light, &view, false);
                        let a = if s.mesh.goods.is_empty() { 0.42 } else { 0.24 };
                        for j in 0..3 {
                            col[at][j] = col[at][j] * (1.0 - a) + c[j] * a;
                        }
                        col[at][3] = col[at][3] + (1.0 - col[at][3]) * a;
                    }
                });
            }
        }
        if solid {
            for (at, &i) in who.iter().enumerate() {
                if i != u32::MAX {
                    let t = &list[i as usize];
                    see[at] = t.tri.panel as u32;
                    let q = pt((at % bw) as f64 + 0.5, (top + at / bw) as f64 + 0.5);
                    let w = weights(t, q);
                    let c = shade(s, t, w, &light, &view, true);
                    col[at] = [c[0], c[1], c[2], 1.0];
                }
            }
        }
    });
    if s.shading != Shading::Solid {
        let hidden_too = s.shading != Shading::SolidWired;
        for l in &s.mesh.wires {
            let strength = if hidden_too {
                0.75
            } else if l.fold {
                0.28
            } else {
                0.5
            };
            wire(&mut color, (&depth, &seen), bw, bh, &view, l, q, strength, !hidden_too);
        }
    }
    // Average the fine picture down.
    let mut rgba = vec![0u8; w * h * 4];
    rgba.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let mut sum = [0f32; 4];
            for sy in 0..q {
                for sx in 0..q {
                    let c = color[(y * q + sy) * bw + x * q + sx];
                    for i in 0..3 {
                        sum[i] += c[i] * c[3];
                    }
                    sum[3] += c[3];
                }
            }
            let a = sum[3].max(1e-6);
            for i in 0..3 {
                row[x * 4 + i] = (sum[i] / a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            row[x * 4 + 3] = (sum[3] / (q * q) as f32 * 255.0).round() as u8;
        }
    });
    Frame { w, h, rgba }
}

fn weights(t: &Raster, q: P2) -> [f64; 3] {
    let a = (t.p[1] - q).cross(t.p[2] - q) * t.inv_area;
    let b = (t.p[2] - q).cross(t.p[0] - q) * t.inv_area;
    [a, b, 1.0 - a - b]
}

fn each_pixel(t: &Raster, bw: usize, top: usize, rows: usize, mut f: impl FnMut(usize, [f64; 3], f32)) {
    for y in t.y0.max(top)..=t.y1.min(top + rows - 1) {
        let cy = y as f64 + 0.5;
        // Where this row enters and leaves the triangle.
        let (mut x0, mut x1) = (f64::MAX, f64::MIN);
        for i in 0..3 {
            let (a, b) = (t.p[i], t.p[(i + 1) % 3]);
            if (a.y <= cy) != (b.y <= cy) {
                let x = a.x + (b.x - a.x) * (cy - a.y) / (b.y - a.y);
                x0 = x0.min(x);
                x1 = x1.max(x);
            }
        }
        if x0 > x1 {
            continue;
        }
        let from = (x0 - 0.5).ceil().max(0.0) as usize;
        let to = (x1 - 0.5).ceil().max(0.0) as usize;
        for x in from..to.min(bw) {
            let w = weights(t, pt(x as f64 + 0.5, cy));
            let k = w[0] * t.k[0] + w[1] * t.k[1] + w[2] * t.k[2];
            f((y - top) * bw + x, w, k as f32);
        }
    }
}

fn shade(s: &Scene, t: &Raster, w: [f64; 3], light: &Light, view: &View, shadows: bool) -> [f32; 3] {
    // Undo the perspective before mixing the corners.
    let k = [w[0] * t.k[0], w[1] * t.k[1], w[2] * t.k[2]];
    let sum = k[0] + k[1] + k[2];
    let k = k.map(|v| v / sum);
    let tri = t.tri;
    let pos = tri.p[0] * k[0] + tri.p[1] * k[1] + tri.p[2] * k[2];
    let mut n = (tri.n[0] * k[0] + tri.n[1] * k[1] + tri.n[2] * k[2]).unit();
    if n.dot(pos - view.eye()) > 0.0 {
        n = -n;
    }
    let uv = tri.uv[0] * k[0] + tri.uv[1] * k[1] + tri.uv[2] * k[2];
    let look = Look { front: s.front, back: s.back, flute: s.flute, artwork: s.artwork, goods: &s.mesh.goods, panels: s.mesh.places.len() };
    let mut c = look.color(tri, uv, 1.0 / (view.scale * sum).max(1e-6));
    if s.highlight == Some(tri.panel) && tri.surface != Surface::Edge {
        for i in 0..3 {
            c[i] = c[i] * 0.55 + HIGHLIGHT[i] * 0.45;
        }
    }
    let direct = n.dot(light.dir).max(0.0) as f32;
    let lit = if shadows && direct > 0.0 { light.lit(pos + n * 0.6) } else { 1.0 };
    let sky = 0.5 + 0.5 * n.z as f32;
    let fill = n.dot(light.fill).max(0.0) as f32;
    let power = 0.65 + 0.10 * sky + 0.12 * fill + 0.27 * direct * lit;
    c.map(|v| (v * power).min(1.0))
}

/// What the board and the products look like before any light falls on them.
pub(crate) struct Look<'a> {
    pub front: [u8; 3],
    pub back: [u8; 3],
    pub flute: Option<f64>,
    pub artwork: Option<&'a Artwork>,
    pub goods: &'a [[u8; 3]],
    /// Products have the panel numbers after this.
    pub panels: usize,
}

impl Look<'_> {
    /// Colour at a place on a triangle. `spread` is how many mm one pixel covers there.
    pub fn color(&self, tri: &Tri, uv: P2, spread: f64) -> [f32; 3] {
        let (c, ink) = (self.board(tri, uv, spread), self.ink(tri, uv, spread));
        std::array::from_fn(|i| c[i] * (1.0 - ink[3]) + ink[i])
    }

    /// The board or the product, without artwork.
    pub fn board(&self, tri: &Tri, uv: P2, spread: f64) -> [f32; 3] {
        let rgb = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        match tri.surface {
            Surface::Front => rgb(self.front),
            Surface::Back => rgb(self.back),
            Surface::Goods => self.goods.get(tri.panel - self.panels).map_or([0.8; 3], |c| rgb(*c)),
            Surface::Edge => {
                let base = rgb(self.back).map(|v| v * 0.93);
                match self.flute {
                    // Dark gaps between the waves of the middle layer.
                    Some(len) if spread < 0.83 => {
                        let wave = (uv.x / len * std::f64::consts::TAU).sin() * 0.5 + 0.5;
                        let depth = tri.uv.iter().map(|p| p.y).fold(0.0, f64::max).max(1e-6);
                        let v = uv.y / depth;
                        let gap = if v < 0.12 || v > 0.88 { 0.0 } else { (1.0 - ((v - wave).abs() * 3.2).min(1.0)) * -1.0 + 1.0 };
                        base.map(|b| b * (1.0 - 0.42 * gap as f32))
                    }
                    _ => base,
                }
            }
        }
    }

    /// The artwork at that place, and how much of the board it covers.
    pub fn ink(&self, tri: &Tri, uv: P2, spread: f64) -> [f32; 4] {
        let Some(art) = self.artwork else { return [0.0; 4] };
        let tex = match tri.surface {
            Surface::Front => art.front.as_ref(),
            Surface::Back => art.back.as_ref(),
            Surface::Edge | Surface::Goods => None,
        };
        tex.map_or([0.0; 4], |t| art.sample(t, uv, spread))
    }
}

/// One main lamp with shadows, one weak lamp from the other side, and a soft shadow on the floor.
struct Light {
    dir: V3,
    fill: V3,
    u: V3,
    v: V3,
    origin: V3,
    cell: f64,
    n: usize,
    near: Vec<f32>,
    floor_z: f64,
    floor_min: P2,
    floor_cell: f64,
    floor: Vec<f32>,
}

const FLOOR_N: usize = 160;

impl Light {
    fn new(m: &Mesh, yaw: f64) -> Light {
        let turn = |v: V3| v3(v.x * yaw.cos() - v.y * yaw.sin(), v.x * yaw.sin() + v.y * yaw.cos(), v.z);
        let dir = turn(v3(-0.45, -0.62, 0.95)).unit();
        let fill = turn(v3(0.9, -0.5, 0.25)).unit();
        let u = v3(0.0, 0.0, 1.0).cross(dir).unit();
        let v = dir.cross(u);
        let c = (m.min + m.max) * 0.5;
        let r = (m.max - m.min).len() * 0.5 + 1.0;
        let n = 1024;
        let cell = 2.0 * r / n as f64;
        let mut near = vec![f32::MIN; n * n];
        let origin = c - u * r - v * r;
        let size = (m.max - m.min).len();
        let floor_min = pt(c.x - size * 0.75, c.y - size * 0.75);
        let floor_cell = size * 1.5 / FLOOR_N as f64;
        let mut floor = vec![0f32; FLOOR_N * FLOOR_N];
        for t in &m.tris {
            let q = t.p.map(|p| p - origin);
            let p = q.map(|q| pt(q.dot(u) / cell, q.dot(v) / cell));
            splat(&p, n, |i, w| {
                let d = (q[0].dot(dir) * w[0] + q[1].dot(dir) * w[1] + q[2].dot(dir) * w[2]) as f32;
                near[i] = near[i].max(d);
            });
            if t.surface != Surface::Edge {
                let f = t.p.map(|p| pt((p.x - floor_min.x) / floor_cell, (p.y - floor_min.y) / floor_cell));
                splat(&f, FLOOR_N, |i, w| {
                    let z = t.p[0].z * w[0] + t.p[1].z * w[1] + t.p[2].z * w[2] - m.min.z;
                    floor[i] = floor[i].max((1.0 - z / (size * 0.35)).clamp(0.12, 1.0) as f32);
                });
            }
        }
        // Three passes of a box blur look like a soft lamp.
        for _ in 0..3 {
            blur(&mut floor, FLOOR_N, 5);
        }
        Light { dir, fill, u, v, origin, cell, n, near, floor_z: m.min.z, floor_min, floor_cell, floor }
    }
    fn lit(&self, p: V3) -> f32 {
        let q = p - self.origin;
        let (x, y, d) = (q.dot(self.u) / self.cell - 0.5, q.dot(self.v) / self.cell - 0.5, q.dot(self.dir) as f32);
        let mut sum = 0.0;
        let bias = 0.4 + self.cell as f32 * 1.6;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (i, j) = ((x + f64::from(dx) * 1.3).round(), (y + f64::from(dy) * 1.3).round());
                if i < 0.0 || j < 0.0 || i >= self.n as f64 || j >= self.n as f64 || self.near[j as usize * self.n + i as usize] <= d + bias {
                    sum += 1.0;
                }
            }
        }
        sum / 9.0
    }
    fn floor_shade(&self, view: &View, q: P2) -> f32 {
        let (o, d) = view.ray(q);
        if d.z >= -1e-6 {
            return 0.0;
        }
        let t = (self.floor_z - o.z) / d.z;
        let p = o + d * t;
        let (x, y) = ((p.x - self.floor_min.x) / self.floor_cell - 0.5, (p.y - self.floor_min.y) / self.floor_cell - 0.5);
        if x < 0.0 || y < 0.0 || x >= (FLOOR_N - 1) as f64 || y >= (FLOOR_N - 1) as f64 {
            return 0.0;
        }
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let g = |a: usize, b: usize| self.floor[b * FLOOR_N + a];
        let v = (g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy;
        v * 0.38
    }
}

fn splat(p: &[P2; 3], n: usize, mut f: impl FnMut(usize, [f64; 3])) {
    let area = (p[1] - p[0]).cross(p[2] - p[0]);
    if area.abs() < 1e-12 {
        return;
    }
    let lo = p.iter().map(|q| q.y).fold(f64::MAX, f64::min).max(0.0) as usize;
    let hi = (p.iter().map(|q| q.y).fold(f64::MIN, f64::max).max(0.0) as usize).min(n - 1);
    for y in lo..=hi {
        let cy = y as f64 + 0.5;
        let (mut x0, mut x1) = (f64::MAX, f64::MIN);
        for i in 0..3 {
            let (a, b) = (p[i], p[(i + 1) % 3]);
            if (a.y <= cy) != (b.y <= cy) {
                let x = a.x + (b.x - a.x) * (cy - a.y) / (b.y - a.y);
                x0 = x0.min(x);
                x1 = x1.max(x);
            }
        }
        if x0 > x1 {
            continue;
        }
        for x in (x0 - 0.5).ceil().max(0.0) as usize..((x1 - 0.5).ceil().max(0.0) as usize).min(n) {
            let q = pt(x as f64 + 0.5, cy);
            let a = (p[1] - q).cross(p[2] - q) / area;
            let b = (p[2] - q).cross(p[0] - q) / area;
            f(y * n + x, [a, b, 1.0 - a - b]);
        }
    }
}

fn blur(v: &mut Vec<f32>, n: usize, r: usize) {
    for vertical in [false, true] {
        let src = v.clone();
        for a in 0..n {
            for b in 0..n {
                let (lo, hi) = (b.saturating_sub(r), (b + r).min(n - 1));
                let sum: f32 = (lo..=hi).map(|k| if vertical { src[k * n + a] } else { src[a * n + k] }).sum();
                v[if vertical { b * n + a } else { a * n + b }] = sum / (2 * r + 1) as f32;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn wire(color: &mut [[f32; 4]], (depth, seen): (&[f32], &[u32]), w: usize, h: usize, view: &View, l: &Wire, thick: usize, strength: f32, test: bool) {
    let ((pa, ka), (pb, kb)) = (view.project(l.a), view.project(l.b));
    let own = l.on.map(|p| p as u32);
    let steps = (pa.dist(pb).ceil() as usize).clamp(1, 20_000);
    let mut last = usize::MAX;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let p = pa.lerp(pb, t);
        let k = (ka + (kb - ka) * t) as f32;
        if p.x < 0.0 || p.y < 0.0 {
            continue;
        }
        for dy in 0..thick {
            for dx in 0..thick {
                let (x, y) = (p.x as usize + dx, p.y as usize + dy);
                if x >= w || y >= h {
                    continue;
                }
                let at = y * w + x;
                // The panel's own surface may round to just in front of its border.
                let hidden = test && depth[at] > k && !own.contains(&seen[at]);
                if at == last || hidden {
                    continue;
                }
                last = at;
                let c = &mut color[at];
                for v in c.iter_mut().take(3) {
                    *v = *v * (1.0 - strength) + 0.13 * strength;
                }
                c[3] = c[3].max(strength);
            }
        }
    }
}

/// Panel under a pixel, and the point on it.
pub fn pick(mesh: &Mesh, view: &View, q: P2) -> Option<(usize, V3, P2)> {
    let (o, d) = view.ray(q);
    let mut best: Option<(f64, usize, V3, P2)> = None;
    for t in mesh.tris.iter().filter(|t| t.surface != Surface::Edge) {
        let (e1, e2) = (t.p[1] - t.p[0], t.p[2] - t.p[0]);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = o - t.p[0];
        let u = s.dot(h) / det;
        let k = s.cross(e1);
        let v = d.dot(k) / det;
        let far = e2.dot(k) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0 && best.is_none_or(|b| far < b.0) {
            best = Some((far, t.panel, o + d * far, t.uv[0] * (1.0 - u - v) + t.uv[1] * u + t.uv[2] * v));
        }
    }
    // A product hides the panels behind it.
    best.filter(|b| b.1 < mesh.places.len()).map(|b| (b.1, b.2, b.3))
}
