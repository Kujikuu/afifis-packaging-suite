//! Real boxes and hand-written files, out and in again.

use std::sync::Arc;
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_io::*;
use tayya_library::{designs, materials, open_design};
use tayya_model::project::DefCache;
use tayya_model::style::*;
use tayya_model::{Anchor, Code, CodeKind, Dim, DimKind, Geom, Layer, Object, Picture, Project};

const VECTOR: [Format; 9] = [Format::Dxf, Format::Dwg, Format::Cf2, Format::Pdf, Format::Ai, Format::Eps, Format::Svg, Format::Hpgl, Format::Emf];

fn boxes(step: usize) -> Vec<(String, Project, Vec<Object>)> {
    let mut cache = DefCache::default();
    let mut out = Vec::new();
    for d in designs().iter().step_by(step) {
        let (p, id) = open_design(d, materials()[0].clone());
        let v = p.evaluate(id, &mut cache).objects;
        out.push((d.code.clone(), p, v));
    }
    out
}

fn bbox(v: &[Object]) -> BBox {
    v.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()))
}
fn curves(v: &[Object], s: StyleId) -> Vec<Curve> {
    v.iter().filter(|o| o.style == s).filter_map(|o| o.as_curve().copied()).collect()
}
fn length(v: &[Curve]) -> f64 {
    v.iter().map(Curve::len).sum()
}
fn object(style: StyleId, layer: Layer, geom: Geom) -> Object {
    Object { geom, layer, ..Object::curve(style, Curve::line(pt(0.0, 0.0), pt(0.0, 0.0))) }
}

/// Every point of `a` lies on `b`, style by style, and nothing is longer than before.
fn same_drawing(what: &str, a: &[Object], b: &[Object], tol: f64) {
    let shift = bbox(a).min - bbox(b).min;
    for s in system_styles() {
        let (ca, cb) = (curves(a, s.id), curves(b, s.id));
        let (la, lb) = (length(&ca), length(&cb));
        assert!((la - lb).abs() <= la * 0.002 + tol * 4.0, "{what} {}: {la} became {lb}", s.name);
        for c in &ca {
            for t in [0.0, 0.3, 0.5, 0.8, 1.0] {
                let p = c.at(t) - shift;
                let far = cb.iter().map(|q| q.nearest(p).1).fold(f64::INFINITY, f64::min);
                assert!(far <= tol, "{what} {}: {p:?} is {far} off", s.name);
            }
        }
    }
}

#[test]
fn boxes_come_back_the_same() {
    for (code, p, v) in boxes(3) {
        for f in VECTOR {
            let data = export(&p, &v, f, &Options::default()).unwrap();
            let back = import(&data, f, None).unwrap();
            // These know only the main styles.
            let mut v = v.clone();
            if matches!(f, Format::Cf2 | Format::Hpgl) {
                v.iter_mut().for_each(|o| {
                    o.style = match o.style {
                        REVERSE_CREASING => CREASING,
                        s @ (CUTTING | CREASING | PERFORATING | HALF_CUTTING | CUT_CREASE) => s,
                        _ => PLOTTING,
                    }
                });
            }
            // Plotter files have steps of 0.025 mm; the others are much finer.
            let tol = match f {
                Format::Hpgl => 0.045,
                Format::Cf2 | Format::Emf => 0.025,
                _ => 0.004,
            };
            same_drawing(&format!("{code} {f:?}"), &v, &back.objects, tol);
        }
    }
}

#[test]
fn inches_and_scale_keep_the_size() {
    let (_, p, v) = boxes(100).remove(0);
    let size = bbox(&v);
    for f in [Format::Dxf, Format::Cf2] {
        let data = export(&p, &v, f, &Options { inches: true, ..Default::default() }).unwrap();
        same_drawing("inches", &v, &import(&data, f, None).unwrap().objects, 0.03);
        assert!((bbox(&import(&data, f, Some(1.0)).unwrap().objects).w() - size.w() / 25.4).abs() < 0.01);
    }
    for f in VECTOR {
        let data = export(&p, &v, f, &Options { scale: 0.5, ..Default::default() }).unwrap();
        let b = bbox(&import(&data, f, None).unwrap().objects);
        assert!((b.w() - size.w() / 2.0).abs() < 0.06 && (b.h() - size.h() / 2.0).abs() < 0.06, "{f:?}: {b:?}");
    }
}

