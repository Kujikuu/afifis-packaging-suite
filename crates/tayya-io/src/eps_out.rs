//! EPS export (PostScript level 3) with the exact size of the drawing and one spot colour for each style.

use crate::fit::{chains, is_loop};
use crate::flat::{bounds, cross, number, Group, Item};
use crate::pdf_out::{fill, path};
use crate::{picture, text, Options};
use flate2::{write::ZlibEncoder, Compression};
use std::fmt::Write as _;
use std::io::Write as _;
use tayya_geom::{Curve, Xf};
use tayya_model::Picture;

const PT: f64 = 72.0 / 25.4;

/// Pictures on the back side are left out, because this format has no layers to hide them on.
pub fn write(groups: &[Group], o: &Options) -> Vec<u8> {
    let groups: Vec<Group> = groups.iter().filter(|g| !g.is_back).cloned().collect();
    let b = bounds(&groups, true);
    let (w, h) = (b.w().max(0.0) * PT, b.h().max(0.0) * PT);
    let m = Xf::translate(if b.is_empty() { Default::default() } else { -b.min }).then(Xf::scale(PT, PT));
    let title: String = o.title.chars().map(|c| if c.is_ascii() && !c.is_control() && !"()\\".contains(c) { c } else { '_' }).collect();
    let inks: Vec<&Group> = groups.iter().filter(|g| !g.is_artwork).collect();
    let mut s = format!(
        "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 {} {}\n%%HiResBoundingBox: 0 0 {w:.4} {h:.4}\n%%Creator: Afifi's Packaging Suite\n%%Title: {title}\n%%LanguageLevel: 3\n",
        w.ceil(),
        h.ceil()
    );
    for (i, g) in inks.iter().enumerate() {
        let _ = writeln!(s, "{} ({})", if i == 0 { "%%DocumentCustomColors:" } else { "%%+" }, ink_name(&g.name));
    }
    s += "%%EndComments\n%%BeginProlog\n/BoxDict 16 dict def BoxDict begin\n\
          /m {moveto} bind def /l {lineto} bind def /c {curveto} bind def /h {closepath} bind def\n\
          /f {fill} bind def /S {stroke} bind def /s {closepath stroke} bind def /w {setlinewidth} bind def /d {setdash} bind def\n\
          end\n%%EndProlog\n%%Page: 1 1\nBoxDict begin\ngsave\n1 setlinejoin\n";
    for g in &groups {
        group(&mut s, g, &m);
    }
    s += "grestore\nend\nshowpage\n%%EOF\n";
    s.into_bytes()
}

fn ink_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii() && !c.is_control() && !"()\\".contains(c) { c } else { '_' }).collect()
}

fn group(s: &mut String, g: &Group, m: &Xf) {
    let _ = writeln!(s, "%%BeginObject: {}\ngsave", ink_name(&g.name));
    if g.is_artwork {
        s.push_str("0 setgray\n");
    } else {
        let [r, gr, b] = g.color.map(|c| number(1.0 - f64::from(c) / 255.0, 4));
        // This little program turns the strength of the ink into red, green and blue for screens.
        let _ = writeln!(
            s,
            "[/Separation ({}) /DeviceRGB {{dup {r} mul 1 exch sub exch dup {gr} mul 1 exch sub exch {b} mul 1 exch sub}}] setcolorspace 1 setcolor true setoverprint",
            ink_name(&g.name)
        );
    }
    let dash: Vec<String> = g.dash.iter().map(|d| number(d * PT, 4)).collect();
    let _ = writeln!(s, "{} setlinecap {} w [{}] 0 d", if dash.is_empty() { 1 } else { 0 }, number(g.width * PT, 4), dash.join(" "));
    for i in &g.items {
        match i {
            Item::Line(_) => {}
            Item::Point(p) => cross(*p).iter().for_each(|l| *s += &(path(&[*l], m) + "S\n")),
            Item::Fill(loops) => *s += &fill(loops, m),
            Item::Text { at, height, angle, text, centered } => *s += &fill(&text::outlines(text, *at, *height, *angle, *centered), m),
            Item::Picture(p) => image(s, p, &p.place.then(*m)),
        }
    }
    let lines: Vec<Curve> = g.lines().copied().collect();
    for chain in chains(&lines, 1e-4) {
        *s += &path(&chain, m);
        s.push_str(if is_loop(&chain, 1e-4) { "s\n" } else { "S\n" });
    }
    s.push_str("grestore\n%%EndObject\n");
}

fn image(s: &mut String, p: &Picture, t: &Xf) {
    let jpeg = picture::jpeg_info(&p.file).filter(|j| j.channels != 4);
    let (w, h, space, filter, data) = if let Some(j) = jpeg {
        (j.w, j.h, if j.channels == 1 { "/DeviceGray" } else { "/DeviceRGB" }, "DCTDecode", p.file.to_vec())
    } else {
        let Some(img) = picture::pixels(p) else { return };
        // There is no transparency here, so see-through parts are laid on white.
        let on_white = |c: u8, a: u8| (u32::from(c) * u32::from(a) / 255 + 255 - u32::from(a)) as u8;
        let rgb: Vec<u8> = img.pixels().flat_map(|c| [c.0[0], c.0[1], c.0[2]].map(|v| on_white(v, c.0[3]))).collect();
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        let _ = z.write_all(&rgb);
        (img.width() as usize, img.height() as usize, "/DeviceRGB", "FlateDecode", z.finish().unwrap_or_default())
    };
    let decode = if space == "/DeviceGray" { "[0 1]" } else { "[0 1 0 1 0 1]" };
    let _ = write!(
        s,
        "gsave [{} {} {} {} {} {}] concat {space} setcolorspace\n<< /ImageType 1 /Width {w} /Height {h} /BitsPerComponent 8 /Decode {decode} /ImageMatrix [{w} 0 0 -{h} 0 {h}]\n\
         /DataSource currentfile /ASCII85Decode filter /{filter} filter >> image\n",
        number(t.a, 6), number(t.b, 6), number(t.c, 6), number(t.d, 6), number(t.e, 6), number(t.f, 6)
    );
    ascii85(&data, s);
    s.push_str("\ngrestore\n");
}

/// Bytes as printable letters, five for every four.
fn ascii85(data: &[u8], out: &mut String) {
    let mut column = 0;
    let mut put = |c: char, out: &mut String| {
        out.push(c);
        column += 1;
        if column == 100 {
            out.push('\n');
            column = 0;
        }
    };
    for part in data.chunks(4) {
        let mut b = [0u8; 4];
        b[..part.len()].copy_from_slice(part);
        let mut v = u32::from_be_bytes(b);
        if v == 0 && part.len() == 4 {
            put('z', out);
            continue;
        }
        let mut digits = [0u8; 5];
        for d in digits.iter_mut().rev() {
            *d = (v % 85) as u8;
            v /= 85;
        }
        digits[..part.len() + 1].iter().for_each(|d| put((d + 33) as char, out));
    }
    out.push_str("~>");
}
