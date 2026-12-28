//! PNG and JPEG export: everything is painted with smooth edges on a white sheet.

use crate::fit::{chains, is_loop};
use crate::flat::{bounds, cross, Group, Item};
use crate::{picture, text, Options};
use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::ImageEncoder;
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_model::Picture;

/// White border in mm.
const MARGIN: f64 = 5.0;
/// Larger pictures than this wouldn't fit into the memory of many computers.
const MAX_PIXELS: f64 = 250e6;
/// Rows in one pixel row. Sideways the cover is exact.
const SUB: usize = 5;
/// Lines are never painted thinner than this many pixels.
const THINNEST: f64 = 1.0;

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

pub fn write_png(groups: &[Group], o: &Options) -> Result<Vec<u8>, String> {
    let c = paint(groups, o)?;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&c.rgb, c.w as u32, c.h as u32, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("The picture couldn't be made ({e})"))?;
    Ok(with_dpi(out, o.dpi))
}

pub fn write_jpeg(groups: &[Group], o: &Options) -> Result<Vec<u8>, String> {
    let c = paint(groups, o)?;
    if c.w.max(c.h) > 65_500 {
        return Err("A JPEG can't be that large. Choose a lower resolution or PNG.".into());
    }
    let mut out = Vec::new();
    let mut e = JpegEncoder::new_with_quality(&mut out, 92);
    e.set_pixel_density(PixelDensity::dpi(o.dpi.round().clamp(1.0, 65_535.0) as u16));
    e.write_image(&c.rgb, c.w as u32, c.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| format!("The picture couldn't be made ({e})"))?;
    Ok(out)
}

/// Tells other programs the real size: adds a "pHYs" block right after the PNG header.
fn with_dpi(mut png: Vec<u8>, dpi: f64) -> Vec<u8> {
    let per_metre = ((dpi / 0.0254).round() as u32).to_be_bytes();
    let mut body = b"pHYs".to_vec();
    body.extend(per_metre);
    body.extend(per_metre);
    body.push(1);
    let mut crc = flate2::Crc::new();
    crc.update(&body);
    let mut block = 9u32.to_be_bytes().to_vec();
    block.extend(&body);
    block.extend(crc.sum().to_be_bytes());
    // 8 bytes of signature and 25 bytes of header.
    if png.len() > 33 {
        png.splice(33..33, block);
    }
    png
}

/// Pictures on the back side are left out: this is the sheet seen from the printed side.
fn paint(groups: &[Group], o: &Options) -> Result<Canvas, String> {
    if !(o.dpi.is_finite() && o.dpi >= 1.0) {
        return Err("The resolution has to be at least 1 dpi".into());
    }
    let groups: Vec<&Group> = groups.iter().filter(|g| !g.is_back).collect();
    let owned: Vec<Group> = groups.iter().map(|g| (*g).clone()).collect();
    let area = bounds(&owned, true).grow(MARGIN);
    if area.is_empty() {
        return Err("There is nothing to export".into());
    }
    let k = o.dpi / 25.4;
    let (w, h) = ((area.w() * k).ceil().max(1.0), (area.h() * k).ceil().max(1.0));
    if w * h > MAX_PIXELS {
        return Err(format!("At {} dpi the picture would be {w} x {h} pixels, which is too large. Choose a lower resolution.", o.dpi));
    }
    let mut c = Canvas { w: w as usize, h: h as usize, rgb: vec![255; w as usize * h as usize * 3] };
    let m = Xf { a: k, b: 0.0, c: 0.0, d: -k, e: -area.min.x * k, f: area.max.y * k };
    for g in groups {
        c.group(g, &m, k);
    }
    Ok(c)
}

impl Canvas {
    fn group(&mut self, g: &Group, m: &Xf, k: f64) {
        let width = (g.width * k).max(THINNEST);
        let dash: Vec<f64> = g.dash.iter().map(|d| d * k).collect();
        for i in &g.items {
            match i {
                Item::Line(_) => {}
                Item::Point(p) => cross(*p).iter().for_each(|l| self.stroke(&[l.transform(m)], false, width, &[], g.color)),
                Item::Fill(loops) => self.fill(&flat_loops(loops, m), g.color),
                Item::Text { at, height, angle, text, centered } => self.fill(&flat_loops(&text::outlines(text, *at, *height, *angle, *centered), m), g.color),
                Item::Picture(p) => self.picture(p, &p.place.then(*m)),
            }
        }
        let lines: Vec<Curve> = g.lines().copied().collect();
        for chain in chains(&lines, 1e-4) {
            let closed = is_loop(&chain, 1e-4);
            let chain: Vec<Curve> = chain.iter().map(|c| c.transform(m)).collect();
            self.stroke(&chain, closed, width, &dash, g.color);
        }
    }