fn png() -> Picture {
    let img = image::RgbaImage::from_fn(20, 10, |x, _| image::Rgba([200, 30, 30, if x < 10 { 255 } else { 0 }]));
    let mut file = std::io::Cursor::new(Vec::new());
    img.write_to(&mut file, image::ImageFormat::Png).unwrap();
    let place = Xf::scale(40.0, 20.0).then(Xf::translate(pt(10.0, 10.0)));
    Picture { name: "p".into(), file: Arc::new(file.into_inner()), px: [20, 10], place, back_side: false, master: None }
}

/// One of every kind of object.
fn everything() -> Vec<Object> {
    let circle = Curve::circle(pt(80.0, 60.0), 10.0);
    let dim = |kind, place| object(DIMENSIONS, Layer::Dimensions, Geom::Dim(Dim { kind, place, label: String::new() }));
    vec![
        Object::curve(CUTTING, Curve::line(pt(0.0, 0.0), pt(100.0, 0.0))),
        Object::curve(CUTTING, circle),
        Object::curve(PERFORATING, Curve::Bezier { p: [pt(0.0, 50.0), pt(40.0, 50.0), pt(0.0, 90.0), pt(40.0, 90.0)] }),
        object(PLOTTING, Layer::Structural, Geom::Point(pt(5.0, 5.0))),
        object(ANNOTATION, Layer::Annotation, Geom::Text { at: pt(0.0, 30.0), height: 5.0, angle: 0.5, text: "Top <&> سطح".into() }),
        object(PLOTTING, Layer::Artwork, Geom::Picture(png())),
        object(PLOTTING, Layer::Artwork, Geom::Code(Code { kind: CodeKind::Qr, at: pt(60.0, 10.0), size: 21.0, data: "A".into(), angle: 0.0 })),
        object(PLOTTING, Layer::Artwork, Geom::Code(Code { kind: CodeKind::Ean13, at: pt(60.0, 80.0), size: 30.0, data: "wrong".into(), angle: 0.0 })),
        object(GLUE, Layer::Structural, Geom::Hatch { outline: vec![pt(0.0, 100.0), pt(20.0, 100.0), pt(20.0, 110.0)], angle_deg: 45.0, spacing: 2.0 }),
        dim(DimKind::Linear { a: Anchor::at(pt(0.0, 0.0)), b: Anchor::at(pt(100.0, 0.0)), dir_deg: 0.0 }, pt(50.0, -10.0)),
        dim(DimKind::Diameter { on: 0, curve: circle }, pt(100.0, 70.0)),
        dim(DimKind::Radius { on: 0, curve: circle }, pt(100.0, 50.0)),
        dim(DimKind::Angle { center: pt(0.0, 0.0), a: Anchor::at(pt(10.0, 0.0)), b: Anchor::at(pt(0.0, 10.0)) }, pt(8.0, 8.0)),
    ]
}

#[test]
fn every_kind_of_object_can_be_written() {
    let p = Project::default();
    let all = everything();
    for f in Format::EXPORTS {
        assert!(export(&p, &all, *f, &Options::default()).unwrap().len() > 500, "{f:?}");
        // Each one alone, too.
        for o in &all {
            let _ = export(&p, std::slice::from_ref(o), *f, &Options::default());
        }
    }
    for f in Format::IMPORTS.iter().filter(|f| **f != Format::GCode) {
        let back = import(&export(&p, &all, *f, &Options::default()).unwrap(), *f, None).unwrap();
        assert!(back.objects.iter().all(|o| o.id == 0));
        assert!(back.objects.iter().any(|o| o.style == DIMENSIONS && o.layer == Layer::Dimensions), "{f:?}");
    }
}

#[test]
fn options_leave_things_out() {
    let mut p = Project::default();
    let all = everything();
    let svg = |p: &Project, o: &Options| String::from_utf8(export(p, &all, Format::Svg, o).unwrap()).unwrap();
    let full = svg(&p, &Options::default());
    assert!(
        full.contains("id=\"Dimensions\"")
            && full.contains("<image")
            && full.contains(">100</text>")
            && full.contains(">Ø20</text>")
            && full.contains(">R10</text>")
            && full.contains(">90°</text>")
    );
    let o = Options { dims: false, artwork: false, ..Default::default() };
    let less = svg(&p, &o);
    assert!(!less.contains("Dimensions") && !less.contains("<image") && !less.contains("Artwork"));
    p.styles.iter_mut().find(|s| s.id == GLUE).unwrap().visible = false;
    p.hidden_layers.push(Layer::Annotation);
    let hidden = svg(&p, &o);
    assert!(!hidden.contains("Glue") && !hidden.contains("<text"));
    assert!(export(&p, &[], Format::Pdf, &o).unwrap_err().contains("nothing"));
    assert_eq!((pictures_left_out(&all, Format::Dxf), pictures_left_out(&all, Format::Pdf)), (1, 0));
}

