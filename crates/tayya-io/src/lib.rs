//! Reads and writes 2D drawing files. There is one module for each format.
//! Exporters start from `flat`, which turns every kind of object into curves, filled shapes,
//! text and pictures. Importers end in `sink`, which finds a style for everything they read.

pub mod art;
mod cad;
mod cf2;
mod clean;
mod dwg;
mod dxf_in;
mod dxf_out;
mod emf;
mod eps_in;
mod eps_out;
mod fit;
mod flat;
mod guess;
mod hpgl;
mod nc_in;
pub mod page_look;
pub mod pdf_3d;
mod pdf_file;
mod pdf_in;
mod pdf_out;
mod pdf_page;
mod picture;
pub mod preflight;
mod raster;
mod sink;
pub mod solid;
mod svg_in;
mod svg_out;
use tayya_text as text;
mod wmf;
mod xml;

pub use clean::clean_up;
pub use flat::{dim_text, hatch};

use tayya_geom::Xf;
use tayya_model::{Geom, Object, Project};

/// What came out of a file.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// Styles are the ones every project has, and every id is 0.
    pub objects: Vec<Object>,
    /// Plain sentences: what was skipped, which unit was assumed.
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Dxf,
    Dwg,
    Cf2,
    Svg,
    Pdf,
    Eps,
    /// An Illustrator file. It is written as a PDF, which is what Illustrator itself keeps inside its files.
    Ai,
    Hpgl,
    /// Windows picture made of lines.
    Emf,
    /// Machine file. It is made by a tool path drawing, so here it is only read.
    GCode,
    Png,
    Jpeg,
}

impl Format {
    pub const EXPORTS: &[Format] =
        &[Format::Dxf, Format::Dwg, Format::Cf2, Format::Pdf, Format::Ai, Format::Eps, Format::Svg, Format::Hpgl, Format::Emf, Format::Png, Format::Jpeg];
    pub const IMPORTS: &[Format] =
        &[Format::Dxf, Format::Dwg, Format::Cf2, Format::Pdf, Format::Ai, Format::Eps, Format::Svg, Format::Hpgl, Format::Emf, Format::GCode];

    pub fn label(self) -> &'static str {
        match self {
            Format::Dxf => "AutoCAD DXF",
            Format::Dwg => "AutoCAD DWG",
            Format::Cf2 => "Common File Format 2 (CF2)",
            Format::Svg => "SVG",
            Format::Pdf => "PDF",
            Format::Eps => "EPS",
            Format::Ai => "Adobe Illustrator",
            Format::Hpgl => "HPGL plotter file",
            Format::Emf => "Windows picture (EMF)",
            Format::GCode => "G-code machine file",
            Format::Png => "PNG picture",
            Format::Jpeg => "JPEG picture",
        }
    }
    /// All file extensions of the format. The first is the one for new files.
    pub fn exts(self) -> &'static [&'static str] {
        match self {
            Format::Dxf => &["dxf"],
            Format::Dwg => &["dwg"],
            Format::Cf2 => &["cf2", "cff2", "cff"],
            Format::Svg => &["svg"],
            Format::Pdf => &["pdf"],
            Format::Eps => &["eps", "epsf", "ps"],
            Format::Ai => &["ai"],
            Format::Hpgl => &["plt", "hpgl", "hpg", "hgl"],
            Format::Emf => &["emf", "wmf"],
            Format::GCode => &["nc", "gcode", "tap", "cnc", "ngc"],
            Format::Png => &["png"],
            Format::Jpeg => &["jpg", "jpeg"],
        }
    }
    pub fn ext(self) -> &'static str {
        self.exts()[0]
    }
    /// The format of a file extension, with or without the dot, in any case.
    pub fn from_ext(ext: &str) -> Option<Format> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        Format::EXPORTS.iter().chain(Format::IMPORTS).copied().find(|f| f.exts().contains(&ext.as_str()))
    }
    /// True when the format can hold pictures. The others leave them out.
    pub fn holds_pictures(self) -> bool {
        !matches!(self, Format::Dxf | Format::Dwg | Format::Cf2 | Format::Hpgl | Format::Emf | Format::GCode)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// 1 is full size. Dimensions keep showing the real size.
    pub scale: f64,
    pub dims: bool,
    /// Pictures, codes and everything else on the artwork layer.
    pub artwork: bool,
    /// The dots of braille, also when the artwork is left out. Whoever makes the embossing tool needs them.
    pub braille: bool,
    /// DXF, DWG and CF2 are written in inches instead of millimetres.
    pub inches: bool,
    /// For PNG and JPEG.
    pub dpi: f64,
    pub title: String,
}

