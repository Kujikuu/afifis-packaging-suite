//! The print check on boxes with faults that were put there on purpose.

use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_io::preflight::{check, Flat, Kind, Report, BLEED};
use tayya_model::{style, Code, CodeKind, Geom, Object, Picture, Project};

/// A panel of 200 x 100 mm with a crease in the middle.
fn panel() -> Vec<Object> {
    let c = [pt(0.0, 0.0), pt(200.0, 0.0), pt(200.0, 100.0), pt(0.0, 100.0)];
    let mut out: Vec<Object> = (0..4).map(|i| Object::curve(style::CUTTING, Curve::line(c[i], c[(i + 1) % 4]))).collect();
    out.push(Object::curve(style::CREASING, Curve::line(pt(100.0, 0.0), pt(100.0, 100.0))));
    out
}

fn with(geom: Geom, id: u64) -> Object {
    Object { id, geom, ..Object::curve(style::CUTTING, Curve::line(pt(0.0, 0.0), pt(1.0, 0.0))) }
}

fn run(more: Vec<Object>) -> Report {
    let project = Project::default();
    let mut objects = panel();
    objects.extend(more);
    let outlines = [vec![pt(0.0, 0.0), pt(200.0, 0.0), pt(200.0, 100.0), pt(0.0, 100.0)]];
    check(&Flat { project: &project, objects: &objects, outlines: &outlines, glued: &[], bleed: BLEED })
}

fn kinds(r: &Report) -> Vec<Kind> {
    r.findings.iter().map(|f| f.kind).collect()
}

/// A picture in one colour over an area.
fn picture(area: BBox, dpi: f64) -> Object {
    let px = [(area.w() / 25.4 * dpi) as u32, (area.h() / 25.4 * dpi) as u32];
    let mut file = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(px[0], px[1], image::Rgb([200, 30, 40])).write_to(&mut file, image::ImageFormat::Png).unwrap();
    let place = Xf::scale(area.w(), area.h()).then(Xf::translate(area.min));
    with(Geom::Picture(Picture { name: "front.png".into(), file: file.into_inner().into(), px, place, back_side: false, master: None }), 7)
}

fn text(at: P2, height: f64, text: &str) -> Object {
    with(Geom::Text { at, height, angle: 0.0, text: text.into() }, 8)
}

