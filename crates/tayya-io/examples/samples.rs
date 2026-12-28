//! Writes a box with dimensions, text, codes, a glue zone and pictures in every format, and
//! reads files back: `samples out_dir` or `samples --read file...`.

use std::sync::Arc;
use tayya_geom::{pt, Curve, Xf};
use tayya_io::{clean_up, export, import, pdf_pages, Format, Options, Page};
use tayya_library::{designs, materials, open_design};
use tayya_model::project::DefCache;
use tayya_model::style::*;
use tayya_model::{Anchor, Code, CodeKind, Dim, DimKind, Geom, Layer, Object, Picture, Project};

fn object(style: StyleId, layer: Layer, geom: Geom) -> Object {
    Object { geom, layer, ..Object::curve(style, Curve::line(pt(0.0, 0.0), pt(0.0, 0.0))) }
}

fn picture(jpeg: bool) -> Picture {
    let img = image::RgbaImage::from_fn(240, 160, |x, y| {
        let far = (f64::from(x) - 120.0).hypot(f64::from(y) - 80.0);
        // A colour wheel with soft edges and a dark mark in the top left corner.
        let a = if jpeg { 255 } else { ((78.0 - far) * 12.0).clamp(0.0, 255.0) as u8 };
        if x < 30 && y < 30 {
            image::Rgba([20, 20, 60, 255])
        } else {
            image::Rgba([x as u8, (y * 3 / 2) as u8, 160, a])
        }
    });
    let mut file = std::io::Cursor::new(Vec::new());
    if jpeg {
        image::DynamicImage::ImageRgba8(img).to_rgb8().write_to(&mut file, image::ImageFormat::Jpeg).unwrap();
    } else {
        img.write_to(&mut file, image::ImageFormat::Png).unwrap();
    }
    Picture { name: "test".into(), file: Arc::new(file.into_inner()), px: [240, 160], place: Xf::ID, back_side: false, master: None }
}

