//! Writes 3D pictures in the PRC format, the one that a PDF can hold and Adobe Acrobat can turn.
//!
//! The layout of the file follows the PRC writer of Asymptote,
//! Copyright (C) 2008 Orest Shardt and Michail Vidiassov, GNU Lesser General Public License 3 or later.
//! It is written anew here, for the few things a box needs: triangles, lines, colours and one picture.

use crate::artwork::{Artwork, Texture};
use crate::math::V3;
use crate::mesh::{Mesh, Surface};
use std::collections::HashMap;
use std::io::Write;
use tayya_geom::BBox;

/// The first version of the format that Adobe Reader 9 reads.
const VERSION: u32 = 8137;

/// Kinds of entries, by the numbers that the format gives them.
mod kind {
    pub const TESS_3D: u32 = 172;
    pub const TESS_FACE: u32 = 174;
    pub const TESS_WIRE: u32 = 175;
    pub const ATTRIBUTE: u32 = 201;
    pub const FACES: u32 = 237;
    pub const LINES: u32 = 238;
    pub const MODEL: u32 = 301;
    pub const STRUCTURE: u32 = 302;
    pub const GLOBALS: u32 = 303;
    pub const TREE: u32 = 304;
    pub const TESSELLATION: u32 = 305;
    pub const GEOMETRY: u32 = 306;
    pub const EXTRA: u32 = 307;
    pub const PRODUCT: u32 = 310;
    pub const PART: u32 = 311;
    pub const STYLE: u32 = 701;
    pub const MATERIAL: u32 = 702;
    pub const PICTURE: u32 = 703;
    pub const TEXTURE_USE: u32 = 711;
    pub const TEXTURE: u32 = 712;
    pub const LINE_PATTERN: u32 = 721;
}

/// What a surface looks like.
#[derive(Clone)]
pub enum Look {
    Color([u8; 3]),
    /// A JPEG picture. 0 and 1 in `uv` are its edges.
    Picture(Vec<u8>),
}

pub enum Shape {
    /// Three corners make a triangle. Each corner says which point, which normal and which place in
    /// the picture it takes.
    Faces { points: Vec<[f64; 3]>, normals: Vec<[f64; 3]>, uv: Vec<[f64; 2]>, corners: Vec<[u32; 3]>, look: Look },
    /// Pairs of points, one line each. The width is in points on the paper.
    Lines { points: Vec<[f64; 3]>, pairs: Vec<[u32; 2]>, color: [u8; 3], width: f64 },
}

/// One thing in the list that Acrobat shows beside the model.
pub struct Part {
    pub name: String,
    pub shape: Shape,
}

/// What the parts of a box are called in the list beside the model.
pub struct Names {
    pub outside: String,
    pub inside: String,
    pub edges: String,
    pub lines: String,
    pub product: String,
}

/// The largest picture that every graphics card takes.
const LARGEST: usize = 4096;
const LINE_COLOR: [u8; 3] = [70; 3];

/// A box as it stands, with its artwork and its products.
pub fn parts(mesh: &Mesh, front: [u8; 3], back: [u8; 3], art: Option<&Artwork>, names: &Names) -> Vec<Part> {
    let edge = back.map(|c| (f64::from(c) * 0.93) as u8);
    let outside = art.and_then(|a| Some((a.area, picture(a.front.as_ref()?, front)?)));
    let inside = art.and_then(|a| Some((a.area, picture(a.back.as_ref()?, back)?)));
    let mut out = Vec::new();
    let mut add = |name: &str, take: &dyn Fn(Surface, usize) -> bool, color: [u8; 3], art: Option<(BBox, Vec<u8>)>| {
        let (area, look) = art.map_or((None, Look::Color(color)), |(area, jpeg)| (Some(area), Look::Picture(jpeg)));
        let shape = faces(mesh, take, area, look);
        if matches!(&shape, Shape::Faces { corners, .. } if !corners.is_empty()) {
            out.push(Part { name: name.to_string(), shape });
        }
    };
    add(&names.outside, &|s, _| s == Surface::Front, front, outside);
    add(&names.inside, &|s, _| s == Surface::Back, back, inside);
    add(&names.edges, &|s, _| s == Surface::Edge, edge, None);
    for (i, c) in mesh.goods.iter().enumerate() {
        let name = if mesh.goods.len() == 1 { names.product.clone() } else { format!("{} {}", names.product, i + 1) };
        add(&name, &|s, panel| s == Surface::Goods && panel == mesh.places.len() + i, *c, None);
    }
    let mut points = List::default();
    let pairs: Vec<[u32; 2]> = mesh.wires.iter().map(|w| [points.place(w.a), points.place(w.b)]).collect();
    if !pairs.is_empty() {
        out.push(Part { name: names.lines.clone(), shape: Shape::Lines { points: points.list, pairs, color: LINE_COLOR, width: 0.5 } });
    }
    out
}

/// Points without the same one twice.
#[derive(Default)]
struct List {
    list: Vec<[f64; 3]>,
    known: HashMap<[i64; 3], u32>,
}

impl List {
    fn place(&mut self, p: V3) -> u32 {
        let p = [p.x, p.y, p.z];
        let next = self.list.len() as u32;
        let found = *self.known.entry(p.map(|v| (v * 65536.0).round() as i64)).or_insert(next);
        if found == next {
            self.list.push(p);
        }
        found
    }
}