#[test]
fn text_and_pictures_come_back() {
    let p = Project::default();
    let all = everything();
    for f in [Format::Dxf, Format::Cf2, Format::Svg] {
        let back = import(&export(&p, &all, f, &Options::default()).unwrap(), f, None).unwrap().objects;
        let found = back.iter().find_map(|o| match &o.geom {
            Geom::Text { at, height, angle, text } if o.style == ANNOTATION => Some((*at, *height, *angle, text.clone())),
            _ => None,
        });
        let (at, height, angle, text) = found.unwrap();
        assert_eq!(text, "Top <&> سطح", "{f:?}");
        assert!((height - 5.0).abs() < 0.01 && (angle - 0.5).abs() < 1e-3, "{f:?} {height} {angle}");
        if f != Format::Svg {
            assert!(at.near(pt(0.0, 30.0), 0.01), "{f:?} {at:?}");
        }
    }
    let back = import(&export(&p, &all, Format::Svg, &Options::default()).unwrap(), Format::Svg, None).unwrap().objects;
    let pic = back.iter().find_map(|o| if let Geom::Picture(p) = &o.geom { Some(p.clone()) } else { None }).unwrap();
    assert_eq!((pic.px, pic.file), ([20, 10], png().file));
    let size = pic.place.apply_vec(pt(1.0, 0.0)).len();
    assert!((size - 40.0).abs() < 1e-6 && !pic.place.flips());
}

#[test]
fn pixels_are_where_they_should_be() {
    let p = Project::default();
    let v = vec![Object::curve(CUTTING, Curve::line(pt(0.0, 0.0), pt(50.0, 0.0))), object(PLOTTING, Layer::Artwork, Geom::Picture(png()))];
    let o = Options { dpi: 254.0, ..Default::default() };
    let img = image::load_from_memory(&export(&p, &v, Format::Png, &o).unwrap()).unwrap().to_rgb8();
    let k = 10.0;
    // The upper left corner of the sheet: 5 mm more than the drawing, and half the line's width on the left.
    let at = |x: f64, y: f64| img.get_pixel(((x + 5.175) * k) as u32, ((30.0 + 5.0 - y) * k) as u32).0;
    assert_eq!(at(25.0, 0.0), [226, 0, 26]);
    assert_eq!(at(25.0, 2.0), [255, 255, 255]);
    assert_eq!(at(15.0, 20.0), [200, 30, 30]);
    assert_eq!(at(45.0, 20.0), [255, 255, 255]);
    let jpg = image::load_from_memory(&export(&p, &v, Format::Jpeg, &o).unwrap()).unwrap();
    assert_eq!((jpg.width(), jpg.height()), img.dimensions());
    assert!(export(&p, &v, Format::Png, &Options { dpi: 1e6, ..o.clone() }).unwrap_err().contains("too large"));
    assert!(export(&p, &v, Format::Png, &Options { dpi: 0.0, ..o }).is_err());
}

#[test]
fn many_pages() {
    let p = Project::default();
    let half = |o: &Object| o.transformed(&Xf::scale(0.5, 0.5));
    let page = Page { w: 210.0, h: 297.0, objects: everything().iter().flat_map(half).collect() };
    let pdf = pdf_pages(&p, &[page.clone(), page], &Options { scale: 0.5, ..Default::default() }).unwrap();
    let back = import(&pdf, Format::Pdf, None).unwrap();
    assert!(back.notes.iter().any(|n| n.contains("2 pages")), "{:?}", back.notes);
    assert!(curves(&back.objects, CUTTING).iter().any(|c| c.start().near(pt(0.0, 0.0), 0.01) && c.end().near(pt(50.0, 0.0), 0.01)));
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 595.27559 841.88976]"));
}

fn dxf(body: &str) -> Vec<u8> {
    let head = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
        0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n\
        0\nLAYER\n2\nCREASE\n70\n0\n62\n7\n6\nCONTINUOUS\n0\nLAYER\n2\nA1\n70\n0\n62\n1\n6\nCONTINUOUS\n0\nLAYER\n2\nOFF\n70\n0\n62\n-3\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n\
        0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nHOLE\n10\n1\n20\n0\n0\nCIRCLE\n8\n0\n10\n1\n20\n0\n40\n2\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
    format!("{head}{body}0\nENDSEC\n0\nEOF\n").into_bytes()
}

