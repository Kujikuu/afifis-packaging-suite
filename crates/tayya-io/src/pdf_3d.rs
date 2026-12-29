//! A PDF with a box in it that can be turned. Adobe Acrobat shows it, other programs show a picture instead.

use crate::pdf_out::{deflate, fill, num, string, Pdf};
use crate::{picture, text};
use tayya_geom::{pt, Xf, P2};

/// A4 lying down, in points.
const PAGE: (f64, f64) = (841.89, 595.28);
/// Where the box stands on the page: left, bottom, width and height.
pub const PLACE: [f64; 4] = [36.0, 60.0, 769.89, 455.28];
const EDGE: f64 = 36.0;

/// A way to look at the box, with a name for the list in Acrobat.
pub struct View {
    pub name: String,
    /// The directions to the left, up and ahead, then the place of the eye.
    pub camera: [f64; 12],
    /// How far the middle of the box is from the eye, in mm.
    pub distance: f64,
    /// How wide the eye sees, in degrees.
    pub angle: f64,
    pub see_through: bool,
}

pub struct Scene<'a> {
    pub title: &'a str,
    /// One line under the box that says how to use the page.
    pub hint: &'a str,
    /// The model in the PRC format.
    pub model: &'a [u8],
    /// A JPEG of the first view, for programs that can't show the model and for paper.
    pub poster: &'a [u8],
    /// The page opens with the first one.
    pub views: &'a [View],
}

pub fn write(s: &Scene) -> Result<Vec<u8>, String> {
    let size = picture::jpeg_info(s.poster).ok_or("The picture for the page couldn't be made")?;
    let mut p = Pdf::new();
    let (catalog, tree, info, page) = (p.reserve(), p.reserve(), p.reserve(), p.reserve());
    let poster = p.stream(
        &format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode", size.w, size.h),
        s.poster,
    );
    let views: Vec<String> = s.views.iter().map(|v| format!("{} 0 R", p.add(&view(v)))).collect();
    let model = p.stream(&format!("/Type /3D /Subtype /PRC /VA [{}] /DV 0", views.join(" ")), s.model);

    let [x, y, w, h] = PLACE;
    let resources = format!("<< /XObject << /Poster {poster} 0 R >> >>");
    let look =
        p.stream(&format!("/Type /XObject /Subtype /Form /BBox [0 0 {w} {h}] /Resources {resources}"), format!("{w} 0 0 {h} 0 0 cm /Poster Do").as_bytes());
    let box_in_3d = p.add(&format!(
        "<< /Type /Annot /Subtype /3D /Rect [{x} {y} {} {}] /P {page} 0 R /F 4 /Contents {} /AP << /N {look} 0 R >> \
         /3DD {model} 0 R /3DV 0 /3DA << /A /XA /D /PC /TB true /NP false >> >>",
        num(x + w),
        num(y + h),
        string(s.title)
    ));

    // The picture stands under the model too, because not every program shows what it doesn't know.
    let mut c = format!("q {w} 0 0 {h} {x} {y} cm /Poster Do Q\n0 g\n");
    c += &line(s.title, pt(EDGE, PAGE.1 - 50.0), 20.0);
    c += "0.4 g\n";
    c += &line(s.hint, pt(EDGE, 34.0), 10.0);
    let content = p.stream("/Filter /FlateDecode", &deflate(c.as_bytes()));
    p.object(
        page,
        &format!(
            "<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {} {}] /Contents {content} 0 R /Resources {resources} /Annots [{box_in_3d} 0 R] >>",
            PAGE.0, PAGE.1
        ),
    );
    p.object(tree, &format!("<< /Type /Pages /Count 1 /Kids [{page} 0 R] >>"));
    p.object(info, &format!("<< /Title {} /Producer (Afifi's Packaging Suite) >>", string(s.title)));
    // The format of the model came after PDF 1.7, so the file says which additions it uses.
    p.object(catalog, &format!("<< /Type /Catalog /Version /1.7 /Pages {tree} 0 R /Extensions << /ADBE << /BaseVersion /1.7 /ExtensionLevel 3 >> >> >>"));
    Ok(p.finish(catalog, info))
}

fn view(v: &View) -> String {
    let camera: Vec<String> = v.camera.iter().map(|n| num(*n)).collect();
    let mode = if v.see_through { "/Transparent /O 0.4" } else { "/Solid" };
    format!(
        "<< /Type /3DView /XN {name} /IN {name} /MS /M /C2W [{}] /CO {} /P << /Subtype /P /FOV {} /PS /Min >> \
         /BG << /Type /3DBG /Subtype /SC /CS /DeviceRGB /C [1 1 1] >> /LS << /Type /3DLightingScheme /Subtype /CAD >> \
         /RM << /Type /3DRenderMode /Subtype {mode} >> >>",
        camera.join(" "),
        num(v.distance),
        num(v.angle),
        name = string(&v.name)
    )
}

/// Text as outlines, so the file needs no font. Arabic starts at the right edge.
fn line(words: &str, at: P2, height: f64) -> String {
    let arabic = words.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..'\u{900}').contains(&c));
    let room = PAGE.0 - 2.0 * EDGE;
    let height = height.min(room / text::width(words, 1.0).max(1e-6));
    let x = if arabic { PAGE.0 - EDGE - text::width(words, height) } else { at.x };
    fill(&text::outlines(words, pt(x, at.y), height, 0.0, false), &Xf::ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_holds_the_model_and_its_views() {
        let mut poster = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut poster).encode(&[200; 12], 2, 2, image::ExtendedColorType::Rgb8).unwrap();
        let camera = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, -500.0, 0.0];
        let views = ["Front", "شفاف"].map(|n| View { name: n.into(), camera, distance: 500.0, angle: 27.0, see_through: n != "Front" });
        let file = write(&Scene { title: "علبة العطر", hint: "Click it", model: b"PRC of a box", poster: &poster, views: &views }).unwrap();
        let text = String::from_utf8_lossy(&file);
        for part in
            ["/Subtype /PRC", "PRC of a box", "/C2W [-1 0 0 0 0 1 0 1 0 0 -500 0]", "/XN (Front)", "/XN <FEFF", "/Transparent /O 0.4", "/3DV 0", "/ADBE"]
        {
            assert!(text.contains(part), "{part}");
        }
        // Other programs still find one page with the picture and the words on it.
        let page = crate::import(&file, crate::Format::Pdf, None).unwrap();
        assert!(page.objects.len() > 1, "{:?}", page.notes);
    }
}
