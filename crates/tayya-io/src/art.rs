//! The printed design as designers send it: PDF, Illustrator or SVG. The screen gets a picture of
//! it, and print files get the page itself.

use crate::pdf_page;
use hayro::{
    hayro_interpret::{
        font::GlyphRun, interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
        InterpreterSettings, SoftMask, TransformExt,
    },
    hayro_syntax, kurbo,
    kurbo::{Affine, ParamCurve},
    render, PixmapSettings, RenderCache, RenderSettings,
};
use std::sync::Arc;
use svg2pdf::usvg;
use tayya_geom::{pt, Xf};
use tayya_model::{Master, Picture};

/// Pages that can be used as a picture, by their file extension.
pub const EXTENSIONS: &[&str] = &["pdf", "ai", "svg"];

/// Fine enough for print, in pixels for each inch.
const FINE: f64 = 300.0;
/// Pictures get no larger than this, or a poster would fill the memory.
const MOST_PIXELS: f64 = 30e6;
const LONGEST: f64 = 12000.0;

pub struct Art {
    /// In its true size, with its lower left corner at (0, 0).
    pub picture: Picture,
    /// How many pages the file has. The picture is the first one.
    pub pages: usize,
}

/// Reads a design. `ext` is the file extension in small letters.
pub fn read(data: &[u8], ext: &str, name: &str) -> Result<Art, String> {
    let page = if ext == "svg" {
        pdf_page::first(&svg_to_pdf(data)?, Some(25.4 / 96.0))?
    } else if data.windows(5).take(1024).any(|w| w == b"%PDF-") {
        pdf_page::first(data, None)?
    } else {
        return Err("This file has no PDF inside. In Illustrator, save it again with \"Create PDF Compatible File\" on.".into());
    };
    let dots = (FINE / 25.4).min((MOST_PIXELS / (page.w * page.h)).sqrt()).min(LONGEST / page.w.max(page.h));
    let (file, px) = draw(&page.file, page.w * dots, page.h * dots).ok_or("This page can't be shown. Save it as a new PDF and try again.")?;
    let master = Some(Master { file: Arc::new(page.file), size: pt(page.w, page.h), trim: page.trim, place: Xf::ID, clip: vec![] });
    let picture = Picture { name: name.into(), file: Arc::new(file), px, place: Xf::scale(page.w, page.h), back_side: false, master };
    Ok(Art { picture, pages: page.pages })
}

/// A page with one unit for every pixel of the drawing.
fn svg_to_pdf(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(data, &options).map_err(|_| "This SVG can't be read")?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions { dpi: 72.0 }).map_err(|_| "This SVG can't be read".into())
}

/// The page as a PNG of about this size. Where nothing is printed it stays clear.
fn draw(pdf: &[u8], w: f64, h: f64) -> Option<(Vec<u8>, [u32; 2])> {
    // Files come from anywhere, and a broken one must not take the program down.
    let pixels = std::panic::catch_unwind(|| {
        let pdf = hayro_syntax::Pdf::new(pdf.to_vec()).ok()?;
        let page = pdf.pages().first()?;
        let (pw, ph) = page.render_dimensions();
        let size = PixmapSettings { x_scale: w as f32 / pw, y_scale: h as f32 / ph, ..Default::default() };
        let weigh = Weigh::of(page, &size);
        if weigh.pixels > MOST_PIXELS_INSIDE || weigh.dashes > MOST_DASHES {
            return None;
        }
        let settings = RenderSettings { hinting: false, ..Default::default() };
        Some(render(page, &RenderCache::new(), &InterpreterSettings::default(), &settings, &size))
    })
    .ok()??;
    let (w, h) = (u32::from(pixels.width()), u32::from(pixels.height()));
    let colors: Vec<u8> = pixels.take_rgba8(hayro::vello_cpu::peniko::ImageAlphaType::Alpha);
    let mut file = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(w, h, colors)?.write_to(&mut file, image::ImageFormat::Png).ok()?;
    Some((file.into_inner(), [w, h]))
}

/// What is needed to go through a page. `turn` takes its units to a place of that width and height.
pub(crate) fn context_for<'a>(page: &'a hayro_syntax::page::Page<'a>, cache: &InterpreterCache<'a>, turn: Affine, w: f64, h: f64) -> Context<'a> {
    Context::new(turn, kurbo::Rect::new(0.0, 0.0, w, h), cache, page.xref(), InterpreterSettings::default())
}

/// Pixels that one picture on a page may need while it is drawn. More can fill the memory of the computer,
/// and only damaged files ask for it.
const MOST_PIXELS_INSIDE: f64 = 4e8;

/// The same for the dashes of one line.
const MOST_DASHES: f64 = 2e6;

/// Goes through a page without drawing it and finds the picture that needs the most pixels and the line
/// with the most dashes.
#[derive(Default)]
struct Weigh {
    pixels: f64,
    dashes: f64,
}

impl Weigh {
    fn of<'a>(page: &'a hayro_syntax::page::Page<'a>, size: &PixmapSettings) -> Weigh {
        let cache = InterpreterCache::new();
        let turn = Affine::scale_non_uniform(size.x_scale.into(), size.y_scale.into()) * page.initial_transform(true).to_kurbo();
        let (w, h) = page.render_dimensions();
        let mut context = context_for(page, &cache, turn, f64::from(w * size.x_scale), f64::from(h * size.y_scale));
        let mut weigh = Weigh::default();
        interpret_page(page, &mut context, &mut weigh);
        weigh
    }
}

impl<'a> Device<'a> for Weigh {
    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let [a, b, c, d, ..] = props.transform.as_coeffs();
        let (w, h) = (f64::from(image.width()), f64::from(image.height()));
        // A picture that is pressed together in one direction is made again in the size it has on the page.
        let (across, down) = (a.hypot(b), c.hypot(d));
        let again = if across < 1.0 || down < 1.0 { (w * across).ceil().max(1.0) * (h * down).ceil().max(1.0) } else { 0.0 };
        self.pixels = self.pixels.max(w * h).max(again);
    }
    fn draw_path(&mut self, path: &kurbo::BezPath, _: DrawProps<'a>, mode: &DrawMode) {
        let (DrawMode::Stroke(line) | DrawMode::FillAndStroke(_, line)) = mode else { return };
        let dash = f64::from(line.dash_array.iter().sum::<f32>()) / line.dash_array.len().max(1) as f64;
        if dash > 0.0 {
            // Straight from point to point is near enough.
            let length: f64 = path.segments().map(|s| (s.end() - s.start()).hypot()).sum();
            self.dashes = self.dashes.max((length + f64::from(line.dash_offset).abs()) / dash);
        }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