    fn stroke(&mut self, chain: &[Curve], closed: bool, width: f64, dash: &[f64], color: [u8; 3]) {
        let mut p: Vec<P2> = Vec::new();
        for q in chain.iter().flat_map(|c| c.flatten(0.1)) {
            if p.last().is_none_or(|l| l.dist(q) > 1e-6) {
                p.push(q);
            }
        }
        for part in dashes(&p, dash) {
            let round_ends = dash.is_empty();
            self.fill(&outline(&part, width / 2.0, closed || round_ends), color);
        }
    }

    /// Paints the inside of polygons. Where they lie over each other in the same direction they
    /// stay filled; the other way round they make a hole.
    fn fill(&mut self, polys: &[Vec<P2>], color: [u8; 3]) {
        let b = BBox::of(polys.iter().flatten().copied());
        if b.is_empty() || !(b.min.x + b.min.y + b.max.x + b.max.y).is_finite() {
            return;
        }
        let y0 = b.min.y.floor().clamp(0.0, self.h as f64) as usize;
        let y1 = b.max.y.ceil().clamp(0.0, self.h as f64) as usize;
        // For every thin row: where an edge crosses it and which way it goes.
        let mut rows: Vec<Vec<(f64, i32)>> = vec![Vec::new(); (y1 - y0) * SUB];
        let count = rows.len();
        let row = |y: f64| ((y - y0 as f64) * SUB as f64 - 0.5).ceil().clamp(0.0, count as f64) as usize;
        for p in polys {
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                let (a, b, dir) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
                let (first, last) = (row(a.y), row(b.y));
                for (r, list) in rows.iter_mut().enumerate().take(last).skip(first) {
                    let y = y0 as f64 + (r as f64 + 0.5) / SUB as f64;
                    list.push((a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y), dir));
                }
            }
        }
        let (x0, x1) = (b.min.x.floor().clamp(0.0, self.w as f64) as usize, b.max.x.ceil().clamp(0.0, self.w as f64) as usize);
        let mut cover = vec![0f64; x1 - x0];
        for y in y0..y1 {
            cover.fill(0.0);
            for list in &mut rows[(y - y0) * SUB..(y - y0 + 1) * SUB] {
                list.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut turns = 0;
                for i in 0..list.len() {
                    turns += list[i].1;
                    if turns != 0 && i + 1 < list.len() {
                        add_span(&mut cover, list[i].0 - x0 as f64, list[i + 1].0 - x0 as f64);
                    }
                }
            }
            for (x, c) in cover.iter().enumerate().filter(|c| *c.1 > 0.0) {
                self.blend(x0 + x, y, color, (c / SUB as f64).min(1.0));
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, color: [u8; 3], a: f64) {
        let i = (y * self.w + x) * 3;
        for (d, s) in self.rgb[i..i + 3].iter_mut().zip(color) {
            *d = (f64::from(*d) * (1.0 - a) + f64::from(s) * a).round() as u8;
        }
    }

    fn picture(&mut self, p: &Picture, place: &Xf) {
        let Some(img) = picture::pixels(p).filter(|_| place.det().abs() > 1e-12) else { return };
        let inv = place.inverse();
        let b = BBox::of([pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|q| place.apply(q)));
        let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
        // How many picture pixels fall into one sheet pixel. That many are averaged.
        let (u, v) = (inv.apply_vec(pt(1.0, 0.0)), inv.apply_vec(pt(0.0, 1.0)));
        let step = (u.x * iw).hypot(u.y * ih).max((v.x * iw).hypot(v.y * ih));
        let n = (step.ceil() as usize).clamp(2, 8);
        let limit = |v: f64, max: usize| v.clamp(0.0, max as f64) as usize;
        for y in limit(b.min.y.floor(), self.h)..limit(b.max.y.ceil(), self.h) {
            for x in limit(b.min.x.floor(), self.w)..limit(b.max.x.ceil(), self.w) {
                let mut sum = [0f64; 4];
                for i in 0..n * n {
                    let q = inv.apply(pt(x as f64 + ((i % n) as f64 + 0.5) / n as f64, y as f64 + ((i / n) as f64 + 0.5) / n as f64));
                    if !(0.0..1.0).contains(&q.x) || !(0.0..1.0).contains(&q.y) {
                        continue;
                    }
                    let c = img.get_pixel((q.x * iw) as u32, (((1.0 - q.y) * ih) as u32).min(img.height() - 1)).0.map(f64::from);
                    let a = c[3] / 255.0;
                    (0..3).for_each(|j| sum[j] += c[j] * a);
                    sum[3] += a;
                }
                if sum[3] > 0.0 {
                    self.blend(x, y, std::array::from_fn(|j| (sum[j] / sum[3]).round() as u8), sum[3] / (n * n) as f64);
                }
            }
        }
    }
}