#[test]
fn hand_written_dxf() {
    let r = import(
        &dxf("0\nLINE\n8\nCREASE\n10\n0\n20\n0\n11\n10\n21\n0\n\
              0\nLINE\n8\nOFF\n10\n0\n20\n0\n11\n10\n21\n0\n\
              0\nLINE\n8\nX\n62\n5\n10\n0\n20\n5\n11\n10\n21\n5\n\
              0\nLINE\n8\nX\n6\nHIDDEN2\n10\n0\n20\n5\n11\n10\n21\n5\n\
              0\nLWPOLYLINE\n8\nA1\n90\n3\n70\n1\n10\n0\n20\n0\n42\n1\n10\n10\n20\n0\n10\n10\n20\n10\n\
              0\nINSERT\n8\nA1\n2\nHOLE\n10\n50\n20\n0\n41\n2\n42\n2\n50\n90\n70\n3\n44\n10\n\
              0\nARC\n8\nA1\n10\n-20\n20\n0\n40\n5\n50\n0\n51\n90\n230\n-1\n\
              0\nELLIPSE\n8\nA1\n10\n0\n20\n100\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307\n\
              0\nMTEXT\n8\nNOTES\n10\n0\n20\n50\n40\n3\n71\n1\n1\n{\\fArial;One}\\PTwo\n\
              0\nHATCH\n8\nA1\n"),
        Format::Dxf,
        None,
    )
    .unwrap();
    let crease = curves(&r.objects, CREASING);
    assert_eq!(crease.len(), 3);
    let cut = curves(&r.objects, CUTTING);
    // A half circle from (0,0) to (10,0) that hangs below.
    assert!(cut[0].mid().near(pt(5.0, -5.0), 1e-9), "{:?}", cut[0].mid());
    // Three holes, twice as large, going up because the row is turned.
    let holes: Vec<P2> =
        cut.iter().filter_map(|c| if let Curve::Arc { c, r, sweep, .. } = c { (*r == 4.0 && *sweep > 6.0).then_some(*c) } else { None }).collect();
    assert_eq!(holes.len(), 3);
    assert!(holes[0].near(pt(50.0, 0.0), 1e-9) && holes[2].near(pt(50.0, 20.0), 1e-9), "{holes:?}");
    // Seen from behind: the arc is at x = 20 and on its left side.
    assert!(cut.iter().any(|c| c.mid().near(pt(20.0 - 5.0 * 0.5f64.sqrt(), 5.0 * 0.5f64.sqrt()), 1e-6)));
    let texts: Vec<&str> = r.objects.iter().filter_map(|o| if let Geom::Text { text, .. } = &o.geom { Some(text.as_str()) } else { None }).collect();
    assert_eq!(texts, ["One", "Two"]);
    assert!(r.notes.iter().any(|n| n.contains("OFF")) && r.notes.iter().any(|n| n.contains("solid fill")), "{:?}", r.notes);
}

#[test]
fn hand_written_cf2() {
    let file = "$BOF\nV2\nORDER\nEND\nMAIN,BOX\nUI\nLL,0,0\nUR,2,2\nSCALE,1,1\nL,2,1,0,0,0,1,0,2,0.1\nA,2,2,0,1,0,0,1,0,0,1,0,0\nA,2,1,0,1,0,1,0,0,0,-1,0,0\nT,1,46,0,0,1,90,0.2,0.1\n25.4\nC,PART,1,1,90,1,1\nL,2,77,0,0,0,1,1,0,0\nEND\n\
                SUB,PART\nUI\nL,2,3,0,0,0,1,0,0,0\nEND\n$EOF\n";
    let r = import(file.as_bytes(), Format::Cf2, None).unwrap();
    assert!(curves(&r.objects, PERFORATING)[0].end().near(pt(25.4, 50.8), 1e-6));
    assert!(curves(&r.objects, CREASING)[0].mid().near(P2::polar(25.4, std::f64::consts::FRAC_PI_4), 1e-6));
    assert!(curves(&r.objects, CUTTING).iter().any(Curve::is_closed));
    assert!(r.objects.iter().any(|o| o.style == DIMENSIONS && matches!(&o.geom, Geom::Text { text, .. } if text == "25.4")));
    assert!(r.notes.iter().any(|n| n.contains("bridges")) && r.notes.iter().any(|n| n.contains("77")), "{:?}", r.notes);
}

