//! A picture of the box as if it stood in a photo studio: light from large soft lamps, real
//! shadows, light that bounces between the walls, and the shine of a varnish. It follows rays of
//! light, so it takes seconds instead of milliseconds. It is for the picture that a client gets.

use crate::artwork::Artwork;
use crate::math::{v3, Pose, V3};
use crate::mesh::{Mesh, Setup, Surface, Tri};
use crate::render::{Frame, Look, View};
use crate::sequence::Angles;
use crate::structure::Structure;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tayya_geom::{poly, pt, P2};
use tayya_model::Camera;

/// The coat on the printed side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Plain,
    Matte,
    Gloss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    /// A big lamp close by: shadows that fade out quickly.
    Soft,
    /// A smaller one: shadows with a clear edge.
    Clear,
}

/// The studio around the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Studio {
    /// Floor and wall. `None` leaves only the shadow, on nothing.
    pub background: Option<[u8; 3]>,
    pub finish: Finish,
    pub lamp: Lamp,
}

/// What stands in the studio.
pub struct Subject<'a> {
    pub mesh: Mesh,
    pub artwork: Option<&'a Artwork>,
    pub front: [u8; 3],
    pub back: [u8; 3],
    pub flute: Option<f64>,
}

/// Puts boxes next to each other, from left to right as the camera sees them, each a little
/// farther back than the last. Every box comes with its turn in degrees.
pub fn side_by_side(boxes: &[(&Mesh, f64)], cam: &Camera) -> Mesh {
    let (sin, cos) = cam.yaw.to_radians().sin_cos();
    let (right, back) = (pt(cos, sin), pt(-sin, cos));
    let mut list = Vec::new();
    let mut end = 0.0;
    for (i, (m, turn)) in boxes.iter().enumerate() {
        let one = arrange(&[(m, *turn, pt(0.0, 0.0))]);
        let across = one.tris.iter().flat_map(|t| t.p).map(|p| p.x * right.x + p.y * right.y);
        let (lo, hi) = across.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let gap = if i == 0 { 0.0 } else { (hi - lo) * 0.09 };
        list.push((*m, *turn, right * (end + gap - lo) + back * ((hi - lo) * 0.16 * i as f64)));
        end += gap + hi - lo;
    }
    arrange(&list)
}

/// Puts boxes on the floor. Each comes with its turn in degrees and its place.
pub fn arrange(boxes: &[(&Mesh, f64, P2)]) -> Mesh {
    let mut out = Mesh::default();
    for (m, turn, at) in boxes {
        let mid = (m.min + m.max) * 0.5;
        let pose = Pose::turn(v3(at.x, at.y, 0.0), v3(0.0, 0.0, 1.0), turn.to_radians());
        let shift = v3(at.x - mid.x, at.y - mid.y, -m.min.z);
        out.tris.extend(m.tris.iter().map(|t| Tri { p: t.p.map(|p| pose.at(p + shift)), n: t.n.map(|n| pose.dir(n)), ..*t }));
        out.places.clone_from(&m.places);
        out.goods.clone_from(&m.goods);
    }
    out.measure();
    out
}

/// The part of the box that each panel belongs to: base, lid and so on. The boards of a rigid box
/// and the paper around them are one part.
pub fn parts_of(s: &Structure, setup: &Setup) -> Vec<usize> {
    let level = |i: usize| setup.levels.as_ref().and_then(|l| l.get(i)).copied().filter(|l| *l >= 0.0);
    let same = |i: usize, j: usize| i == j || level(i).is_some() && level(i) == level(j);
    s.panels.iter().map(|p| (0..=p.piece).find(|i| same(*i, p.piece)).unwrap_or(p.piece)).collect()
}