/// A real box with everything on it that can be drawn.
fn everything(code: usize) -> (Project, Vec<Object>) {
    let (p, id) = open_design(&designs()[code], materials()[0].clone());
    let ev = p.evaluate(id, &mut DefCache::default());
    let b = ev.bbox();
    let mut v = ev.objects.clone();
    v.extend(ev.component_dims.iter().cloned());
    let c = b.center();
    let mut place = |jpeg: bool, m: Xf| v.push(object(PLOTTING, Layer::Artwork, Geom::Picture(Picture { place: m, ..picture(jpeg) })));
    place(false, Xf::scale(60.0, 40.0).then(Xf::rotate(0.3)).then(Xf::translate(c)));
    place(true, Xf::scale(45.0, 30.0).then(Xf::translate(c - pt(70.0, 10.0))));
    v.push(object(
        PLOTTING,
        Layer::Artwork,
        Geom::Code(Code { kind: CodeKind::Qr, at: c - pt(20.0, 60.0), size: 25.0, data: "https://example.com".into(), angle: 0.0 }),
    ));
    v.push(object(
        PLOTTING,
        Layer::Artwork,
        Geom::Code(Code { kind: CodeKind::Ean13, at: c + pt(20.0, -60.0), size: 37.0, data: "4006381333931".into(), angle: 0.0 }),
    ));
    v.push(object(
        ANNOTATION,
        Layer::Annotation,
        Geom::Text { at: b.min - pt(0.0, 12.0), height: 6.0, angle: 0.0, text: "Folding carton & Größe Ø 90° @ 100%".into() },
    ));
    v.push(object(
        ANNOTATION,
        Layer::Annotation,
        Geom::Text { at: b.min - pt(8.0, 0.0), height: 5.0, angle: std::f64::consts::FRAC_PI_2, text: "Upright (text)".into() },
    ));
    v.push(object(
        GLUE,
        Layer::Structural,
        Geom::Hatch {
            outline: vec![pt(b.min.x + 2.0, c.y - 20.0), pt(b.min.x + 14.0, c.y - 16.0), pt(b.min.x + 14.0, c.y + 16.0), pt(b.min.x + 2.0, c.y + 20.0)],
            angle_deg: 45.0,
            spacing: 2.0,
        },
    ));
    v.push(object(PLOTTING, Layer::Structural, Geom::Point(b.max)));
    let far = b.max + pt(15.0, 0.0);
    let circle = Curve::circle(far + pt(20.0, -20.0), 12.0);
    v.push(Object::curve(CUTTING, circle));
    v.push(Object::curve(PERFORATING, Curve::Bezier { p: [far, far + pt(40.0, 0.0), far + pt(0.0, 30.0), far + pt(40.0, 30.0)] }));
    let dim = |kind, place| object(DIMENSIONS, Layer::Dimensions, Geom::Dim(Dim { kind, place, label: String::new() }));
    v.push(dim(DimKind::Linear { a: Anchor::at(b.min), b: Anchor::at(pt(b.max.x, b.min.y)), dir_deg: 0.0 }, b.min - pt(0.0, 25.0)));
    v.push(dim(DimKind::Linear { a: Anchor::at(b.min), b: Anchor::at(pt(b.min.x, b.max.y)), dir_deg: 90.0 }, b.min - pt(25.0, 0.0)));
    v.push(dim(DimKind::Diameter { on: 0, curve: circle }, far + pt(34.0, -6.0)));
    v.push(dim(DimKind::Radius { on: 0, curve: circle }, far + pt(40.0, -26.0)));
    v.push(dim(
        DimKind::Angle { center: far - pt(0.0, 70.0), a: Anchor::at(far + pt(30.0, -70.0)), b: Anchor::at(far + pt(20.0, -40.0)) },
        far + pt(25.0, -60.0),
    ));
    (p, v)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--read") {
        for f in &args[1..] {
            let format = f.rsplit('.').next().and_then(Format::from_ext).expect("a known extension");
            match import(&std::fs::read(f).unwrap(), format, None) {
                Ok(i) => {
                    let mut styles: Vec<(StyleId, usize)> = Vec::new();
                    for o in &i.objects {
                        match styles.iter_mut().find(|s| s.0 == o.style) {
                            Some(s) => s.1 += 1,
                            None => styles.push((o.style, 1)),
                        }
                    }
                    let b = i.objects.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
                    println!(
                        "{f}: {} objects, {} after clean up, {:.2} x {:.2} mm, styles {styles:?}, {:?}",
                        i.objects.len(),
                        clean_up(i.objects.clone(), 0.05).len(),
                        b.w(),
                        b.h(),
                        i.notes
                    );
                }
                Err(e) => println!("{f}: {e}"),
            }
        }
        return;
    }
    let dir = std::path::PathBuf::from(args.first().map_or(".", String::as_str));
    std::fs::create_dir_all(&dir).unwrap();
    let (p, v) = everything(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0));
    let o = Options { title: "Sample (box)".into(), ..Default::default() };
    for f in Format::EXPORTS {
        let file = dir.join(format!("sample.{}", f.ext()));
        let t = std::time::Instant::now();
        let data = export(&p, &v, *f, &o).unwrap();
        println!("{} {} bytes, {:?}", file.display(), data.len(), t.elapsed());
        std::fs::write(file, data).unwrap();
    }
    let half: Vec<Object> = v.iter().flat_map(|o| o.transformed(&Xf::scale(0.5, 0.5).then(Xf::translate(pt(30.0, 40.0))))).collect();
    let pages = [Page { w: 297.0, h: 210.0, objects: half.clone() }, Page { w: 210.0, h: 297.0, objects: half }];
    std::fs::write(dir.join("pages.pdf"), pdf_pages(&p, &pages, &Options { scale: 0.5, ..o }).unwrap()).unwrap();
}