#[test]
fn hand_written_svg() {
    let file = "<svg xmlns='http://www.w3.org/2000/svg' width='100mm' height='50mm' viewBox='0 0 200 100'>\
        <style>.st0{fill:none;stroke:#0000FF;} </style><defs><g id='hole'><circle r='10'/></g></defs>\
        <g id='Cut_x20_lines' stroke='black' fill='none'><rect x='20' y='20' width='40' height='20' rx='5'/><use href='#hole' transform='translate(100 50) scale(2)'/></g>\
        <path class='st0' d='M0,0 h100 v50 A50 50 0 0 1 50 100 z'/><line x1='0' y1='0' x2='10' y2='0' style='stroke:rgb(255,0,0)'/>\
        <path d='M0 0H9V9z'/><g display='none'><line x2='5' stroke='red'/></g><text x='10' y='90' font-size='10'>Hi <tspan>there</tspan></text></svg>";
    let r = import(file.as_bytes(), Format::Svg, None).unwrap();
    let cut = curves(&r.objects, CUTTING);
    assert_eq!(cut.len(), 8 + 1 + 1);
    assert!(cut.iter().any(|c| matches!(c, Curve::Arc { c, r, .. } if c.near(pt(50.0, 25.0), 1e-9) && (*r - 10.0).abs() < 1e-9)));
    assert!(cut.iter().any(|c| matches!(c, Curve::Arc { r, sweep, .. } if (*r - 2.5).abs() < 1e-9 && sweep.abs() < 1.6)));
    let crease = curves(&r.objects, CREASING);
    assert_eq!(crease.len(), 4);
    assert!(crease[0].start().near(pt(0.0, 50.0), 1e-9) && crease[2].mid().near(pt(25.0 + 25.0 * 0.5f64.sqrt(), 25.0 - 25.0 * 0.5f64.sqrt()), 1e-6));
    assert!(r.objects.iter().any(|o| matches!(&o.geom, Geom::Text { text, at, .. } if text == "Hi there" && at.near(pt(5.0, 5.0), 1e-9))));
    // No unit at all: pixels, except for Illustrator, which means points.
    let size = |s: &str| bbox(&import(s.as_bytes(), Format::Svg, None).unwrap().objects).w();
    assert!((size("<svg><line x2='96' stroke='red'/></svg>") - 25.4).abs() < 1e-9);
    assert!((size("<!-- Generator: Adobe Illustrator 27 --><svg viewBox='0 0 72 72'><line x2='72' stroke='red'/></svg>") - 25.4).abs() < 1e-9);
}

#[test]
fn hand_written_hpgl() {
    let r = import(
        b"\x1b%-1BIN;SP1;PU0,0;PD400,0,400,400;PU;SP2;PA0,0;PD;PR0,400;PU;PA800,0;SP3;CI100;PA0,0;PD;AA200,0,-180;PU;LBhello\x03;PA0,0PD40-40;",
        Format::Hpgl,
        None,
    )
    .unwrap();
    assert_eq!(curves(&r.objects, CUTTING).len(), 2);
    assert!(curves(&r.objects, CREASING)[0].end().near(pt(0.0, 10.0), 1e-9));
    let perf = curves(&r.objects, PERFORATING);
    assert!(matches!(perf[0], Curve::Arc { r, .. } if (r - 2.5).abs() < 1e-9));
    assert!(perf[1].end().near(pt(10.0, 0.0), 1e-9) && perf[1].mid().near(pt(5.0, 5.0), 1e-9));
    assert!(perf[2].end().near(pt(1.0, -1.0), 1e-9));
    assert!(r.notes.iter().any(|n| n.contains("text")));
    // Packed movements: "<" lifts the pen, "=" is a place; 40 is 80 doubled, and 80 = 16 + 1 * 64.
    let packed = [b"IN;SP1;PE<=".as_slice(), &[191, 191], &[63 + 16, 191 + 1, 191], b";"].concat();
    assert!(curves(&import(&packed, Format::Hpgl, None).unwrap().objects, CUTTING)[0].end().near(pt(1.0, 0.0), 1e-9));
    // User numbers.
    let r = import(b"IN;IP0,0,4000,4000;SC0,10,0,10;SP1;PU0,0;PD10,5;", Format::Hpgl, None).unwrap();
    assert!(curves(&r.objects, CUTTING)[0].end().near(pt(100.0, 50.0), 1e-9));
}

