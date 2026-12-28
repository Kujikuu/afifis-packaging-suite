//! The printed design of a box, ready to lie next to other boxes on a sheet.

use std::sync::{Arc, Mutex};
use tayya_geom::poly::{self, Poly, Region};
use tayya_geom::{pt, Xf, P2};
use tayya_model::{Geom, Layer, Master, Object, Picture, Project};

/// Pictures, texts and codes of the printed side. Pictures end `bleed` mm outside the box, so
/// they never cover the box beside it.
pub fn artwork(project: &Project, objects: &[Object], outlines: &[Poly], bleed: f64) -> Vec<Object> {
    let regions: Vec<Region> = outlines.iter().map(|o| Region { outer: o.clone(), holes: vec![] }).collect();
    let area: Vec<Poly> = if bleed > 0.01 { poly::offset(&regions, bleed).into_iter().map(|r| r.outer).collect() } else { outlines.to_vec() };
    let printed = |o: &&Object| project.is_shown(o) && o.layer == Layer::Artwork;
    objects
        .iter()
        .filter(printed)
        .filter_map(|o| match &o.geom {
            Geom::Picture(p) if p.back_side => None,
            Geom::Picture(p) => Some(Object { geom: Geom::Picture(cut_out(p, &area)?), ..o.clone() }),
            _ => Some(o.clone()),
        })
        .collect()
}

/// Largest size of a pixel at the edge of a picture, in mm.
const FINE: f64 = 0.25;

/// Pictures that were cut out lately, with what they were made from.
static KNOWN: Mutex<Vec<(String, Option<Picture>)>> = Mutex::new(Vec::new());

/// The part of a picture that lies in the area. What is outside becomes clear.
fn cut_out(p: &Picture, area: &[Poly]) -> Option<Picture> {
    // The same picture on the same box comes again with every change of the sheet.
    let key = format!("{:p} {} {:?} {:?}", Arc::as_ptr(&p.file), p.file.len(), p.place, area);
    if let Some(k) = KNOWN.lock().ok().and_then(|k| k.iter().find(|k| k.0 == key).map(|k| k.1.clone())) {
        return k;
    }
    let made = cut_out_now(p, area);
    if let Ok(mut k) = KNOWN.lock() {
        if k.len() >= 12 {
            k.remove(0);
        }
        k.push((key, made.clone()));
    }
    made
}

fn cut_out_now(p: &Picture, area: &[Poly]) -> Option<Picture> {
    if p.place.det().abs() < 1e-12 {
        return None;
    }
    let back = p.place.inverse();
    let mut img = image::load_from_memory(&p.file).ok()?.to_rgba8();
    // A small picture on a large box has pixels of some millimetres. The edge has to be finer.
    let side = |v: P2, px: u32| (p.place.apply_vec(v).len() / FINE).ceil().clamp(1.0, 4000.0).max(f64::from(px)) as u32;
    let size = [side(pt(1.0, 0.0), img.width()), side(pt(0.0, 1.0), img.height())];
    if size != [img.width(), img.height()] {
        img = image::imageops::resize(&img, size[0], size[1], image::imageops::FilterType::Triangle);
    }
    let (w, h) = (f64::from(img.width()), f64::from(img.height()));
    // The area in pixels of the picture, which counts its rows from the top.
    let area: Vec<Poly> = area.iter().map(|a| a.iter().map(|q| back.apply(*q)).map(|q| pt(q.x * w, (1.0 - q.y) * h)).collect()).collect();
    let (mut min, mut max) = ([u32::MAX; 2], [0; 2]);
    let mut clear = false;
    for y in 0..img.height() {
        let inside = spans(&area, f64::from(y) + 0.5);
        let mut x = 0;
        for (a, b) in inside.iter().map(|(a, b)| (a.round().clamp(0.0, w) as u32, b.round().clamp(0.0, w) as u32)).chain([(img.width(), img.width())]) {
            for x in x..a.max(x) {
                clear = true;
                img.get_pixel_mut(x, y).0 = [255, 255, 255, 0];
            }
            if b > a {
                min = [min[0].min(a), min[1].min(y)];
                max = [max[0].max(b), max[1].max(y + 1)];
            }
            x = x.max(b);
        }
    }
    if max[0] == 0 {
        return None;
    }
    if !clear {
        return Some(p.clone());
    }
    let size = [max[0] - min[0], max[1] - min[1]];
    let part = image::imageops::crop_imm(&img, min[0], min[1], size[0], size[1]).to_image();
    let mut file = std::io::Cursor::new(Vec::new());
    part.write_to(&mut file, image::ImageFormat::Png).ok()?;
    // Where the part stands in the unit square of the whole picture.
    let unit = Xf::scale(f64::from(size[0]) / w, f64::from(size[1]) / h).then(Xf::translate(pt(f64::from(min[0]) / w, 1.0 - f64::from(max[1]) / h)));
    // A page is not cut. It gets the same outline, and shows only what is inside.
    let master = p.master.as_ref().map(|m| {
        let onto_page = m.place.inverse();
        let clip = area.iter().map(|a| a.iter().map(|q| onto_page.apply(pt(q.x / w, 1.0 - q.y / h))).collect()).collect();
        Master { place: m.place.then(unit.inverse()), clip, ..m.clone() }
    });
    Some(Picture { file: Arc::new(file.into_inner()), px: size, place: unit.then(p.place), master, ..p.clone() })
}

