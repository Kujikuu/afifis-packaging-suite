//! Placed pictures: what kind of file they are and their pixels.

use tayya_model::Picture;

/// A JPEG that can go into a PDF or EPS file as it is.
pub struct Jpeg {
    pub w: usize,
    pub h: usize,
    /// 1 grey, 3 colour, 4 print colours.
    pub channels: u8,
    /// Adobe programs write print colours upside down.
    pub inverted: bool,
}

/// Reads the head of a JPEG file.
pub fn jpeg_info(d: &[u8]) -> Option<Jpeg> {
    if !d.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut adobe = false;
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF {
            i += 1;
            continue;
        }
        let kind = d[i + 1];
        if matches!(kind, 0xFF | 0x01 | 0xD0..=0xD8) {
            i += if kind == 0xFF { 1 } else { 2 };
            continue;
        }
        let len = usize::from(d[i + 2]) << 8 | usize::from(d[i + 3]);
        if kind == 0xEE && d[i + 4..].starts_with(b"Adobe") {
            adobe = true;
        }
        // Frame headers. The missing numbers are tables, not frames.
        if matches!(kind, 0xC0..=0xCF) && !matches!(kind, 0xC4 | 0xC8 | 0xCC) {
            let two = |k: usize| usize::from(d[k]) << 8 | usize::from(d[k + 1]);
            // Only the usual 8-bit kinds are allowed inside a PDF.
            let fine = matches!(kind, 0xC0..=0xC2) && d[i + 4] == 8;
            return fine.then(|| Jpeg { h: two(i + 5), w: two(i + 7), channels: d[i + 9], inverted: adobe && d[i + 9] == 4 });
        }
        i += 2 + len.max(2);
    }
    None
}

/// Colours and opacity, one after the other. `None` when the picture can't be read.
pub fn pixels(p: &Picture) -> Option<image::RgbaImage> {
    image::load_from_memory(&p.file).ok().map(|i| i.to_rgba8())
}

/// The kind of file as it is named on the web.
pub fn mime(file: &[u8]) -> &'static str {
    match file {
        [0xFF, 0xD8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        _ => "image/png",
    }
}