/// Lowers every piece until it rests on the ones below it, so that a lid closes its box instead
/// of floating over it. `piece_of` comes from `parts_of`. Products belong to the first.
pub fn settle(mesh: &mut Mesh, piece_of: &[usize]) {
    let of = |t: &Tri| piece_of.get(t.panel).copied().unwrap_or(0);
    let mut order: Vec<usize> = piece_of.to_vec();
    order.sort_unstable();
    order.dedup();
    let bottom = |i: usize| mesh.tris.iter().filter(|t| of(t) == i).flat_map(|t| t.p).map(|p| p.z).fold(f64::MAX, f64::min);
    let mut order: Vec<(usize, f64)> = order.into_iter().map(|i| (i, bottom(i))).filter(|x| x.1 < f64::MAX).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let down = v3(0.0, 0.0, -1.0);
    let mut below: Vec<Tri> = Vec::new();
    for (piece, floor) in order {
        let own: Vec<Tri> = mesh.tris.iter().filter(|t| of(t) == piece).copied().collect();
        // Straight down from its corners, and straight up from the corners under it.
        let (under, over) = (Tree::new(&below), Tree::new(&own));
        let points = |list: &[Tri]| list.iter().flat_map(|t| [t.p[0], t.p[1], t.p[2], (t.p[0] + t.p[1] + t.p[2]) * (1.0 / 3.0)]).collect::<Vec<_>>();
        let mut drop = floor - mesh.min.z;
        for p in points(&own) {
            if let Some(h) = under.first(&below, p, down, drop) {
                drop = h.far;
            }
        }
        for p in points(&below) {
            if let Some(h) = over.first(&own, p, -down, drop) {
                drop = h.far;
            }
        }
        let by = v3(0.0, 0.0, -(drop - 0.05).max(0.0));
        for t in mesh.tris.iter_mut().filter(|t| of(t) == piece) {
            t.p = t.p.map(|p| p + by);
            below.push(*t);
        }
    }
    mesh.measure();
}

/// Fold angles of the box with its top open. `t` goes from wide open at 0 to closed at 1.
/// Gives nothing for things without a top that opens.
pub fn opened(s: &Structure, setup: &Setup, closed: &Angles, body: &Mesh, t: f64) -> Option<Angles> {
    let high = body.max.z - body.min.z;
    let top = body.max.z - high * 0.12;
    let level = |i: usize| body.places[i].at(poly::inner_point(&s.panels[i].region.outer), 0.0).z;
    // Panels that lie flat at the top, and are more than the rim of a wall.
    let lies: Vec<bool> = (0..s.panels.len()).map(|i| body.places[i].pose.z.z.abs() > 0.8 && level(i) > top).collect();
    let whole = (body.max.x - body.min.x) * (body.max.y - body.min.y);
    let mut out = closed.clone();
    let mut any = false;
    for (tree, _) in &setup.trees {
        // What hangs on a panel, together with the panel.
        let mut covers: Vec<f64> = s.panels.iter().zip(&lies).map(|(p, l)| if *l { p.area } else { 0.0 }).collect();
        for &(child, _, parent) in tree.links.iter().rev() {
            covers[parent] += covers[child];
        }
        let mut moved = vec![false; s.panels.len()];
        for &(child, hinge, parent) in &tree.links {
            let h = &s.hinges[hinge];
            let at = body.places[parent].at(h.p.lerp(h.q, 0.5), 0.0).z;
            let opens = h.bends && at > top && !lies[parent] && covers[child] > whole * 0.08;
            moved[child] = moved[parent] || opens;
            if let Some(a) = out.get_mut(&h.key).filter(|_| moved[child]) {
                // Flaps on the lid keep more of their fold than the lid itself.
                let least = if moved[parent] { 0.35 } else { -0.4 };
                *a *= least + (1.0 - least) * t;
                any = true;
            }
        }
    }
    any.then_some(out)
}

/// How far a small picture folds the box, from 0 to 1. Closed boxes all look alike, so those with
/// flaps that close stay a little open, and show how their ends work. `closed` is the finished box.
pub fn telling(s: &Structure, setup: &Setup, closed: &Angles, body: &Mesh) -> f64 {
    const CLOSING: [&str; 7] = ["Tuck flap", "Lid front", "Lid ear", "Tongue", "Outer seal flap", "Outer flap", "Lid flap"];
    let closes = s.pieces == 1 && s.panels.iter().any(|p| CLOSING.iter().any(|c| p.name.starts_with(c)));
    if closes && opened(s, setup, closed, body, 0.0).is_some() {
        0.9
    } else {
        1.0
    }
}

/// Every piece on its own.
pub fn pieces(mesh: &Mesh, piece_of: &[usize]) -> Vec<Mesh> {
    let last = piece_of.iter().copied().max().unwrap_or(0);
    let part = |i: usize| {
        let tris: Vec<Tri> = mesh.tris.iter().filter(|t| piece_of.get(t.panel).copied().unwrap_or(0) == i).copied().collect();
        let mut m = Mesh { tris, places: mesh.places.clone(), goods: mesh.goods.clone(), ..Default::default() };
        m.measure();
        m
    };
    (0..=last).map(part).filter(|m| !m.tris.is_empty()).collect()
}