fn small_pdf(content: &str, extra: &str, more: &str) -> Vec<u8> {
    format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R {extra} >> endobj\n2 0 obj << /Type /Pages /Count 1 /Kids [3 0 R] /MediaBox [10 10 210 110] >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /Contents [4 0 R] /Resources << /ColorSpace << /S [/Separation /Dieline /DeviceCMYK 9 0 R] >> /Properties << /L 7 0 R /H 8 0 R >> /XObject << /F 5 0 R >> >> >> endobj\n\
         4 0 obj << /Length 9999 >> stream\n{content}\nendstream endobj\n\
         5 0 obj << /Subtype /Form /Matrix [2 0 0 2 0 0] /Length 6 0 R >> stream\n0 1 0 RG 0 0 m 36 0 l S q\nendstream endobj\n6 0 obj 26 endobj\n\
         7 0 obj << /Type /OCG /Name (Perforation) >> endobj\n8 0 obj << /Type /OCG /Name (Hidden) >> endobj\n\
         9 0 obj << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 0 0] /N 1 >> endobj\n{more}\ntrailer << /Root 1 0 R >>\n"
    )
    .into_bytes()
}

#[test]
fn hand_written_pdf_without_tables() {
    let content = "/S CS 1 SCN 10 10 72 72 re S q 1 0 0 1 10 10 cm /F Do Q /OC /L BDC 0 G 10 10 m 10 46 46 46 46 10 c 20 20 30 10 v h s EMC \
                   /OC /H BDC 0 0 m 9 9 l S EMC BI /W 1 /H 1 ID \x01EI EI 0 0 m 5 5 l n BT (words) Tj ET 1 0 0 rg 0 0 5 5 re f";
    let r = import(&small_pdf(content, "/OCProperties << /OCGs [7 0 R 8 0 R] /D << /OFF [8 0 R] >> >>", ""), Format::Pdf, None).unwrap();
    let cut = curves(&r.objects, CUTTING);
    assert_eq!(cut.len(), 4);
    assert!(cut[0].start().near(pt(0.0, 0.0), 1e-9) && cut[0].end().near(pt(25.4, 0.0), 1e-9));
    assert!(curves(&r.objects, CREASING)[0].end().near(pt(25.4, 0.0), 1e-9), "{:?}", curves(&r.objects, CREASING));
    assert_eq!(curves(&r.objects, PERFORATING).len(), 3);
    for word in ["hidden layer", "picture", "1 text", "filled shape"] {
        assert!(r.notes.iter().any(|n| n.contains(word)), "{word}: {:?}", r.notes);
    }
    let locked = import(&small_pdf(content, "", "trailer << /Encrypt << /Filter /Standard >> >>"), Format::Pdf, None);
    assert!(locked.unwrap_err().contains("protected"));
}

#[test]
fn a_cut_off_pdf_still_gives_its_lines() {
    let (_, p, v) = boxes(100).remove(0);
    let pdf = export(&p, &v, Format::Pdf, &Options::default()).unwrap();
    let end = pdf.windows(12).position(|w| w == b"/Type /Pages").unwrap() - 25;
    let r = import(&pdf[..end], Format::Pdf, None).unwrap();
    assert!(!curves(&r.objects, CUTTING).is_empty());
    assert!(r.notes.iter().any(|n| n.contains("damaged")));
}

#[test]
fn clean_up_after_a_plotter_file() {
    let (_, p, v) = boxes(100).remove(0);
    let back = import(&export(&p, &v, Format::Hpgl, &Options::default()).unwrap(), Format::Hpgl, None).unwrap().objects;
    let clean = clean_up(back.clone(), 0.05);
    assert!(clean.len() <= back.len() && clean.len() <= v.len() + 2, "{} {} {}", v.len(), back.len(), clean.len());
    same_drawing("clean", &v, &clean, 0.09);
}