/// Where a level line runs inside of the outlines, from left to right.
fn spans(area: &[Poly], y: f64) -> Vec<(f64, f64)> {
    let crossing = |a: P2, b: P2| ((a.y <= y) != (b.y <= y)).then(|| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
    let mut out: Vec<(f64, f64)> = area
        .iter()
        .flat_map(|p| {
            let mut x: Vec<f64> = (0..p.len()).filter_map(|i| crossing(p[i], p[(i + 1) % p.len()])).collect();
            x.sort_by(f64::total_cmp);
            x.chunks_exact(2).map(|c| (c[0], c[1])).collect::<Vec<_>>()
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_ends_at_the_bleed() {
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(200, 100, image::Rgb([200, 30, 30])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        // 200 by 100 mm, one pixel for a millimetre.
        let p = Picture { name: "a".into(), file: Arc::new(png.into_inner()), px: [200, 100], place: Xf::scale(200.0, 100.0), back_side: false, master: None };
        let area = vec![vec![pt(20.0, 10.0), pt(80.0, 10.0), pt(80.0, 60.0), pt(50.0, 60.0), pt(50.0, 40.0), pt(20.0, 40.0)]];
        let c = cut_out(&p, &area).unwrap();
        assert_eq!(c.px, [240, 200]);
        for (unit, place) in [(pt(0.0, 0.0), pt(20.0, 10.0)), (pt(1.0, 1.0), pt(80.0, 60.0))] {
            assert!(c.place.apply(unit).dist(place) < 1e-6, "{:?}", c.place.apply(unit));
        }
        let img = image::load_from_memory(&c.file).unwrap().to_rgba8();
        // The corner that isn't part of the box is at the top left.
        assert_eq!(img.get_pixel(40, 20).0[3], 0);
        assert_eq!(img.get_pixel(160, 20).0, [200, 30, 30, 255]);
        assert_eq!(img.get_pixel(40, 120).0, [200, 30, 30, 255]);
        // A picture that lies next to the box is left out, and one inside stays as it is.
        assert!(cut_out(&p, &[vec![pt(300.0, 0.0), pt(310.0, 0.0), pt(310.0, 10.0)]]).is_none());
        let all = vec![vec![pt(-1.0, -1.0), pt(201.0, -1.0), pt(201.0, 101.0), pt(-1.0, 101.0)]];
        assert!(Arc::ptr_eq(&cut_out(&p, &all).unwrap().file, &p.file));
    }
}
