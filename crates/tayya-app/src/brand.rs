//! The name of the program, Afifi's logo and his colours. Everything that shows them asks here.
//!
//! The logo files are his own and are drawn as they are. The icons of the program are made from
//! the same files by `packaging/icon/make.py`.

use eframe::egui::{self, vec2, Color32, Context, Id, Rect, TextureHandle, Ui, Vec2};
use std::sync::OnceLock;

pub const NAME: &str = "Afifi's Packaging Suite";

// The colours in his logo files.
pub const BLACK: Color32 = Color32::from_rgb(17, 17, 17);
pub const STONE: Color32 = Color32::from_rgb(207, 207, 203);
pub const LIGHT: Color32 = Color32::from_rgb(236, 236, 234);

/// Marks on a design. It has to be seen on artwork of any colour, so it is none of the calm ones.
pub const MARK: Color32 = Color32::from_rgb(236, 0, 140);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Logo {
    Icon,
}

impl Logo {
    /// White, so that it can take any colour on the screen.
    fn picture(self) -> &'static image::RgbaImage {
        static ICON: OnceLock<image::RgbaImage> = OnceLock::new();
        let Logo::Icon = self;
        ICON.get_or_init(|| image::load_from_memory(include_bytes!("../assets/logo/afifi-icon-white.png")).map(|i| i.to_rgba8()).unwrap_or_default())
    }

    /// How wide the logo is for its height.
    pub fn shape(self) -> f32 {
        let p = self.picture();
        p.width() as f32 / p.height().max(1) as f32
    }

    pub fn pixels(self) -> [u32; 2] {
        let p = self.picture();
        [p.width(), p.height()]
    }

    /// The logo as a PNG file in one of his colours, to print it on a box.
    pub fn in_color(self, c: Color32) -> Vec<u8> {
        let mut p = self.picture().clone();
        for x in p.pixels_mut() {
            (x[0], x[1], x[2]) = (c.r(), c.g(), c.b());
        }
        let mut out = std::io::Cursor::new(vec![]);
        let _ = p.write_to(&mut out, image::ImageFormat::Png);
        out.into_inner()
    }
}

/// Shows a logo, the same way round in both languages.
pub fn show(ui: &mut Ui, logo: Logo, height: f32, color: Color32) {
    let size = vec2((height * logo.shape()).round(), height);
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    draw(ui.painter(), logo, r.center(), height, color);
}

/// The same around a point, for places without widgets.
pub fn draw(p: &egui::Painter, logo: Logo, center: egui::Pos2, height: f32, color: Color32) {
    let size = vec2((height * logo.shape()).round(), height);
    let r = Rect::from_center_size(center, size);
    let t = in_pixels(p.ctx(), logo, size * p.ctx().pixels_per_point());
    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    crate::mirror::keep(p, r, || _ = p.image(t.id(), r, whole, color));
}

/// The logo made smaller to exactly the pixels it takes on this screen, so that it stays sharp.
fn in_pixels(ctx: &Context, logo: Logo, size: Vec2) -> TextureHandle {
    let (w, h) = (size.x.round().max(1.0) as u32, size.y.round().max(1.0) as u32);
    let id = Id::unique(("logo", logo, w, h));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let small = image::imageops::resize(logo.picture(), w, h, image::imageops::FilterType::Lanczos3);
    let pixels = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &small);
    let t = ctx.load_texture("logo", pixels, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}