#[test]
fn broken_files_give_an_error_and_never_panic() {
    for f in Format::IMPORTS {
        for junk in [b"".as_slice(), b"hello world", b"\x00\xff\xfe\x80\x01", "é\u{202e}é".as_bytes()] {
            assert!(import(junk, *f, None).is_err(), "{f:?} {junk:?}");
        }
    }
    assert!(import(b"AutoCAD Binary DXF\r\n\x1a\x00", Format::Dxf, None).is_err());
    assert!(import(b"x", Format::Png, None).is_err());
    // Good files, damaged in many places.
    let p = Project::default();
    let mut dice = 12345u32;
    let mut roll = move |n: usize| {
        dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (dice >> 8) as usize % n
    };
    for f in Format::IMPORTS {
        let made = if *f == Format::GCode {
            Ok(b"G21\nG0 X1 Y2\nG1 X5\n(Knife)\nG3 X9 Y9 I4 J4\nG2 X1 R9\n".repeat(20))
        } else {
            export(&p, &everything(), *f, &Options::default())
        };
        let good = made.unwrap();
        for _ in 0..150 {
            let mut bad = good.clone();
            match roll(3) {
                0 => bad.truncate(roll(good.len())),
                1 => (0..1 + roll(20)).for_each(|_| {
                    let i = roll(good.len());
                    bad[i] = roll(256) as u8
                }),
                _ => {
                    let i = roll(good.len());
                    bad.drain(i..(i + roll(400)).min(good.len()));
                }
            }
            let _ = import(&bad, *f, None);
        }
    }
}

#[test]
fn a_block_bomb_ends() {
    let mut s = String::from("0\nSECTION\n2\nBLOCKS\n");
    for i in 0..30 {
        s += &format!("0\nBLOCK\n2\nB{i}\n");
        for _ in 0..10 {
            s += &format!("0\nINSERT\n8\n0\n2\nB{}\n", i + 1);
        }
        s += "0\nENDBLK\n";
    }
    s += "0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\nB0\n0\nENDSEC\n0\nEOF\n";
    assert!(import(s.as_bytes(), Format::Dxf, None).is_err());
}

/// A machine file from this program and one from another, with inches, steps and arcs by radius.
#[test]
fn g_code_becomes_lines_again() {
    let text = "G21 G90\n(Crease wheel)\nG0 X0 Y0\nG1 X10 Y0 F600\n(Cutting knife)\nG3 X20 Y10 I0 J10\nG2 X30 Y0 R10\nG91\nG1 X5\nG20\nX1 ; one inch\nM30";
    let r = import(text.as_bytes(), Format::GCode, None).unwrap();
    assert_eq!(curves(&r.objects, CREASING).len(), 1);
    let cut = curves(&r.objects, CUTTING);
    assert_eq!(cut.len(), 4);
    assert!(cut[0].mid().near(pt(10.0 + 10.0 * 0.5f64.sqrt(), 10.0 - 10.0 * 0.5f64.sqrt()), 1e-6), "{:?}", cut[0]);
    assert!(cut[1].mid().near(pt(20.0 + 10.0 * 0.5f64.sqrt(), 10.0 * 0.5f64.sqrt()), 1e-6), "{:?}", cut[1]);
    assert!(cut[3].end().near(pt(35.0 + 25.4, 0.0), 1e-6), "{:?}", cut[3]);
}

/// Whoever makes the embossing tool gets every dot as a circle in its real size, and only on request.
#[test]
fn braille_goes_out_as_circles_on_its_own_layer() {
    let p = Project::default();
    let code = Code { kind: CodeKind::Braille, at: pt(20.0, 20.0), size: 2.5, data: "Panadol 500".into(), angle: 0.0 };
    let tayya_model::Marks::Dots(dots, r) = code.marks().unwrap() else { panic!() };
    let all = [object(CUTTING, Layer::Structural, Geom::Curve(Curve::line(pt(0.0, 0.0), pt(90.0, 0.0)))), object(BRAILLE, Layer::Artwork, Geom::Code(code))];
    let die = Options { artwork: false, ..Default::default() };
    let tool = Options { braille: true, ..die.clone() };
    for f in [Format::Dxf, Format::Dwg] {
        let circles = |o: &Options| {
            let back = import(&export(&p, &all, f, o).unwrap(), f, None).unwrap().objects;
            back.iter().filter_map(|o| if let Some(Curve::Arc { c, r, .. }) = o.as_curve() { Some((*c, *r)) } else { None }).collect::<Vec<_>>()
        };
        assert!(circles(&die).is_empty(), "the die maker doesn't get the dots");
        let got = circles(&tool);
        assert_eq!(got.len(), dots.len());
        assert!((got[0].1 - r).abs() < 1e-4 && (r - 0.8).abs() < 0.05, "{r}");
        // The same distances as in the drawing.
        let far = |v: &[P2]| v.iter().map(|q| q.dist(v[0])).fold(0.0, f64::max);
        assert!((far(&got.iter().map(|g| g.0).collect::<Vec<_>>()) - far(&dots)).abs() < 1e-3);
    }
    let svg = |o: &Options| String::from_utf8(export(&p, &all, Format::Svg, o).unwrap()).unwrap();
    assert!(svg(&Options::default()).contains("Braille") && !svg(&die).contains("Braille"));
}