fn flat_loops(loops: &[Vec<Curve>], m: &Xf) -> Vec<Vec<P2>> {
    loops
        .iter()
        .map(|l| {
            l.iter()
                .flat_map(|c| {
                    let mut p = c.transform(m).flatten(0.1);
                    p.pop();
                    p
                })
                .collect()
        })
        .collect()
}

/// Adds how much of each pixel lies between two places in a row.
fn add_span(cover: &mut [f64], a: f64, b: f64) {
    let (a, b) = (a.max(0.0), b.min(cover.len() as f64));
    if b <= a {
        return;
    }
    let (first, last) = (a as usize, (b as usize).min(cover.len() - 1));
    if first == last {
        cover[first] += b - a;
        return;
    }
    cover[first] += first as f64 + 1.0 - a;
    cover[first + 1..last].iter_mut().for_each(|c| *c += 1.0);
    cover[last] += b - last as f64;
}

/// Cuts a line into its dashes.
fn dashes(p: &[P2], dash: &[f64]) -> Vec<Vec<P2>> {
    if dash.iter().sum::<f64>() < 0.5 {
        return vec![p.to_vec()];
    }
    let mut out = Vec::new();
    let (mut i, mut left) = (0, dash[0]);
    let mut now: Vec<P2> = p.first().copied().into_iter().collect();
    for w in p.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        while a.dist(b) > left {
            a = a.lerp(b, left / a.dist(b));
            now.push(a);
            if i % 2 == 0 {
                out.push(std::mem::take(&mut now));
            }
            now = vec![a];
            i += 1;
            // Two pixels at least, or a dash of nothing would never end.
            left = dash[i % dash.len()].max(0.25);
        }
        left -= a.dist(b);
        now.push(b);
    }
    if i % 2 == 0 && now.len() > 1 {
        out.push(now);
    }
    out
}

/// A thick line as polygons that all turn the same way: one box for each piece and a disc at each bend.
fn outline(p: &[P2], r: f64, round_ends: bool) -> Vec<Vec<P2>> {
    let mut out = Vec::new();
    for w in p.windows(2) {
        let n = (w[1] - w[0]).unit().left() * r;
        out.push(vec![w[0] - n, w[1] - n, w[1] + n, w[0] + n]);
    }
    let sides = ((r * 6.0).ceil() as usize).clamp(8, 64);
    for (i, c) in p.iter().enumerate() {
        let is_end = i == 0 || i == p.len() - 1;
        let bends = !is_end && (p[i] - p[i - 1]).unit().dot((p[i + 1] - p[i]).unit()) < 0.9999;
        if bends || (is_end && round_ends) {
            out.push((0..sides).map(|s| *c + P2::polar(r, s as f64 * std::f64::consts::TAU / sides as f64)).collect());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_covers_exactly_its_area() {
        let mut c = Canvas { w: 10, h: 10, rgb: vec![255; 300] };
        c.fill(&[vec![pt(2.5, 2.0), pt(6.0, 2.0), pt(6.0, 5.0), pt(2.5, 5.0)]], [0, 0, 0]);
        let dark: f64 = c.rgb.iter().step_by(3).map(|v| 1.0 - f64::from(*v) / 255.0).sum();
        assert!((dark - 10.5).abs() < 0.05, "{dark}");
        // Two boxes over each other don't make a hole.
        c.fill(&outline(&[pt(0.0, 8.0), pt(5.0, 8.0), pt(9.0, 8.0)], 1.0, true), [0, 0, 0]);
        assert_eq!(c.rgb[(8 * 10 + 5) * 3], 0);
    }

    #[test]
    fn dashes_have_the_right_length() {
        let d = dashes(&[pt(0.0, 0.0), pt(30.0, 0.0)], &[6.0, 4.0]);
        assert_eq!(d.len(), 3);
        assert!(d.iter().all(|p| (p[0].dist(p[p.len() - 1]) - 6.0).abs() < 1e-9));
    }
}