/// A page of 206 x 106 mm that lies 3 mm past the panel on every side.
fn page(content: &str, resources: &str) -> Object {
    let (w, h) = (206.0 / 25.4 * 72.0, 106.0 / 25.4 * 72.0);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R /Resources << /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> {resources} >> >>"),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut file = b"%PDF-1.4\n".to_vec();
    let mut at = vec![];
    for (i, o) in objects.iter().enumerate() {
        at.push(file.len());
        file.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let start = file.len();
    file.extend(b"xref\n0 5\n0000000000 65535 f \n");
    at.iter().for_each(|a| file.extend(format!("{a:010} 00000 n \n").bytes()));
    file.extend(format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF").bytes());
    let mut p = tayya_io::art::read(&file, "pdf", "design.pdf").unwrap().picture;
    p.place = p.place.then(Xf::translate(pt(-3.0, -3.0)));
    with(Geom::Picture(p), 9)
}

/// Millimetres on the panel, in points on the page.
fn at(x: f64, y: f64) -> String {
    format!("{} {}", (x + 3.0) / 25.4 * 72.0, (y + 3.0) / 25.4 * 72.0)
}

#[test]
fn a_good_design_has_no_problems() {
    let r = run(vec![page(&format!("0.2 0 0 0 k 0 0 600 320 re f 0 0 0 1 k BT /F 12 Tf {} Td (Fresh coffee) Tj ET", at(20.0, 50.0)), "")]);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert_eq!(r.lines.len(), 1);
    assert_eq!(r.lines[0].text, "Fresh coffee");
    assert!((r.lines[0].size - 12.0).abs() < 0.1, "{}", r.lines[0].size);
    // The letters are where they are on the page.
    let b = BBox::of(r.lines[0].letters.iter().flatten().copied());
    assert!((b.min.x - 20.0).abs() < 0.6 && b.min.y > 49.0 && b.max.y < 54.0, "{b:?}");
    assert_eq!(r.inks, ["Cyan", "Magenta", "Yellow", "Black"]);
}

#[test]
fn print_that_stops_at_the_cut_is_found() {
    let whole = |more: f64| BBox { min: pt(-more, -more), max: pt(200.0 + more, 100.0 + more) };
    let r = run(vec![picture(whole(0.0), 300.0)]);
    let f = r.findings.iter().find(|f| f.kind == Kind::Bleed).expect("no bleed");
    assert!(f.serious && f.text.contains("stops at the cut"), "{}", f.text);
    // All four sides.
    let long: f64 = f.places.iter().flat_map(|p| p.windows(2)).map(|w| w[0].dist(w[1])).sum();
    assert!(long > 550.0, "{long}");
    let r = run(vec![picture(whole(1.5), 300.0)]);
    assert!(r.findings.iter().any(|f| f.kind == Kind::Bleed && (f.text.contains("1.4 mm") || f.text.contains("1.5 mm"))), "{:?}", r.findings);
    assert!(!kinds(&run(vec![picture(whole(3.0), 300.0)])).contains(&Kind::Bleed));
    // A picture in the middle needs none.
    assert!(!kinds(&run(vec![picture(BBox { min: pt(10.0, 10.0), max: pt(90.0, 90.0) }, 300.0)])).contains(&Kind::Bleed));
}

#[test]
fn blurred_pictures_are_found() {
    let area = BBox { min: pt(10.0, 10.0), max: pt(90.0, 90.0) };
    let blurred = |dpi: f64| run(vec![picture(area, dpi)]).findings.into_iter().find(|f| f.kind == Kind::Blurred);
    assert!(blurred(96.0).is_some_and(|f| f.serious && f.text.contains("96") || f.text.contains("95")));
    assert!(blurred(170.0).is_some_and(|f| !f.serious));
    assert!(blurred(300.0).is_none());
}

#[test]
fn text_on_folds_and_cuts_is_found() {
    assert_eq!(kinds(&run(vec![text(pt(80.0, 50.0), 8.0, "Fresh coffee")])), [Kind::TextOnCrease]);
    assert_eq!(kinds(&run(vec![text(pt(10.0, 1.0), 5.0, "Fresh coffee")])), [Kind::TextNearCut]);
    assert_eq!(kinds(&run(vec![text(pt(170.0, 50.0), 8.0, "Fresh coffee")])), [Kind::TextCut]);
    assert_eq!(kinds(&run(vec![text(pt(20.0, 50.0), 1.0, "Fresh coffee")])), [Kind::TextSmall]);
    // Beside the box it is only a note.
    assert!(run(vec![text(pt(20.0, 120.0), 5.0, "Job 12")]).findings.is_empty());
    let r = run(vec![page(&format!("0 g BT /F 24 Tf {} Td (Fresh coffee) Tj ET", at(80.0, 50.0)), "")]);
    assert_eq!(kinds(&r), [Kind::TextOnCrease]);
}

#[test]
fn codes_on_folds_are_found() {
    let code = |x: f64, y: f64, size: f64| with(Geom::Code(Code { kind: CodeKind::Ean13, at: pt(x, y), size, data: "6221234567891".into(), angle: 0.0 }), 5);
    assert!(run(vec![code(20.0, 30.0, 37.0)]).findings.is_empty());
    let r = run(vec![code(80.0, 30.0, 37.0)]);
    assert!(r.findings[0].serious && r.findings[0].text.contains("crease"), "{:?}", r.findings);
    assert!(run(vec![code(20.0, 1.0, 37.0)]).findings.iter().any(|f| f.kind == Kind::Code && !f.serious));
    // A barcode in a page is only bars.
    let bars = |x: f64| (0..30).map(|i| format!("{} {} 60 re ", at(x + f64::from(i), 30.0), if i % 3 == 0 { 1.8 } else { 0.9 })).collect::<String>();
    let on = run(vec![page(&format!("0 g {} f", bars(85.0)), "")]);
    assert!(on.findings.iter().any(|f| f.kind == Kind::Code && f.serious), "{:?}", on.findings);
    assert!(run(vec![page(&format!("0 g {} f", bars(20.0)), "")]).findings.is_empty());
}

#[test]
fn inks_are_named() {
    let ink = "/ColorSpace << /S [/Separation /PANTONE#20185#20C /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 0.8 0] /N 1 >>] >>";
    let r = run(vec![page("/S cs 1 scn 0 0 600 320 re f 1 0 0 rg 60 60 40 40 re f", ink)]);
    assert!(r.inks.contains(&"PANTONE 185 C".to_string()), "{:?}", r.inks);
    assert_eq!(kinds(&r), [Kind::Colors]);
}

#[test]
fn hair_lines_are_found() {
    let r = run(vec![page(&format!("0 G 0.1 w {} m {} l S", at(20.0, 20.0), at(60.0, 20.0)), "")]);
    assert_eq!(kinds(&r), [Kind::Thin]);
}