/// Takes the picture. `rays` for each pixel: 16 is a quick look, 96 a finished picture.
/// `tell` hears how far it is, from 0 to 1. Gives nothing when it was stopped.
pub fn photo(s: &Subject, studio: &Studio, cam: &Camera, (w, h): (usize, usize), rays: usize, stop: &AtomicBool, tell: &(dyn Fn(f32) + Sync)) -> Option<Frame> {
    let room = Room::new(s, studio, cam.yaw.to_radians());
    let view = fitted(cam, &s.mesh, w as f64, h as f64);
    let done = AtomicUsize::new(0);
    let mut rgba = vec![0u8; w * h * 4];
    // Made in strips, because a big picture would fill the memory. Smoothing looks at the rows
    // around a strip too, and those are kept from one strip to the next.
    let mut rows: Vec<Pixel> = Vec::new();
    let mut from = 0;
    for top in (0..h).step_by(STRIP) {
        let (first, last) = (top.saturating_sub(REACH), (top + STRIP + REACH).min(h));
        rows.drain(..(first - from) * w);
        from = first;
        let ready = rows.len() / w;
        rows.resize((last - first) * w, Pixel::default());
        rows[ready * w..].par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            for (x, p) in row.iter_mut().enumerate() {
                *p = room.pixel(&view, x, first + ready + y, rays);
            }
            tell((done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / h as f32);
        });
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let even = smooth(rows.clone(), w, last - first);
        let strip = &even[(top - first) * w..((top + STRIP).min(h) - first) * w];
        rgba[top * w * 4..].par_chunks_mut(4).zip(strip).for_each(|(out, p)| {
            let c = p.finished(studio.background.is_none());
            out.copy_from_slice(&c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
        });
    }
    Some(Frame { w, h, rgba })
}

/// Rows in a strip, and how far the smoothing looks.
const STRIP: usize = 500;
const REACH: usize = 62;

