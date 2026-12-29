//! One web page with the box in it, to send to a customer. It opens in any browser, also on a
//! phone and without the internet, and the box can be turned and folded there.

use crate::artwork::Artwork;
use crate::export::skin;
use crate::math::V3;
use crate::mesh::{Mesh, Surface};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde_json::json;
use tayya_geom::{pt, Curve};
use tayya_model::Camera;

/// Moments of the folding in a second. The page blends between them.
pub const MOMENTS: f64 = 8.0;

const PAGE: &str = include_str!("web.html");

/// The words on the page, in the language of the program, the colour of its button, and the logo as SVG.
pub struct Words {
    pub play: String,
    pub pause: String,
    /// Corner, front, back and top.
    pub views: [String; 4],
    pub see_through: String,
    pub button: [u8; 3],
    pub logo: &'static str,
}

/// Text as a drawing, so that it has the program's own letters without sending its fonts along.
fn drawn(text: &str, size: f64) -> String {
    let (w, k) = (tayya_text::width(text, 1.0) * size, size);
    // The letters stand on a line, with room above for tall ones and below for tails.
    let (up, down) = (size * 1.15, size * 0.55);
    let mut d = String::new();
    for l in tayya_text::outlines(text, pt(0.0, 0.0), 1.0, 0.0, false) {
        let at = |p: tayya_geom::P2| format!("{:.2} {:.2}", p.x * k, up - p.y * k);
        for (i, c) in l.iter().enumerate() {
            if i == 0 {
                d += &format!("M{}", at(c.start()));
            }
            d += &match c {
                Curve::Bezier { p } => format!("C{} {} {}", at(p[1]), at(p[2]), at(p[3])),
                _ => format!("L{}", at(c.end())),
            };
        }
        d += "Z";
    }
    let word = safe(text);
    format!("<svg role=\"img\" aria-label=\"{word}\" width=\"{w:.1}\" height=\"{h:.1}\" viewBox=\"0 0 {w:.1} {h:.1}\"><path d=\"{d}\"/></svg>", h = up + down)
}

fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// Makes the page. `moments` are the box from flat to closed, `seconds` how long that takes.
pub fn page(
    moments: &[Mesh],
    seconds: f64,
    front: [u8; 3],
    back: [u8; 3],
    art: Option<&Artwork>,
    camera: &Camera,
    name: &str,
    words: &Words,
) -> Result<String, String> {
    let last = moments.last().ok_or("There is nothing to show")?;
    let mut low = last.min;
    let mut high = last.max;
    for m in moments {
        low = V3 { x: low.x.min(m.min.x), y: low.y.min(m.min.y), z: low.z.min(m.min.z) };
        high = V3 { x: high.x.max(m.max.x), y: high.y.max(m.max.y), z: high.z.max(m.max.z) };
    }
    let span = high - low;
    let mut data: Vec<u8> = Vec::new();
    // Places are kept as steps of 1/65535 of the whole space.
    let put = |data: &mut Vec<u8>, p: V3| {
        for (v, s) in [(p.x - low.x, span.x), (p.y - low.y, span.y), (p.z - low.z, span.z)] {
            data.extend(((v / s.max(1e-9) * 65535.0).round().clamp(0.0, 65535.0) as u16).to_le_bytes());
        }
    };
    let mut frames = Vec::new();
    for m in moments {
        let at = data.len();
        m.tris.iter().flat_map(|t| t.p).for_each(|p| put(&mut data, p));
        let lines = data.len();
        m.wires.iter().flat_map(|w| [w.a, w.b]).for_each(|p| put(&mut data, p));
        let middle = (m.min + m.max) * 0.5;
        frames.push(json!({"at": at, "corners": m.tris.len() * 3, "lines": lines, "ends": m.wires.len() * 2, "middle": [middle.x, middle.y, middle.z]}));
    }
    // Which moment has the most triangles says how long the shared lists are.
    let full = moments.iter().max_by_key(|m| m.tris.len()).unwrap_or(last);
    data.resize(data.len().next_multiple_of(4), 0);
    let uv = data.len();
    let area = art.map(|a| a.area);
    for t in &full.tris {
        for p in t.uv {
            let (u, v) = area.map_or((0.0, 0.0), |b| ((p.x - b.min.x) / b.w(), (b.max.y - p.y) / b.h()));
            data.extend((u as f32).to_le_bytes());
            data.extend((v as f32).to_le_bytes());
        }
    }
    let sides = data.len();
    for t in &full.tris {
        let kind = match t.surface {
            Surface::Front => 0,
            Surface::Back => 1,
            Surface::Edge => 2,
            Surface::Goods => 3 + (t.panel - full.places.len()).min(15) as u8,
        };
        data.extend([kind; 3]);
    }
    let shade = |c: [u8; 3]| c.map(|v| f64::from(v) / 255.0);
    let picture = |t: Option<&crate::artwork::Texture>| t.and_then(skin).map(|png| format!("data:image/png;base64,{}", BASE64.encode(png)));
    let mut colors: Vec<f64> = last.goods.iter().take(16).flat_map(|c| shade(*c)).collect();
    colors.resize(48, 0.8);
    let size = (last.max - last.min).len() / 2.0;
    let info = json!({
        "data": BASE64.encode(&data), "frames": frames, "seconds": seconds.max(0.1), "uv": uv, "sides": sides, "corners": full.tris.len() * 3,
        "low": [low.x, low.y, low.z], "span": [span.x, span.y, span.z], "size": size.max(1e-6),
        "paper": ([shade(front), shade(back)].concat()), "colors": colors,
        "front": picture(art.and_then(|a| a.front.as_ref())), "back": picture(art.and_then(|a| a.back.as_ref())),
        "turn": [camera.yaw.to_radians(), camera.pitch.to_radians()],
    });
    let [r, g, b] = words.button;
    let page = PAGE.replace("COLOR_HERE", &format!("#{r:02x}{g:02x}{b:02x}")).replace("PLAY_HERE", &drawn(&words.play, 12.5));
    let page = page
        .replace("PAUSE_HERE", &drawn(&words.pause, 12.5))
        .replace("VIEWS_HERE", &words.views.iter().map(|v| format!("<button type=\"button\">{}</button>", drawn(v, 12.5))).collect::<String>())
        .replace("CLEAR_HERE", &drawn(&words.see_through, 12.5))
        .replace("LOGO_HERE", words.logo)
        .replace("TITLE_HERE", &drawn(name, 15.5))
        .replace("NAME_HERE", &safe(name));
    Ok(page.replace("DATA_HERE", &info.to_string().replace('<', "\\u003c")))
}
