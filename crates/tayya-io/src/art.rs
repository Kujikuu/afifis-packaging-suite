//! The printed design as designers send it: PDF, Illustrator or SVG. The screen gets a picture of
//! it, and print files get the page itself.

use crate::pdf_page;
use hayro::{hayro_interpret::InterpreterSettings, hayro_syntax, render, PixmapSettings, RenderCache, RenderSettings};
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