/// The camera, moved so that everything is in the picture with some air around it.
fn fitted(cam: &Camera, mesh: &Mesh, w: f64, h: f64) -> View {
    const FILL: f64 = 0.74;
    let radius = (mesh.max - mesh.min).len() / 2.0;
    let middle = (mesh.min + mesh.max) * 0.5;
    let mut cam = Camera { zoom: 1.0, pan: [0.0; 2], perspective: true, ..*cam };
    for _ in 0..3 {
        let v = View::new(&cam, middle, radius, w, h);
        let (mut lo, mut hi) = (pt(f64::MAX, f64::MAX), pt(f64::MIN, f64::MIN));
        for p in mesh.tris.iter().flat_map(|t| t.p) {
            let q = v.project(p).0;
            (lo, hi) = (pt(lo.x.min(q.x), lo.y.min(q.y)), pt(hi.x.max(q.x), hi.y.max(q.y)));
        }
        let k = (FILL * w / (hi.x - lo.x).max(1.0)).min(FILL * h / (hi.y - lo.y).max(1.0));
        // A little above the middle, because the shadow lies below.
        let (dx, dy) = ((lo.x + hi.x) / 2.0 / w - 0.5 - cam.pan[0], (lo.y + hi.y) / 2.0 / h - 0.5 - cam.pan[1]);
        cam.zoom *= k;
        cam.pan = [-dx * k, -dy * k - 0.012];
    }
    View::new(&cam, middle, radius, w, h)
}

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, f: impl Fn(f32, f32) -> f32) -> Rgb {
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

fn grey(c: Rgb) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

/// Screen colours to amounts of light, and back.
fn light_of(c: Rgb) -> Rgb {
    c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
}

fn screen_of(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// What the rays of one pixel found. Colour and light are kept apart, so that smoothing the
/// light never blurs the print.
#[derive(Clone, Copy, Default)]
struct Pixel {
    color: Rgb,
    /// Light that falls on it, and how much it differs from ray to ray.
    light: Rgb,
    spread: f32,
    /// Reflection in the varnish.
    shine: Rgb,
    shine_spread: f32,
    normal: [f32; 3],
    place: [f32; 3],
    /// Part of the pixel that is box and not floor.
    solid: f32,
    /// Size of the pixel at that place, in mm.
    mm: f32,
}

impl Pixel {
    fn finished(&self, clear: bool) -> [f32; 4] {
        // Very bright places on the box run out softly instead of turning flat white. The floor
        // keeps its exact colour.
        let soft = |v: f32| {
            let run_out = if v < 0.8 { v } else { 0.8 + 0.2 * (1.0 - (-(v - 0.8) / 0.2).exp()) };
            run_out * self.solid + v.min(1.0) * (1.0 - self.solid)
        };
        if clear && self.solid < 0.999 {
            // The floor is only its shadow: black that is thinner where there is more light.
            let shade = (1.0 - grey(self.light)).clamp(0.0, 1.0) * (1.0 - self.solid);
            let a = self.solid + shade * 0.8;
            let c: Rgb = std::array::from_fn(|i| screen_of(soft(self.color[i] * self.light[i] + self.shine[i]) / self.solid.max(0.02)));
            let part = self.solid / a.max(1e-3);
            return [c[0] * part, c[1] * part, c[2] * part, a];
        }
        let c: Rgb = std::array::from_fn(|i| screen_of(soft(self.color[i] * self.light[i] + self.shine[i])));
        [c[0], c[1], c[2], 1.0]
    }
}

struct Hit {
    far: f64,
    tri: usize,
    u: f64,
    v: f64,
}

/// Everything that a ray can meet.
struct Room<'a> {
    tris: &'a [Tri],
    tree: Tree,
    look: Look<'a>,
    floor: Rgb,
    floor_z: f64,
    clear: bool,
    finish: Finish,
    /// The main lamp: its direction, two sides, and how wide it is.
    lamp: [V3; 3],
    wide: f64,
    /// Strength of the lamp, so that the open floor is lit with exactly 1.
    power: f32,
    seed: u32,
}

/// Light of the room itself that reaches the open floor, next to the lamp.
const ROOM: f32 = 0.42;

impl<'a> Room<'a> {
    fn new(s: &'a Subject, studio: &Studio, yaw: f64) -> Room<'a> {
        let turn = |v: V3| v3(v.x * yaw.cos() - v.y * yaw.sin(), v.x * yaw.sin() + v.y * yaw.cos(), v.z);
        let dir = turn(v3(-0.62, -0.42, 0.95)).unit();
        let side = v3(0.0, 0.0, 1.0).cross(dir).unit();
        let floor = light_of(studio.background.unwrap_or([255; 3]).map(|v| f32::from(v) / 255.0));
        Room {
            tris: &s.mesh.tris,
            tree: Tree::new(&s.mesh.tris),
            look: Look { front: s.front, back: s.back, flute: s.flute, artwork: s.artwork, goods: &s.mesh.goods, panels: s.mesh.places.len() },
            floor,
            floor_z: s.mesh.min.z - 0.02,
            clear: studio.background.is_none(),
            finish: studio.finish,
            lamp: [dir, side, dir.cross(side)],
            wide: if studio.lamp == Lamp::Soft { 0.42 } else { 0.12 },
            power: (1.0 - ROOM) / dir.z as f32,
            seed: 7,
        }
    }

    /// Light that comes from a direction when nothing is in the way, without the lamp.
    fn room(&self, d: V3) -> Rgb {
        // Lighter above than at the sides. On the floor this adds up to `ROOM`.
        let up = d.z.max(0.0) as f32;
        let v = ROOM * (0.55 + 0.675 * up);
        // A weak light from the other side keeps the shaded walls alive.
        let other = v3(-self.lamp[0].x, -self.lamp[0].y, 0.35).unit();
        let v = v + 0.30 * (d.dot(other).max(0.0) as f32).powi(3);
        [v, v, v * 1.01]
    }

    /// The lamp as it shows in something shiny.
    fn lamp_seen(&self, d: V3) -> f32 {
        let k = d.dot(self.lamp[0]);
        if k <= 0.0 {
            return 0.0;
        }
        let (x, y) = (d.dot(self.lamp[1]) / k, d.dot(self.lamp[2]) / k);
        let edge = |v: f64| ((0.55 - v.abs()) / 0.12).clamp(0.0, 1.0) as f32;
        5.0 * edge(x) * edge(y)
    }

    fn first(&self, o: V3, d: V3) -> Option<Hit> {
        self.tree.first(self.tris, o, d, f64::MAX)
    }

    fn blocked(&self, o: V3, d: V3) -> bool {
        self.tree.any(self.tris, o, d)
    }

    /// Light straight from the lamp on a surface.
    fn direct(&self, p: V3, n: V3, r: [f64; 2]) -> f32 {
        let (a, l) = (r[0] * std::f64::consts::TAU, r[1].sqrt() * self.wide);
        let d = (self.lamp[0] + self.lamp[1] * (a.cos() * l) + self.lamp[2] * (a.sin() * l)).unit();
        let k = n.dot(d);
        if k <= 0.0 || self.blocked(p + n * NEAR, d) {
            return 0.0;
        }
        k as f32 * self.power
    }

    /// Colour, direction and place where a ray ends on the box.
    fn surface(&self, o: V3, d: V3, h: &Hit, spread: f64) -> (Rgb, V3, V3, Surface) {
        let t = &self.tris[h.tri];
        let k = [1.0 - h.u - h.v, h.u, h.v];
        let mut n = (t.n[0] * k[0] + t.n[1] * k[1] + t.n[2] * k[2]).unit();
        if n.dot(d) > 0.0 {
            n = -n;
        }
        let uv = t.uv[0] * k[0] + t.uv[1] * k[1] + t.uv[2] * k[2];
        let mut c = light_of(self.look.color(t, uv, spread));
        if t.surface != Surface::Goods {
            // Ink covers the paper, and its fibres too.
            let bare = 1.0 - self.look.ink(t, uv, spread)[3];
            let f = fibre(light_of(self.look.board(t, uv, spread)), uv, spread);
            c = c.map(|c| c * (1.0 + (f - 1.0) * bare));
        }
        (c, n, o + d * h.far, t.surface)
    }

    /// All light on a surface: the lamp, the room, and what other surfaces throw back.
    fn light(&self, p: V3, n: V3, r: &mut Rays) -> Rgb {
        let direct = self.direct(p, n, r.pair());
        let mut sum = [direct; 3];
        let (mut p, mut n) = (p, n);
        let mut keep = [1.0; 3];
        for bounce in 0..3 {
            let d = around(n, r.pair());
            let o = p + n * NEAR;
            let hit = self.first(o, d);
            let floor = (d.z < -1e-9).then(|| (self.floor_z - o.z) / d.z).filter(|t| *t > 0.0 && hit.as_ref().is_none_or(|h| h.far > *t));
            if let Some(t) = floor {
                p = o + d * t;
                n = v3(0.0, 0.0, 1.0);
                // A white floor would wash the box out from below.
                keep = mix(keep, self.floor, |k, c| k * c * 0.8);
            } else if let Some(h) = hit {
                let (c, m, q, _) = self.surface(o, d, &h, 1.0);
                (p, n) = (q, m);
                keep = mix(keep, c, |k, c| k * c);
            } else {
                let l = self.room(d);
                return std::array::from_fn(|i| sum[i] + keep[i] * l[i]);
            }
            let l = self.direct(p, n, r.pair());
            for i in 0..3 {
                sum[i] += keep[i] * l;
            }
            // Dark surfaces give nothing back any more.
            if bounce == 1 && grey(keep) < 0.04 {
                break;
            }
        }
        let rest = ROOM * 0.35;
        std::array::from_fn(|i| sum[i] + keep[i] * rest)
    }

    /// What the varnish mirrors.
    fn mirrored(&self, p: V3, n: V3, d: V3, r: &mut Rays) -> Rgb {
        let rough = match self.finish {
            Finish::Plain => return [0.0; 3],
            Finish::Matte => 0.42,
            Finish::Gloss => 0.07,
        };
        // A coat isn't quite even, so each ray meets it at a slightly different angle.
        let [a, b] = r.pair();
        let (turn, lean) = (a * std::f64::consts::TAU, (rough * rough * b / (1.0 - b * 0.98)).sqrt());
        let (x, y) = sides(n);
        let m = (n + (x * turn.cos() + y * turn.sin()) * lean).unit();
        let k = -d.dot(m);
        let out = d + m * (2.0 * k);
        if out.dot(n) <= 0.0 || k <= 0.0 {
            return [0.0; 3];
        }
        let part = 0.04 + 0.96 * (1.0 - k as f32).powi(5) * if self.finish == Finish::Gloss { 1.0 } else { 0.5 };
        let o = p + n * NEAR;
        let hit = self.first(o, out);
        let floor = (out.z < -1e-9).then(|| (self.floor_z - o.z) / out.z).filter(|t| *t > 0.0 && hit.as_ref().is_none_or(|h| h.far > *t));
        let seen = if let Some(t) = floor {
            let q = o + out * t;
            let l = self.direct(q, v3(0.0, 0.0, 1.0), r.pair()) + ROOM * 0.8;
            self.floor.map(|c| c * l)
        } else if let Some(h) = hit {
            let (c, m, q, _) = self.surface(o, out, &h, 1.0);
            let l = self.direct(q, m, r.pair()) + ROOM * 0.7;
            c.map(|c| c * l)
        } else {
            let lamp = self.lamp_seen(out);
            self.room(out).map(|v| v + lamp)
        };
        seen.map(|v| v * part)
    }

    fn pixel(&self, view: &View, x: usize, y: usize, rays: usize) -> Pixel {
        let mut r = Rays::new(self.seed, x, y);
        let mut out = Pixel::default();
        let (mut lit, mut worth) = ([0.0f32; 3], 1e-6f32);
        let (mut squares, mut shine_squares, mut sum) = (0.0, 0.0, 0.0f32);
        for i in 0..rays {
            r.start(i);
            let [a, b] = r.pair();
            let (o, d) = view.ray(pt(x as f64 + a, y as f64 + b));
            let hit = self.first(o, d);
            let (c, n, p, s) = match &hit {
                Some(h) => self.surface(o, d, h, view.mm_per_pixel(o + d * h.far)),
                None => {
                    // The wall behind goes over into the floor without an edge.
                    if d.z > -1e-4 {
                        lit = mix(lit, self.floor, |a, b| a + b);
                        out.color = mix(out.color, self.floor, |a, b| a + b);
                        worth += 1.0;
                        sum += 1.0;
                        squares += 1.0;
                        continue;
                    }
                    let p = o + d * ((self.floor_z - o.z) / d.z);
                    (self.floor, v3(0.0, 0.0, 1.0), p, Surface::Edge)
                }
            };
            let l = if hit.is_some() { self.light(p, n, &mut r) } else { self.on_floor(p, &mut r) };
            // Only the box is drawn on a clear ground, so its colour stays apart from the shadow.
            if hit.is_some() || !self.clear {
                out.color = mix(out.color, c, |a, b| a + b);
            }
            lit = std::array::from_fn(|i| lit[i] + l[i]);
            let g = grey(l);
            (sum, squares) = (sum + g, squares + g * g);
            worth += 1.0;
            if s == Surface::Front {
                let m = self.mirrored(p, n, d, &mut r);
                out.shine = mix(out.shine, m, |a, b| a + b);
                shine_squares += grey(m) * grey(m);
            }
            out.solid += f32::from(u8::from(hit.is_some()));
            out.normal = mix(out.normal, [n.x as f32, n.y as f32, n.z as f32], |a, b| a + b);
            out.place = mix(out.place, [p.x as f32, p.y as f32, p.z as f32], |a, b| a + b);
            out.mm += view.mm_per_pixel(p) as f32;
        }
        let k = 1.0 / rays as f32;
        out.color = out.color.map(|v| v * k);
        out.light = lit.map(|v| v / worth);
        out.shine = out.shine.map(|v| v * k);
        out.spread = ((squares * k - (sum * k) * (sum * k)).max(0.0) * k).sqrt();
        out.shine_spread = ((shine_squares * k - grey(out.shine).powi(2)).max(0.0) * k).sqrt();
        out.solid *= k;
        out.normal = out.normal.map(|v| v * k);
        out.place = out.place.map(|v| v * k);
        out.mm = (out.mm * k).max(1e-4);
        out
    }

    /// Light on the floor as a part of what it would be without the box, so that the open floor
    /// has exactly the colour that was asked for.
    fn on_floor(&self, p: V3, r: &mut Rays) -> Rgb {
        let up = v3(0.0, 0.0, 1.0);
        let mut l = [self.direct(p, up, r.pair()); 3];
        let d = around(up, r.pair());
        let o = p + up * NEAR;
        match self.first(o, d) {
            None => {
                // The weak light is left out here, or a floor would be brighter than its colour.
                let v = ROOM * (0.55 + 0.675 * d.z as f32);
                l = l.map(|a| a + v);
            }
            Some(h) => {
                // The box throws some of its own colour on the floor.
                let (c, n, q, _) = self.surface(o, d, &h, 1.0);
                let b = self.direct(q, n, r.pair()) + ROOM * 0.5;
                l = std::array::from_fn(|i| l[i] + c[i] * b * 0.8);
            }
        }
        l
    }
}

/// Paper isn't one even colour: how much lighter or darker it is here. Far away the difference is too small to see.
fn fibre(c: Rgb, uv: P2, spread: f64) -> f32 {
    let seen = (1.0 - spread / 0.6).clamp(0.0, 1.0) as f32;
    // White board is smooth, brown board shows its fibres.
    let brown = (c[0] - c[2]).max(0.0) * 0.5 + 0.012;
    if spread >= 2.0 {
        return 1.0;
    }
    let grid = |s: f64| {
        let (x, y) = (uv.x * s, uv.y * s * 0.35);
        let (i, j) = (x.floor(), y.floor());
        let (fx, fy) = ((x - i) as f32, (y - j) as f32);
        let g = |a: f64, b: f64| (scramble((a as i64 as u32).wrapping_mul(73_856_093) ^ (b as i64 as u32).wrapping_mul(19_349_663)) >> 8) as f32 / 16_777_216.0;
        let top = g(i, j) * (1.0 - fx) + g(i + 1.0, j) * fx;
        let low = g(i, j + 1.0) * (1.0 - fx) + g(i + 1.0, j + 1.0) * fx;
        top * (1.0 - fy) + low * fy - 0.5
    };
    1.0 + (grid(1.1) + grid(3.7) * 0.7) * brown * seen + grid(0.35) * brown * 0.5 * (1.0 - spread / 2.0).clamp(0.0, 1.0) as f32
}

/// Rays start this far from a surface, in mm, so that they don't meet it again.
const NEAR: f64 = 0.012;

/// A direction away from a surface. Steep ones come more often, as light does.
fn around(n: V3, r: [f64; 2]) -> V3 {
    let (a, s) = (r[0] * std::f64::consts::TAU, r[1].sqrt());
    let (x, y) = sides(n);
    (x * (a.cos() * s) + y * (a.sin() * s) + n * (1.0 - r[1]).max(0.0).sqrt()).unit()
}

fn sides(n: V3) -> (V3, V3) {
    let x = if n.z.abs() < 0.9 { v3(0.0, 0.0, 1.0) } else { v3(1.0, 0.0, 0.0) }.cross(n).unit();
    (x, n.cross(x))
}

fn scramble(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}

/// Numbers that spread evenly over all rays of a pixel, and differently in each pixel.
struct Rays {
    seed: u32,
    ray: u32,
    next: u32,
}

impl Rays {
    fn new(seed: u32, x: usize, y: usize) -> Rays {
        Rays { seed: scramble(seed ^ scramble(x as u32 ^ scramble(y as u32))), ray: 0, next: 0 }
    }
    fn start(&mut self, ray: usize) {
        (self.ray, self.next) = (ray as u32, 0);
    }
    fn pair(&mut self) -> [f64; 2] {
        self.next += 1;
        let h = scramble(self.seed ^ self.next.wrapping_mul(0x9e37_79b9));
        // Each pair takes the rays in an order of its own, or two pairs would go hand in hand.
        let i = self.ray ^ (h & 7);
        let shift = |h: u32| f64::from(h) / 4_294_967_296.0;
        [(shift(h) + f64::from(i) * 0.754_877_666_246_693).fract(), (shift(scramble(h)) + f64::from(i) * 0.569_840_290_998_053).fract()]
    }
}

/// Averages the light of neighbours that lie on the same surface, over larger and larger steps.
/// Places where the rays agree already are left as they are.
fn smooth(mut px: Vec<Pixel>, w: usize, h: usize) -> Vec<Pixel> {
    const WEIGHTS: [f32; 3] = [0.375, 0.25, 0.0625];
    for round in 0..5 {
        let step = 1isize << round;
        let src = px.clone();
        px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                let p = &src[y * w + x];
                let (mut light, mut shine, mut sum, mut shine_sum) = ([0.0f32; 3], [0.0f32; 3], 0.0f32, 0.0f32);
                let (mut var, mut shine_var) = (0.0f32, 0.0f32);
                let (lum, gloss) = (grey(p.light), grey(p.shine));
                for dy in -2isize..=2 {
                    for dx in -2isize..=2 {
                        let (i, j) = (x as isize + dx * step, y as isize + dy * step);
                        if i < 0 || j < 0 || i >= w as isize || j >= h as isize {
                            continue;
                        }
                        let q = &src[j as usize * w + i as usize];
                        let turn = p.normal[0] * q.normal[0] + p.normal[1] * q.normal[1] + p.normal[2] * q.normal[2];
                        let off: f32 = (0..3).map(|k| (q.place[k] - p.place[k]) * p.normal[k]).sum();
                        let same = turn.max(0.0).powi(48) * (-(off.abs() / (p.mm * 0.3 + 0.03))).exp() * (1.0 - (p.solid - q.solid).abs()).max(0.0);
                        let k = WEIGHTS[dx.unsigned_abs()] * WEIGHTS[dy.unsigned_abs()] * same;
                        if k < 1e-6 {
                            continue;
                        }
                        let a = k * (-(grey(q.light) - lum).abs() / (p.spread * 3.5 + 0.0015)).exp();
                        light = mix(light, q.light, |s, v| s + v * a);
                        sum += a;
                        var += a * a * q.spread * q.spread;
                        let b = k * (-(grey(q.shine) - gloss).abs() / (p.shine_spread * 3.0 + 0.001)).exp();
                        shine = mix(shine, q.shine, |s, v| s + v * b);
                        shine_sum += b;
                        shine_var += b * b * q.shine_spread * q.shine_spread;
                    }
                }
                if sum > 1e-6 {
                    out.light = light.map(|v| v / sum);
                    out.spread = var.sqrt() / sum;
                }
                if shine_sum > 1e-6 {
                    out.shine = shine.map(|v| v / shine_sum);
                    out.shine_spread = shine_var.sqrt() / shine_sum;
                }
            }
        });
    }
    px
}