fn faces(mesh: &Mesh, take: &dyn Fn(Surface, usize) -> bool, area: Option<BBox>, look: Look) -> Shape {
    let (mut points, mut normals, mut uv, mut corners) = (List::default(), List::default(), Vec::new(), Vec::new());
    for t in mesh.tris.iter().filter(|t| take(t.surface, t.panel)) {
        for i in 0..3 {
            corners.push([points.place(t.p[i]), normals.place(t.n[i].unit()), uv.len() as u32]);
            if let Some(b) = area {
                // The picture holds the artwork twice, see below. This is the upper one.
                uv.push([(t.uv[i].x - b.min.x) / b.w(), (b.max.y - t.uv[i].y) / b.h() / 2.0]);
            }
        }
    }
    Shape::Faces { points: points.list, normals: normals.list, uv, corners, look }
}

/// The artwork on its board as a JPEG.
///
/// Under it stands the same picture upside down. Programs don't agree whether the first row of a picture
/// is its top or its bottom, and this way both find the right place.
fn picture(t: &Texture, board: [u8; 3]) -> Option<Vec<u8>> {
    let l = t.levels.iter().find(|l| l.w <= LARGEST && l.h * 2 <= LARGEST).or(t.levels.last())?;
    let on_board = |c: &[u8; 4]| [0, 1, 2].map(|i| (u32::from(c[i]) + u32::from(board[i]) * (255 - u32::from(c[3])) / 255).min(255) as u8);
    let rows: Vec<Vec<u8>> = l.px.chunks(l.w).map(|r| r.iter().flat_map(on_board).collect()).collect();
    let both: Vec<u8> = rows.iter().chain(rows.iter().rev()).flatten().copied().collect();
    let mut out = Vec::new();
    let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    e.encode(&both, l.w as u32, l.h as u32 * 2, image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

/// How long the code of each power of two is, and the code, from 2^-50 to 2^30.
const CODES: [(u32, u32); 81] = [
    (11, 0x1a2),
    (11, 0x56f),
    (11, 0xb9),
    (13, 0x7b2),
    (13, 0x1dd8),
    (13, 0x15ba),
    (12, 0xee6),
    (13, 0x15b8),
    (14, 0xf79),
    (14, 0x3a81),
    (14, 0xd1c),
    (15, 0x7765),
    (14, 0xf54),
    (13, 0x15b9),
    (13, 0x7ab),
    (15, 0x7500),
    (15, 0x1eaa),
    (15, 0x7501),
    (15, 0x1eab),
    (14, 0x3b97),
    (15, 0x752a),
    (15, 0x77fa),
    (14, 0x3a93),
    (13, 0x1dc6),
    (13, 0x7bd),
    (13, 0x1dff),
    (12, 0xefe),
    (12, 0xeed),
    (11, 0xb8),
    (12, 0x3d8),
    (11, 0x1eb),
    (13, 0x1d4b),
    (13, 0x7b3),
    (10, 0x5d),
    (12, 0xeeb),
    (11, 0x1ee),
    (10, 0x5f),
    (10, 0x2b6),
    (9, 0x1de),
    (8, 0xe8),
    (8, 0xae),
    (7, 0x1b),
    (7, 0x76),
    (7, 0xa),
    (6, 0x8),
    (6, 0xe),
    (6, 0x4),
    (6, 0xc),
    (5, 0x3),
    (4, 0x8),
    (5, 0x13),
    (5, 0x1b),
    (5, 0x17),
    (5, 0x12),
    (5, 0x19),
    (5, 0x1a),
    (5, 0x18),
    (5, 0x1c),
    (5, 0x14),
    (5, 0x5),
    (8, 0x16),
    (12, 0xee2),
    (12, 0xee4),
    (8, 0xac),
    (13, 0x15bb),
    (22, 0x3a8667),
    (22, 0x3a86d8),
    (22, 0x3a86d9),
    (22, 0x3a86da),
    (17, 0x1dc7e),
    (22, 0x3a86db),
    (22, 0x3a86dc),
    (22, 0x3a86dd),
    (22, 0x3a86de),
    (22, 0x3a86df),
    (22, 0x3a86f0),
    (22, 0x3a86f1),
    (22, 0x3a86f2),
    (22, 0x3a86f3),
    (22, 0x3a86f4),
    (22, 0x3a86f5),
];
const LOWEST: i32 = -50;

/// A row of bits, the highest bit of each byte first.
#[derive(Default)]
struct Bits {
    data: Vec<u8>,
    used: u32,
    /// A name or a look that is the same as the last one is not written again.
    name: String,
    style: u32,
}

impl Bits {
    fn bit(&mut self, b: bool) {
        if self.used % 8 == 0 {
            self.data.push(0);
        }
        if b {
            *self.data.last_mut().unwrap() |= 0x80 >> (self.used % 8);
        }
        self.used = (self.used + 1) % 8;
    }

    fn bits(&mut self, value: u32, count: u32) {
        (0..count).rev().for_each(|i| self.bit(value >> i & 1 == 1));
    }

    fn byte(&mut self, b: u8) {
        self.bits(u32::from(b), 8);
    }

    fn whole(&mut self, mut v: u32) {
        while v != 0 {
            self.bit(true);
            self.byte(v as u8);
            v >>= 8;
        }
        self.bit(false);
    }

    fn signed(&mut self, mut v: i32) {
        let mut last = 0u8;
        while !((v == 0 && last < 0x80) || (v == -1 && last >= 0x80)) {
            self.bit(true);
            last = v as u8;
            self.byte(last);
            v >>= 8;
        }
        self.bit(false);
    }

    fn text(&mut self, s: &str) {
        self.bit(!s.is_empty());
        if !s.is_empty() {
            self.whole(s.len() as u32);
            s.bytes().for_each(|b| self.byte(b));
        }
    }

    fn real(&mut self, v: f64) {
        let power = (v.to_bits() >> 52 & 0x7ff) as i32 - 1023;
        if !v.is_finite() || power < LOWEST {
            return self.bits(1, 2);
        }
        let (length, code) = CODES[(power - LOWEST).min(CODES.len() as i32 - 1) as usize];
        self.bits(code, length);
        self.bit(v < 0.0);
        let rest = v.to_bits() & 0xf_ffff_ffff_ffff;
        self.bit(rest != 0);
        if rest == 0 {
            return;
        }
        self.bits((rest >> 48) as u32, 4);
        let bytes = &rest.to_be_bytes()[2..];
        // The last bytes are often the same. Then one of them and a sign for "and so on" are enough.
        let same = bytes.iter().rev().take_while(|b| **b == bytes[5]).count();
        for b in &bytes[..=6 - same] {
            self.bit(true);
            self.byte(*b);
        }
        if same > 1 {
            self.bits(0, 4);
        }
    }

    fn reals(&mut self, list: impl ExactSizeIterator<Item = f64>) {
        self.whole(list.len() as u32);
        list.for_each(|v| self.real(v));
    }

    fn wholes(&mut self, list: impl ExactSizeIterator<Item = u32>) {
        self.whole(list.len() as u32);
        list.for_each(|v| self.whole(v));
    }

    /// The start of every entry: no attributes, a name, and a number of its own if others can point at it.
    fn entry(&mut self, name: &str, number: Option<&mut u32>) {
        self.whole(0);
        self.named(name, number);
    }

    fn named(&mut self, name: &str, number: Option<&mut u32>) {
        self.bit(name == self.name);
        if name != self.name {
            self.text(name);
            self.name = name.to_string();
        }
        if let Some(n) = number {
            *n += 1;
            self.whole(*n);
            self.whole(0);
            self.whole(*n);
        }
    }

    /// The start of the first and the last section. It says which version wrote the file.
    fn versioned(&mut self, name: &str) {
        self.whole(1);
        self.whole(kind::ATTRIBUTE);
        self.bit(false);
        self.text("__PRC_RESERVED_ATTRIBUTE_PRCInternalVersion");
        self.whole(1);
        self.bit(false);
        self.text("");
        self.whole(1);
        self.signed(VERSION as i32);
        self.named(name, None);
    }

    /// Which style an entry has. 0 is none.
    fn look(&mut self, style: u32) {
        self.bit(style == self.style);
        if style != self.style {
            self.whole(0);
            self.whole(style);
            self.byte(1);
            self.byte(0);
            self.style = style;
        }
    }

    fn zeros(&mut self, count: usize) {
        (0..count).for_each(|_| self.whole(0));
    }

    fn packed(self) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let _ = z.write_all(&self.data);
        z.finish().unwrap_or_default()
    }
}

/// Places are kept to a thousandth of a millimetre and with few digits, so that the file stays small.
fn round(v: f64) -> f64 {
    (v * 1024.0).round() / 1024.0
}

fn fine(v: f64) -> f64 {
    (v * 65536.0).round() / 65536.0
}

/// The whole file. Sizes are in millimetres.
pub fn write(name: &str, parts: &[Part]) -> Vec<u8> {
    // Everything that others can point at gets the next number.
    let mut number = 0;
    let pictures: Vec<&Vec<u8>> = parts
        .iter()
        .filter_map(|p| match &p.shape {
            Shape::Faces { look: Look::Picture(jpeg), .. } => Some(jpeg),
            _ => None,
        })
        .collect();
    let sections =
        [globals(parts, pictures.len(), &mut number), tree(name, parts, &mut number), tessellation(parts), nothing(kind::GEOMETRY), nothing(kind::EXTRA)];
    // Two files with the same box in them may have the same numbers, but no two boxes should.
    let mut id = [0x4146_5053u32, parts.len() as u32, 1, 0xa5a5_5a5a];
    for b in sections.iter().flatten() {
        id[1] = id[1].rotate_left(5) ^ u32::from(*b).wrapping_mul(0x9e37_79b1);
    }
    let model = model(&id);

    let start = |out: &mut Vec<u8>, id: &[u32; 4]| {
        out.extend(b"PRC");
        let numbers = [VERSION, VERSION].into_iter().chain(*id).chain([0; 4]);
        numbers.for_each(|n| out.extend(n.to_le_bytes()));
    };
    let mut body = Vec::new();
    let mut offsets = vec![];
    offsets.push(0);
    start(&mut body, &id);
    body.extend((pictures.len() as u32).to_le_bytes());
    for p in pictures {
        body.extend((p.len() as u32).to_le_bytes());
        body.extend(p);
    }
    for s in &sections {
        offsets.push(body.len());
        body.extend(s);
    }

    let mut out = Vec::new();
    start(&mut out, &[id[0], id[1], 2, id[3]]);
    // One structure: its number, where its six sections start, then the model, the size and no pictures.
    let head = out.len() + 4 * (1 + 4 + 2 + 6 + 3);
    let numbers = [1].into_iter().chain(id).chain([0, 6]).chain(offsets.iter().map(|o| (head + o) as u32));
    let whole = head + body.len() + model.len();
    let numbers: Vec<u32> = numbers.chain([(head + body.len()) as u32, whole as u32, 0]).collect();
    numbers.iter().for_each(|n| out.extend(n.to_le_bytes()));
    out.extend(body);
    out.extend(model);
    out
}

/// Colours, pictures and styles. Part number n uses style number n.
fn globals(parts: &[Part], pictures: usize, number: &mut u32) -> Vec<u8> {
    let mut b = Bits::default();
    b.whole(0);
    b.whole(kind::GLOBALS);
    b.versioned("");
    b.whole(0);
    b.real(2000.0);
    b.real(40.0);
    b.text("");
    b.whole(0);
    // Each part has a colour. Behind them stand black and white for the shine of the materials.
    let mut colors: Vec<[u8; 3]> = parts
        .iter()
        .map(|p| match &p.shape {
            Shape::Faces { look: Look::Color(c), .. } | Shape::Lines { color: c, .. } => *c,
            Shape::Faces { .. } => [255; 3],
        })
        .collect();
    colors.extend([[0; 3], [255; 3]]);
    b.whole(colors.len() as u32);
    colors.iter().flatten().for_each(|c| b.real(fine(f64::from(*c) / 255.0)));
    // A colour is named by where its first number stands, and 0 means none.
    let color = |i: usize| i as u32 * 3 + 1;
    let (black, white) = (color(parts.len()), color(parts.len() + 1));

    b.whole(pictures as u32);
    for i in 0..pictures {
        b.whole(kind::PICTURE);
        b.entry("", None);
        b.signed(1); // JPEG
        b.whole(i as u32 + 1);
        b.zeros(2);
    }
    b.whole(pictures as u32);
    for i in 0..pictures {
        b.whole(kind::TEXTURE);
        b.entry("", Some(number));
        b.whole(i as u32 + 1);
        b.byte(2); // flat, not a solid
        b.signed(1); // with places of its own at each corner
        b.whole(1); // the colour of the surface
        b.whole(1);
        b.real(1.0);
        b.whole(1);
        b.byte(7); // red, green and blue
        b.signed(1); // lit like the rest
        b.signed(0);
        b.signed(0);
        b.byte(0);
        b.signed(1); // repeats
        b.signed(1);
        b.bit(false);
    }

    // Lines are plain colours. Surfaces have a material, and a picture needs one more entry around it.
    let mut uses = Vec::new();
    let mut materials: Vec<Box<dyn Fn(&mut Bits, &mut u32)>> = Vec::new();
    let mut picture = 0;
    for (i, p) in parts.iter().enumerate() {
        let Shape::Faces { look, .. } = &p.shape else {
            uses.push(color(i));
            continue;
        };
        let own = color(i);
        materials.push(Box::new(move |b, n| {
            b.whole(kind::MATERIAL);
            b.entry("", Some(n));
            [own, own, black, white].into_iter().for_each(|c| b.whole(c));
            b.real(0.1);
            (0..4).for_each(|_| b.real(1.0));
        }));
        if matches!(look, Look::Picture(_)) {
            let (material, texture) = (materials.len() as u32, picture + 1);
            picture += 1;
            materials.push(Box::new(move |b, n| {
                b.whole(kind::TEXTURE_USE);
                b.entry("", Some(n));
                [material, texture, 0, 1].into_iter().for_each(|v| b.whole(v));
            }));
        }
        uses.push(materials.len() as u32);
    }
    b.whole(materials.len() as u32);
    materials.iter().for_each(|m| m(&mut b, number));

    b.whole(1);
    b.whole(kind::LINE_PATTERN);
    b.entry("", Some(number));
    b.whole(0);
    b.real(0.0);
    b.bit(false);

    b.whole(parts.len() as u32);
    for (p, what) in parts.iter().zip(uses) {
        let width = if let Shape::Lines { width, .. } = p.shape { width } else { 0.0 };
        b.whole(kind::STYLE);
        b.entry("", Some(number));
        b.real(width);
        b.bit(false);
        b.whole(1);
        b.bit(matches!(p.shape, Shape::Faces { .. }));
        b.whole(what);
        (0..4).for_each(|_| b.bit(false));
    }
    b.zeros(3);
    b.packed()
}

/// One product with one part in it, and in that the things that were given.
fn tree(name: &str, parts: &[Part], number: &mut u32) -> Vec<u8> {
    let mut b = Bits::default();
    b.whole(kind::TREE);
    b.entry("", None);
    b.whole(1);
    b.whole(kind::PART);
    b.entry("", Some(number));
    b.look(0);
    let points = parts.iter().flat_map(|p| match &p.shape {
        Shape::Faces { points, .. } | Shape::Lines { points, .. } => points,
    });
    let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in points {
        for i in 0..3 {
            (low[i], high[i]) = (low[i].min(p[i]), high[i].max(p[i]));
        }
    }
    low.iter().chain(&high).for_each(|v| b.real(round(*v)));
    b.whole(parts.len() as u32);
    for (i, p) in parts.iter().enumerate() {
        let faces = matches!(p.shape, Shape::Faces { .. });
        b.whole(if faces { kind::FACES } else { kind::LINES });
        b.entry(&p.name, Some(number));
        b.look(i as u32 + 1);
        b.whole(0);
        b.whole(i as u32 + 1);
        if faces {
            b.bit(false); // both sides of a surface can be seen
        }
        b.whole(0);
    }
    b.zeros(6);

    b.whole(1);
    b.whole(kind::PRODUCT);
    b.entry(name, Some(number));
    b.look(0);
    b.whole(1);
    b.zeros(3);
    b.byte(0);
    b.bit(true);
    b.real(1.0); // millimetres
    b.byte(0);
    b.signed(4); // loaded
    b.bit(false);
    b.zeros(6);
    b.bit(false);
    b.zeros(3);

    b.whole(kind::STRUCTURE);
    b.entry("", None);
    b.whole(*number + 1);
    b.whole(1);
    b.whole(0);
    b.packed()
}

fn tessellation(parts: &[Part]) -> Vec<u8> {
    let mut b = Bits::default();
    b.whole(kind::TESSELLATION);
    b.entry("", None);
    b.whole(parts.len() as u32);
    for (i, p) in parts.iter().enumerate() {
        match &p.shape {
            Shape::Faces { points, normals, uv, corners, look } => {
                let picture = matches!(look, Look::Picture(_));
                b.whole(kind::TESS_3D);
                b.bit(false);
                b.reals(flat(points, round));
                (0..3).for_each(|_| b.bit(false));
                b.reals(flat(normals, fine));
                b.whole(0);
                let each = |c: &[u32; 3]| [Some(c[1] * 3), picture.then_some(c[2] * 2), Some(c[0] * 3)];
                let list: Vec<u32> = corners.iter().flat_map(each).flatten().collect();
                b.wholes(list.into_iter());
                b.whole(1);
                b.whole(kind::TESS_FACE);
                b.whole(1);
                b.whole(i as u32 + 1);
                b.zeros(2);
                b.whole(if picture { 0x200 } else { 2 });
                b.whole(0);
                b.whole(1);
                b.whole(corners.len() as u32 / 3);
                b.whole(u32::from(picture));
                b.bit(false);
                b.whole(1);
                let places: Vec<[f64; 2]> = if picture { uv.clone() } else { vec![] };
                b.reals(flat(&places, fine));
            }
            Shape::Lines { points, pairs, .. } => {
                b.whole(kind::TESS_WIRE);
                b.bit(false);
                b.reals(flat(points, round));
                let list: Vec<u32> = pairs.iter().flat_map(|p| [2, p[0] * 3, p[1] * 3]).collect();
                b.wholes(list.into_iter());
                b.bit(false);
            }
        }
    }
    b.whole(0);
    b.packed()
}

fn flat<const N: usize>(list: &[[f64; N]], rounded: fn(f64) -> f64) -> std::vec::IntoIter<f64> {
    list.iter().flatten().map(|v| rounded(*v)).collect::<Vec<_>>().into_iter()
}

/// The sections for exact surfaces. A box here is made of triangles only.
fn nothing(kind: u32) -> Vec<u8> {
    let mut b = Bits::default();
    b.whole(kind);
    b.entry("", None);
    b.zeros(2);
    b.packed()
}

/// The last section points at the product.
fn model(id: &[u32; 4]) -> Vec<u8> {
    let mut b = Bits::default();
    b.whole(0);
    b.whole(kind::MODEL);
    b.versioned("PRC file");
    b.bit(true);
    b.real(1.0);
    b.whole(1);
    id.iter().for_each(|n| b.whole(*n));
    b.whole(1);
    b.bit(true);
    b.zeros(2);
    b.packed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Reads a file back, entry by entry, the way a viewer would. It stops at the first thing out of place.
    struct Reader {
        data: Vec<u8>,
        at: usize,
        name: String,
    }

    #[derive(Default, Debug)]
    struct Found {
        names: Vec<String>,
        colors: Vec<[f64; 3]>,
        styles: Vec<(bool, u32)>,
        points: Vec<Vec<f64>>,
        normals: Vec<Vec<f64>>,
        uv: Vec<Vec<f64>>,
        indexes: Vec<Vec<u32>>,
        pictures: Vec<Vec<u8>>,
        numbers: Vec<u32>,
        next: u32,
        /// Millimetres in one unit.
        unit: f64,
    }

    impl Reader {
        fn bit(&mut self) -> bool {
            let b = self.data[self.at / 8] >> (7 - self.at % 8) & 1;
            self.at += 1;
            b == 1
        }
        fn bits(&mut self, n: u32) -> u32 {
            (0..n).fold(0, |v, _| v << 1 | u32::from(self.bit()))
        }
        fn whole(&mut self) -> u32 {
            let (mut v, mut shift) = (0, 0);
            while self.bit() {
                v |= self.bits(8) << shift;
                shift += 8;
            }
            v
        }
        fn signed(&mut self) -> i32 {
            let (mut v, mut shift) = (0i64, 0);
            while self.bit() {
                v |= i64::from(self.bits(8)) << shift;
                shift += 8;
            }
            if shift > 0 && v >> (shift - 1) & 1 == 1 {
                v -= 1 << shift;
            }
            v as i32
        }
        fn text(&mut self) -> String {
            if !self.bit() {
                return String::new();
            }
            let n = self.whole();
            String::from_utf8((0..n).map(|_| self.bits(8) as u8).collect()).unwrap()
        }
        /// The values that have a code of their own. This program never writes them, others do.
        fn real(&mut self) -> f64 {
            const OWN: [(u32, u32, f64); 5] = [(2, 1, 0.0), (4, 0, 1.0), (11, 0x777, 0.5), (4, 0xf, 0.001), (11, 0x77d, 1000.0)];
            let mut code = 0;
            for length in 1..=22 {
                code = code << 1 | u32::from(self.bit());
                if let Some(o) = OWN.iter().find(|o| (o.0, o.1) == (length, code)) {
                    return if o.2 != 0.0 && self.bit() { -o.2 } else { o.2 };
                }
                let Some(i) = CODES.iter().position(|c| *c == (length, code)) else { continue };
                let negative = self.bit();
                let mut v = ((i as i32 + LOWEST + 1023) as u64) << 52;
                if self.bit() {
                    let mut b = v.to_be_bytes();
                    b[1] |= self.bits(4) as u8;
                    let mut k = 2;
                    while k < 8 {
                        if self.bit() {
                            b[k] = self.bits(8) as u8;
                            k += 1;
                            continue;
                        }
                        let last = b[k - 1];
                        let back = self.bits(3) as usize;
                        match back {
                            // The rest is like the byte before, in the second case all but the last one.
                            0 => b[k..].fill(last),
                            6 => {
                                b[k..7].fill(last);
                                b[7] = self.bits(8) as u8;
                            }
                            _ => b[k] = b[k - back],
                        }
                        k = if back == 0 || back == 6 { 8 } else { k + 1 };
                    }
                    v = u64::from_be_bytes(b);
                }
                let v = f64::from_bits(v);
                return if negative { -v } else { v };
            }
            panic!("no such code: {code:x}");
        }
        fn is(&mut self, kind: u32) {
            assert_eq!(self.whole(), kind);
        }
        fn none(&mut self, n: usize) {
            (0..n).for_each(|_| self.is(0));
        }
        fn entry(&mut self, f: Option<&mut Found>) -> String {
            for _ in 0..self.whole() {
                self.is(kind::ATTRIBUTE);
                assert!(!self.bit());
                self.text();
                for _ in 0..self.whole() {
                    assert!(!self.bit());
                    self.text();
                    self.is(1);
                    assert_eq!(self.signed(), VERSION as i32);
                }
            }
            if !self.bit() {
                self.name = self.text();
            }
            if let Some(f) = f {
                self.whole();
                self.whole();
                f.numbers.push(self.whole());
            }
            self.name.clone()
        }
        fn look(&mut self) {
            if !self.bit() {
                self.whole();
                self.whole();
                self.bits(16);
            }
        }
        fn done(&self) {
            assert!(self.data.len() * 8 - self.at <= 8, "{} bits left", self.data.len() * 8 - self.at);
        }
    }

    fn number(d: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
    }

    fn read(file: &[u8]) -> Found {
        let mut f = Found::default();
        assert_eq!((&file[..3], number(file, 3)), (&b"PRC"[..], VERSION));
        assert_eq!((number(file, 43), number(file, 63), number(file, 67)), (1, 0, 6));
        let mut ends: Vec<usize> = (0..8).map(|i| number(file, 71 + i * 4) as usize).collect();
        assert_eq!(ends[7], file.len());
        assert_eq!(&file[ends[0]..ends[0] + 3], b"PRC");
        assert_eq!(file[ends[0] + 11..ends[0] + 27], file[47..63]);
        let mut at = ends[0] + 47;
        for _ in 0..number(file, ends[0] + 43) {
            let n = number(file, at) as usize;
            f.pictures.push(file[at + 4..at + 4 + n].to_vec());
            at += 4 + n;
        }
        assert_eq!(at, ends[1]);
        ends.remove(0);
        let mut sections = ends.windows(2).map(|w| {
            let mut data = Vec::new();
            flate2::read::ZlibDecoder::new(&file[w[0]..w[1]]).read_to_end(&mut data).unwrap();
            Reader { data, at: 0, name: String::new() }
        });

        let mut r = sections.next().unwrap();
        r.is(0);
        r.is(kind::GLOBALS);
        r.entry(None);
        r.is(0);
        assert_eq!((r.real(), r.real()), (2000.0, 40.0));
        r.text();
        r.is(0);
        f.colors = (0..r.whole()).map(|_| [r.real(), r.real(), r.real()]).collect();
        for _ in 0..r.whole() {
            r.is(kind::PICTURE);
            r.entry(None);
            r.signed();
            assert!(r.whole() as usize <= f.pictures.len());
            r.none(2);
        }
        for _ in 0..r.whole() {
            r.is(kind::TEXTURE);
            r.entry(Some(&mut f));
            r.whole();
            assert_eq!((r.bits(8), r.signed(), r.whole(), r.whole(), r.real(), r.whole(), r.bits(8)), (2, 1, 1, 1, 1.0, 1, 7));
            assert_eq!([r.signed(), r.signed(), r.signed()], [1, 0, 0]);
            r.bits(8);
            assert_eq!([r.signed(), r.signed()], [1, 1]);
            assert!(!r.bit());
        }
        let colors = f.colors.len() as u32 * 3;
        let materials = r.whole();
        for i in 0..materials {
            if r.whole() == kind::MATERIAL {
                r.entry(Some(&mut f));
                (0..4).for_each(|_| assert!(matches!(r.whole(), c if c % 3 == 1 && c < colors)));
                (0..5).for_each(|_| {
                    r.real();
                });
            } else {
                r.entry(Some(&mut f));
                assert_eq!([r.whole(), r.whole(), r.whole(), r.whole()], [i, f.pictures.len() as u32, 0, 1]);
            }
        }
        r.is(1);
        r.is(kind::LINE_PATTERN);
        r.entry(Some(&mut f));
        r.is(0);
        r.real();
        r.bit();
        for _ in 0..r.whole() {
            r.is(kind::STYLE);
            r.entry(Some(&mut f));
            r.real();
            assert!(!r.bit());
            r.is(1);
            let s = (r.bit(), r.whole());
            assert!(s.1 > 0 && if s.0 { s.1 <= materials } else { s.1 % 3 == 1 && s.1 < colors });
            f.styles.push(s);
            (0..4).for_each(|_| assert!(!r.bit()));
        }
        r.none(3);
        r.done();

        let mut r = sections.next().unwrap();
        r.is(kind::TREE);
        r.entry(None);
        r.is(1);
        r.is(kind::PART);
        r.entry(Some(&mut f));
        r.look();
        (0..6).for_each(|_| {
            r.real();
        });
        for _ in 0..r.whole() {
            let k = r.whole();
            assert!(k == kind::FACES || k == kind::LINES);
            let name = r.entry(Some(&mut f));
            f.names.push(name);
            r.look();
            r.is(0);
            r.whole();
            if k == kind::FACES {
                r.bit();
            }
            r.is(0);
        }
        r.none(6);
        r.is(1);
        r.is(kind::PRODUCT);
        let name = r.entry(Some(&mut f));
        f.names.push(name);
        r.look();
        r.is(1);
        r.none(3);
        assert_eq!((r.bits(8), r.bit()), (0, true));
        f.unit = r.real();
        assert_eq!((r.bits(8), r.signed(), r.bit()), (0, 4, false));
        r.none(6);
        assert!(!r.bit());
        r.none(3);
        r.is(kind::STRUCTURE);
        r.entry(None);
        f.next = r.whole();
        r.is(1);
        r.is(0);
        r.done();

        let mut r = sections.next().unwrap();
        r.is(kind::TESSELLATION);
        r.entry(None);
        for _ in 0..r.whole() {
            let k = r.whole();
            assert!(!r.bit());
            let n = r.whole();
            f.points.push((0..n).map(|_| r.real()).collect());
            if k == kind::TESS_WIRE {
                let n = r.whole();
                f.indexes.push((0..n).map(|_| r.whole()).collect());
                assert!(!r.bit());
                continue;
            }
            assert_eq!(k, kind::TESS_3D);
            assert!(!r.bit() && !r.bit());
            if r.bit() {
                r.bits(8);
                r.real();
            }
            let n = r.whole();
            f.normals.push((0..n).map(|_| r.real()).collect());
            r.is(0);
            let n = r.whole();
            f.indexes.push((0..n).map(|_| r.whole()).collect());
            r.is(1);
            r.is(kind::TESS_FACE);
            let styles = r.whole();
            (0..styles).for_each(|_| assert!(r.whole() as usize <= f.styles.len()));
            r.none(2);
            let textured = r.whole() == 0x200;
            r.is(0);
            r.is(1);
            let triangles = r.whole() as usize;
            let each = 1 + usize::from(textured) + usize::from(f.normals.last().is_some_and(|n| !n.is_empty()));
            assert_eq!(triangles * 3 * each, n as usize);
            r.is(u32::from(textured));
            assert!(!r.bit());
            if styles > 0 {
                r.is(1);
            }
            let n = r.whole();
            f.uv.push((0..n).map(|_| r.real()).collect());
        }
        r.is(0);
        r.done();
        for k in [kind::GEOMETRY, kind::EXTRA] {
            let mut r = sections.next().unwrap();
            r.is(k);
            r.entry(None);
            // Other programs may have empty places for exact surfaces here.
            for _ in 0..r.whole() {
                if k == kind::GEOMETRY {
                    r.is(141);
                    r.entry(None);
                    r.bits(8);
                    r.real();
                    r.real();
                    assert!(!r.bit() && !r.bit());
                    r.is(0);
                } else {
                    r.none(2);
                }
            }
            r.is(0);
            r.done();
        }
        let mut r = sections.next().unwrap();
        r.is(0);
        r.is(kind::MODEL);
        r.entry(None);
        assert_eq!((r.bit(), r.real(), r.whole()), (true, f.unit, 1));
        assert_eq!([r.whole(), r.whole(), r.whole(), r.whole()], [0, 1, 2, 3].map(|i| number(file, 47 + i * 4)));
        assert_eq!((r.whole(), r.bit()), (1, true));
        r.none(2);
        r.done();
        f
    }

    /// A small file that Asymptote made: four red triangles, in points instead of millimetres. The reader has to understand it to the last bit.
    #[test]
    fn the_reader_understands_another_program() {
        let f = read(include_bytes!("../tests/asymptote.prc"));
        println!("{f:?}");
    }

    #[test]
    fn numbers_come_back() {
        let list = [0.0, 1.0, -1.0, 0.5, 70.25, -119.999, 1.0 / 3.0, 1e-5, 1e5, 25.8419, 0.001, 1000.0, 255.0 / 256.0];
        let mut b = Bits::default();
        list.iter().for_each(|v| b.real(*v));
        [0, 1, 255, 256, 70000].iter().for_each(|v| b.whole(*v));
        [0, 1, -1, 127, 128, -128, -129, 8137].iter().for_each(|v| b.signed(*v));
        b.text("علبة");
        let mut r = Reader { data: b.data, at: 0, name: String::new() };
        list.iter().for_each(|v| assert_eq!(r.real(), *v));
        [0, 1, 255, 256, 70000].iter().for_each(|v| assert_eq!(r.whole(), *v));
        [0, 1, -1, 127, 128, -128, -129, 8137].iter().for_each(|v| assert_eq!(r.signed(), *v));
        assert_eq!(r.text(), "علبة");
    }

    #[test]
    fn a_file_comes_back_whole() {
        let square = vec![[0.0, 0.0, 0.0], [70.0, 0.0, 0.0], [70.0, 45.5, 0.0], [0.0, 45.5, 0.0]];
        let faces = |look: Look| Shape::Faces {
            points: square.clone(),
            normals: vec![[0.0, 0.0, 1.0]],
            uv: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            corners: [0, 1, 2, 0, 2, 3].map(|i| [i, 0, i]).to_vec(),
            look,
        };
        let parts = [
            Part { name: "Outside".into(), shape: faces(Look::Picture(vec![1, 2, 3])) },
            Part { name: "Inside".into(), shape: faces(Look::Color([200, 180, 160])) },
            Part { name: "Lines".into(), shape: Shape::Lines { points: square.clone(), pairs: vec![[0, 1], [1, 2]], color: [40; 3], width: 0.5 } },
        ];
        let f = read(&write("Box", &parts));
        assert_eq!(f.names, ["Outside", "Inside", "Lines", "Box"]);
        assert_eq!(f.pictures, [vec![1, 2, 3]]);
        assert_eq!(f.styles.iter().map(|s| s.0).collect::<Vec<_>>(), [true, true, false]);
        f.points.iter().for_each(|p| assert_eq!(*p, square.concat()));
        assert_eq!((f.uv[0].len(), f.uv[1].len()), (8, 0));
        assert_eq!(f.indexes[1][..4], [0, 0, 0, 3]);
        assert_eq!(f.indexes[2], [2, 0, 3, 2, 3, 6]);
        let mut n = f.numbers.clone();
        n.sort();
        n.dedup();
        assert_eq!((n.len(), f.next > *n.last().unwrap()), (f.numbers.len(), true));
    }

    /// A square with red artwork at its top and blue at its bottom, on a grey board.
    #[test]
    fn artwork_stands_the_right_way_up_in_every_program() {
        use crate::{artwork::Level, mesh::Tri, v3};
        use tayya_geom::pt;
        let (w, h) = (8, 16);
        let px: Vec<[u8; 4]> = (0..w * h)
            .map(|i| {
                if i / w < 4 {
                    [255, 0, 0, 255]
                } else if i / w >= 12 {
                    [0, 0, 255, 255]
                } else {
                    [0; 4]
                }
            })
            .collect();
        let art = Artwork { area: BBox { min: pt(0.0, 0.0), max: pt(40.0, 80.0) }, front: Some(Texture { levels: vec![Level { w, h, px }] }), back: None };
        let tri =
            |c: [(f64, f64); 3], surface| Tri { p: c.map(|(x, y)| v3(x, y, 0.0)), n: [v3(0.0, 0.0, 1.0); 3], uv: c.map(|(x, y)| pt(x, y)), surface, panel: 0 };
        let (a, b, c, d) = ((0.0, 0.0), (40.0, 0.0), (40.0, 80.0), (0.0, 80.0));
        let mut mesh = Mesh { tris: vec![tri([a, b, c], Surface::Front), tri([a, c, d], Surface::Front), tri([a, b, c], Surface::Back)], ..Default::default() };
        mesh.measure();
        let names = Names { outside: "Out".into(), inside: "In".into(), edges: "Cut".into(), lines: "Lines".into(), product: "Product".into() };
        let f = read(&write("Box", &parts(&mesh, [128; 3], [90; 3], Some(&art), &names)));
        assert_eq!(f.names, ["Out", "In", "Box"]);
        let shot = image::load_from_memory(&f.pictures[0]).unwrap().to_rgb8();
        assert_eq!(shot.dimensions(), (w as u32, 2 * h as u32));
        for corner in f.indexes[0].chunks(3) {
            let (at, y) = (corner[1] as usize, f.points[0][corner[2] as usize + 1]);
            let (u, v) = (f.uv[0][at], f.uv[0][at + 1]);
            for v in [v, 1.0 - v] {
                let c = shot.get_pixel((u * 7.9) as u32, (v * 31.9) as u32).0;
                assert!(if y > 40.0 { c[0] > 200 && c[2] < 60 } else { c[2] > 200 && c[0] < 60 }, "{c:?} at {y}");
            }
        }
        // Where nothing is printed the board shows.
        assert!(shot.get_pixel(4, 8).0.iter().all(|c| (120..=136).contains(c)));
    }

    /// Boxes of the library come back with every triangle, in the space that they take up.
    #[test]
    fn library_boxes_come_back() {
        for code in ["FEFCO 0427", "A20.20.03.01"] {
            let d = tayya_library::designs().iter().find(|d| d.code == code).unwrap();
            let (p, id) = tayya_library::open_design(d, tayya_library::materials()[0].clone());
            let ev = p.evaluate(id, &mut Default::default());
            let s = crate::Structure::build(&p, &ev.objects, 0.5);
            let phases = crate::auto_phases(&s, &|_| String::new());
            let closed = crate::state_at(&phases, f64::MAX);
            let mesh = crate::mesh::build(&s, &crate::mesh::Setup::new(&s, None), &closed, 0.5, &Default::default());
            let names = Names { outside: "Out".into(), inside: "In".into(), edges: "Cut".into(), lines: "Lines".into(), product: "Product".into() };
            let file = write(code, &parts(&mesh, [200; 3], [180; 3], None, &names));
            let f = read(&file);
            assert_eq!(f.names, ["Out", "In", "Cut", "Lines", code]);
            assert_eq!(f.indexes[..3].iter().map(Vec::len).sum::<usize>(), mesh.tris.len() * 6);
            let high = f.points[0].chunks(3).fold(f64::MIN, |m, p| m.max(p[2]));
            assert!((high - mesh.max.z).abs() < 2.0, "{high} instead of {}", mesh.max.z);
            assert!(file.len() < 120_000, "{} bytes", file.len());
        }
    }
}