/// A page as designers send it: with bleed, a spot ink, real text and a layer that is off.
fn design_page() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> >> >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 3 0 R] /MediaBox [0 0 400 300] >>",
        "<< /Type /Page /Parent 2 0 R /BleedBox [20 10 380 290] /TrimBox [30 20 370 280] /Contents 4 0 R /Resources << /Font << /F 5 0 R >> \
         /ColorSpace << /Gold [/Separation /PANTONE#20871#20C /DeviceCMYK 7 0 R] >> /Properties << /Off 6 0 R >> >> >>",
        "<< /Length 151 >>\nstream\n/Gold cs 1 scn 0 0 200 300 re f 0 0 0 1 k BT /F 40 Tf 60 200 Td (Olive oil) Tj ET /OC /Off BDC 1 0 0 rg 200 0 200 300 re f EMC\nendstream",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
        "<< /Type /OCG /Name (Guides) >>",
        "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0.2 0.25 0.6 0.25] /N 1 >>",
    ];
    let body: String = objects.iter().enumerate().map(|(i, o)| format!("{} 0 obj\n{o}\nendobj\n", i + 1)).collect();
    format!("%PDF-1.6\n{body}trailer\n<< /Root 1 0 R >>\n").into_bytes()
}

#[test]
fn a_design_page_becomes_a_picture_and_stays_a_page() {
    const PT: f64 = 25.4 / 72.0;
    let art = tayya_io::art::read(&design_page(), "pdf", "oil.pdf").unwrap();
    let m = art.picture.master.clone().unwrap();
    assert_eq!(art.pages, 2);
    assert!((m.size.x - 360.0 * PT).abs() < 1e-3 && (m.size.y - 280.0 * PT).abs() < 1e-3, "{:?}", m.size);
    assert!((m.trim.min.x - 10.0 * PT).abs() < 1e-3 && (m.trim.max.y - 270.0 * PT).abs() < 1e-3, "{:?}", m.trim);

    let screen = image::load_from_memory(&art.picture.file).unwrap().to_rgba8();
    let at = |x: f64, y: f64| screen.get_pixel((x * f64::from(screen.width())) as u32, (y * f64::from(screen.height())) as u32).0;
    let gold = at(0.02, 0.98);
    assert!(gold[3] == 255 && gold[0] > gold[2] + 40, "{gold:?}");
    assert_eq!(at(0.9, 0.5)[3], 0, "the layer that is off shows, or empty paper is not clear");

    // The print file has the page itself.
    let o = object(PLOTTING, Layer::Artwork, Geom::Picture(art.picture));
    let pdf = export(&Project::default(), &[o], Format::Pdf, &Options::default()).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/PANTONE#20871#20C") && text.contains("/Subtype /Form") && text.contains("/Helvetica-Bold"));
    assert!(!text.contains("/Subtype /Image"));
}

#[test]
fn an_svg_design_has_its_own_size() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="40mm" viewBox="0 0 80 40"><rect width="40" height="40" fill="#f00"/></svg>"##;
    let art = tayya_io::art::read(svg.as_bytes(), "svg", "a.svg").unwrap();
    let size = art.picture.master.unwrap().size;
    assert!((size.x - 80.0).abs() < 1e-3 && (size.y - 40.0).abs() < 1e-3, "{size:?}");
    let screen = image::load_from_memory(&art.picture.file).unwrap().to_rgba8();
    assert_eq!(screen.get_pixel(screen.width() / 4, screen.height() / 2).0, [255, 0, 0, 255]);
    assert_eq!(screen.get_pixel(screen.width() * 3 / 4, screen.height() / 2).0[3], 0);
}

#[test]
fn designs_that_cant_be_read_are_told() {
    assert!(tayya_io::art::read(b"%!PS-Adobe-3.0 EPSF-3.0", "ai", "a").is_err_and(|e| e.contains("PDF Compatible")));
    assert!(tayya_io::art::read(b"<svg", "svg", "a").is_err());
    let page = design_page();
    for n in (0..page.len()).step_by(97) {
        let _ = tayya_io::art::read(&page[..n], "pdf", "a");
    }
}