/// Boxes around boxes around triangles, so that a ray only looks at the few in its way.
struct Tree {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

struct Node {
    lo: [f64; 3],
    hi: [f64; 3],
    /// First triangle and how many, or the second child when there are none.
    at: u32,
    n: u32,
}

impl Tree {
    fn new(tris: &[Tri]) -> Tree {
        let mut order: Vec<u32> = (0..tris.len() as u32).collect();
        let mids: Vec<[f64; 3]> = tris.iter().map(|t| list((t.p[0] + t.p[1] + t.p[2]) * (1.0 / 3.0))).collect();
        let mut nodes = Vec::with_capacity(tris.len());
        if !tris.is_empty() {
            split(tris, &mids, &mut order, 0, &mut nodes);
        }
        Tree { nodes, order }
    }

    fn walk(&self, tris: &[Tri], o: V3, d: V3, mut far: f64, any: bool) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let (eye, inv) = (list(o), list(d).map(|v| 1.0 / if v.abs() < 1e-12 { 1e-12 } else { v }));
        let enters = |n: &Node, far: f64| {
            let (mut a, mut b) = (0.0f64, far);
            for i in 0..3 {
                let (x, y) = ((n.lo[i] - eye[i]) * inv[i], (n.hi[i] - eye[i]) * inv[i]);
                a = a.max(x.min(y));
                b = b.min(x.max(y));
            }
            (a <= b * 1.000_000_1).then_some(a)
        };
        let mut best = None;
        let mut todo = [0u32; 64];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let at = todo[n] as usize;
            let node = &self.nodes[at];
            if enters(node, far).is_none() {
                continue;
            }
            if node.n > 0 {
                for &i in &self.order[node.at as usize..(node.at + node.n) as usize] {
                    if let Some(h) = meet(&tris[i as usize], o, d, far) {
                        far = h.0;
                        best = Some(Hit { far: h.0, tri: i as usize, u: h.1, v: h.2 });
                        if any {
                            return best;
                        }
                    }
                }
                continue;
            }
            // The nearer half first, so that the other one can often be skipped.
            let (a, b) = (at + 1, node.at as usize);
            let (x, y) = (enters(&self.nodes[a], far), enters(&self.nodes[b], far));
            let first_a = x.unwrap_or(f64::MAX) <= y.unwrap_or(f64::MAX);
            for (i, hit) in if first_a { [(b, y), (a, x)] } else { [(a, x), (b, y)] } {
                if hit.is_some() && n < todo.len() {
                    todo[n] = i as u32;
                    n += 1;
                }
            }
        }
        best
    }

    fn first(&self, tris: &[Tri], o: V3, d: V3, far: f64) -> Option<Hit> {
        self.walk(tris, o, d, far, false)
    }

    fn any(&self, tris: &[Tri], o: V3, d: V3) -> bool {
        self.walk(tris, o, d, f64::MAX, true).is_some()
    }
}

