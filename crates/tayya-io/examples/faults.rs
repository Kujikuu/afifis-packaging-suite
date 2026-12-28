//! Writes a project whose artwork has faults on purpose, to look at the print check:
//! `cargo run -p tayya-io --example faults -- folder`
use tayya_geom::{pt, BBox, Xf, P2};
use tayya_library::*;
use tayya_model::{project::DefCache, style, Geom, Object, Picture};

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let d = designs().iter().find(|d| d.code.starts_with("A20.20")).expect("tuck end box");
    let board = materials().into_iter().find(|m| !m.is_corrugated()).unwrap();
    let (mut p, id) = open_design(d, board);
    let ev = p.evaluate(id, &mut DefCache::default());
    let lines: Vec<&Object> = ev.objects.iter().filter(|o| p.style(o.style).process.is_structural()).collect();
    let b = lines.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    let k = 72.0 / 25.4;
    let at = |q: P2| format!("{:.2} {:.2}", (q.x - b.min.x) * k, (q.y - b.min.y) * k);
    // The middle of the front, of a side and of the back.
    let sides = [pt(35.0, 60.0), pt(92.0, 60.0), pt(150.0, 60.0)];
    let mut page = format!("0.55 0.1 0.75 0.05 k 0 0 {} {} re f\n", b.w() * k, b.h() * k);
    let mut text = |q: P2, size: f64, words: &str| page += &format!("0 0 0 0 k BT /F {size} Tf {} Td ({words}) Tj ET\n", at(q));
    text(sides[0] + pt(-25.0, 20.0), 26.0, "Garden Tea");
    text(sides[0] + pt(-18.0, 8.0), 10.0, "20 bags of green tea");
    text(sides[1] + pt(-40.0, 0.0), 14.0, "Fresh every morning");
    text(sides[0] + pt(-20.0, -58.0), 3.5, "Ingredients: green tea, mint leaves, lemon grass");
    let (w, h) = (b.w() * k, b.h() * k);
    let parts = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R /Resources << /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> >> >> >>"),
        format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()),
    ];
    let mut file = b"%PDF-1.4\n".to_vec();
    let mut starts = vec![];
    for (i, o) in parts.iter().enumerate() {
        starts.push(file.len());
        file.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let start = file.len();
    file.extend(b"xref\n0 5\n0000000000 65535 f \n");
    starts.iter().for_each(|a| file.extend(format!("{a:010} 00000 n \n").bytes()));
    file.extend(format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF").bytes());
    std::fs::write(folder.join("garden-tea.pdf"), &file).unwrap();
    let art = tayya_io::art::read(&file, "pdf", "garden-tea.pdf").unwrap().picture;
    // A picture with too few pixels.
    let small = image::RgbImage::from_fn(90, 60, |x, y| image::Rgb([200, (x * 2) as u8, (y * 3) as u8]));
    let mut png = std::io::Cursor::new(vec![]);
    small.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let place = Xf::scale(36.0, 24.0).then(Xf::translate(sides[2] - pt(18.0, -8.0)));
    let photo = Picture { name: "leaves.png".into(), file: png.into_inner().into(), px: [90, 60], place, back_side: false, master: None };
    let one = p.one_up_mut(id).unwrap();
    for (i, mut a) in [art, photo].into_iter().enumerate() {
        if i == 0 {
            a.place = a.place.then(Xf::translate(b.min));
        }
        let mut o = Object::curve(style::CUTTING, tayya_geom::Curve::line(b.min, b.max));
        (o.id, o.geom) = (9001 + i as u64, Geom::Picture(a));
        one.free.push(o);
    }
    p.name = "Garden tea".into();
    std::fs::write(folder.join("garden-tea.afbox"), p.to_file().unwrap()).unwrap();
}
