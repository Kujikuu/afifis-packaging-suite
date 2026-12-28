//! AutoCAD DWG. The format is closed, and `acadrust` knows what others have found out about it.
//! Drawings pass through DXF on the way, so that both formats give exactly the same result.

use crate::flat::Group;
use crate::{dxf_in, dxf_out, Imported, Options};
use acadrust::types::DxfVersion;
use acadrust::{CadDocument, DwgReader, DwgWriter, DxfReader, DxfWriter};
use std::io::Cursor;

/// AutoCAD 2000 and everything after it opens this version.
const VERSION: DxfVersion = DxfVersion::AC1015;

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    if !data.starts_with(b"AC10") {
        return Err("This isn't a DWG file, or it is older than AutoCAD 11".into());
    }
    let wrong = |e: &dyn std::fmt::Display| format!("This DWG file can't be read ({e}). Save it as DXF and try that.");
    let doc = quietly(|| DwgReader::from_stream(Cursor::new(data.to_vec())).read())?.map_err(|e| wrong(&e))?;
    through_dxf(&doc, scale)
}

/// DXF files with numbers instead of text.
pub fn read_binary_dxf(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let doc = quietly(|| DxfReader::from_reader(Cursor::new(data.to_vec())).and_then(DxfReader::read))?;
    through_dxf(&doc.map_err(|e| format!("This binary DXF file can't be read ({e})"))?, scale)
}

fn through_dxf(doc: &CadDocument, scale: Option<f64>) -> Result<Imported, String> {
    let text = quietly(|| DxfWriter::new(doc).write_to_vec())?.map_err(|e| e.to_string())?;
    dxf_in::read(&text, scale)
}

pub fn write(groups: &[Group], o: &Options) -> Result<Vec<u8>, String> {
    let text = dxf_out::write(groups, o);
    quietly(move || {
        let mut doc = DxfReader::from_reader(Cursor::new(text))?.read()?;
        doc.version = VERSION;
        DwgWriter::write_to_vec(&doc)
    })?
    .map_err(|e| format!("The DWG file can't be made ({e})"))
}

/// A damaged file may not take the whole program down.
fn quietly<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|_| "The file is damaged".into())
}