impl Default for Options {
    fn default() -> Self {
        Options { scale: 1.0, dims: true, artwork: true, braille: false, inches: false, dpi: 150.0, title: String::new() }
    }
}

/// One page of a print drawing. Sizes are in mm and (0, 0) is the lower left corner.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub w: f64,
    pub h: f64,
    pub objects: Vec<Object>,
}

/// Writes objects to a file. The style of each object gives its colour, width, dash and process.
pub fn export(project: &Project, objects: &[Object], format: Format, o: &Options) -> Result<Vec<u8>, String> {
    if !(o.scale.is_finite() && o.scale > 0.0) {
        return Err("The scale has to be more than zero".into());
    }
    let mut groups = flat::groups(project, objects, o, Xf::scale(o.scale, o.scale), 1.0);
    if groups.is_empty() {
        return Err("There is nothing to export".into());
    }
    if matches!(format, Format::Dxf | Format::Dwg | Format::Cf2 | Format::Hpgl) {
        flat::dots_as_circles(&mut groups);
    }
    match format {
        Format::Dxf => Ok(dxf_out::write(&groups, o)),
        Format::Dwg => dwg::write(&groups, o),
        Format::Cf2 => Ok(cf2::write(&groups, o)),
        Format::Svg => Ok(svg_out::write(&groups, o)),
        Format::Pdf | Format::Ai => Ok(pdf_out::write_drawing(&groups, o)),
        Format::Eps => Ok(eps_out::write(&groups, o)),
        Format::Hpgl => Ok(hpgl::write(&groups)),
        Format::Emf => Ok(emf::write(&groups)),
        Format::GCode => Err("Make a tool path drawing first, and export the machine file from there".into()),
        Format::Png => raster::write_png(&groups, o),
        Format::Jpeg => raster::write_jpeg(&groups, o),
    }
}

/// A PDF with many pages. The objects are already placed on their pages; `o.scale` only says at
/// which scale that was done, so that dimensions still show the real size.
pub fn pdf_pages(project: &Project, pages: &[Page], o: &Options) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("There are no pages to export".into());
    }
    if !(o.scale.is_finite() && o.scale > 0.0) {
        return Err("The scale has to be more than zero".into());
    }
    let flat: Vec<_> = pages.iter().map(|p| (p.w, p.h, flat::groups(project, &p.objects, o, Xf::ID, 1.0 / o.scale))).collect();
    Ok(pdf_out::write_pages(&flat, o))
}

/// Reads a drawing file. `scale` is the size in mm of one unit in the file. With `None` the file
/// itself decides, or the usual unit of the format when it says nothing.
pub fn import(data: &[u8], format: Format, scale: Option<f64>) -> Result<Imported, String> {
    if data.is_empty() {
        return Err("The file is empty".into());
    }
    if scale.is_some_and(|k| !(k.is_finite() && k > 0.0)) {
        return Err("The scale has to be more than zero".into());
    }
    // Files often have the wrong extension, so look at what is inside where it matters.
    let is_pdf = data[..data.len().min(1024)].windows(5).any(|w| w == b"%PDF-");
    match format {
        Format::Dxf if data.starts_with(b"AutoCAD Binary DXF") => dwg::read_binary_dxf(data, scale),
        Format::Dxf => dxf_in::read(data, scale),
        Format::Dwg => dwg::read(data, scale),
        Format::Cf2 => cf2::read(data, scale),
        Format::Svg => svg_in::read(data, scale),
        Format::Pdf | Format::Ai | Format::Eps if is_pdf => pdf_in::read(data, scale),
        Format::Pdf => Err("This isn't a PDF file".into()),
        Format::Ai | Format::Eps => eps_in::read(data, scale),
        Format::Hpgl => hpgl::read(data, scale),
        Format::Emf => emf::read(data, scale),
        Format::GCode => nc_in::read(data, scale),
        Format::Png | Format::Jpeg => Err("A picture has no lines to import. Place it as a picture instead.".into()),
    }
}

/// Counts pictures that a format can't hold, so the user can be told before exporting.
pub fn pictures_left_out(objects: &[Object], format: Format) -> usize {
    if format.holds_pictures() {
        0
    } else {
        objects.iter().filter(|o| matches!(o.geom, Geom::Picture(_))).count()
    }
}