fn list(v: V3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Makes the node of these triangles and of all its parts.
fn split(tris: &[Tri], mids: &[[f64; 3]], order: &mut [u32], start: u32, nodes: &mut Vec<Node>) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    let (mut a, mut b) = (lo, hi);
    for &i in order.iter() {
        for p in tris[i as usize].p.map(list) {
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
            }
        }
        for k in 0..3 {
            (a[k], b[k]) = (a[k].min(mids[i as usize][k]), b[k].max(mids[i as usize][k]));
        }
    }
    let at = nodes.len();
    nodes.push(Node { lo, hi, at: start, n: order.len() as u32 });
    if order.len() <= 4 {
        return;
    }
    let axis = (0..3).max_by(|x, y| (b[*x] - a[*x]).total_cmp(&(b[*y] - a[*y]))).unwrap_or(0);
    let half = order.len() / 2;
    order.select_nth_unstable_by(half, |x, y| mids[*x as usize][axis].total_cmp(&mids[*y as usize][axis]));
    let (left, right) = order.split_at_mut(half);
    split(tris, mids, left, start, nodes);
    let second = nodes.len() as u32;
    split(tris, mids, right, start + half as u32, nodes);
    (nodes[at].at, nodes[at].n) = (second, 0);
}

/// How far along the ray it meets the triangle, and where in it.
fn meet(t: &Tri, o: V3, d: V3, far: f64) -> Option<(f64, f64, f64)> {
    let (a, b) = (t.p[1] - t.p[0], t.p[2] - t.p[0]);
    let h = d.cross(b);
    let det = a.dot(h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - t.p[0];
    let u = s.dot(h) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(a);
    let v = d.dot(q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let l = b.dot(q) / det;
    (l > 1e-7 && l < far).then_some((l, u, v))
}
