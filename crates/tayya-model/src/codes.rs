//! QR codes and EAN-13 barcodes as plain rectangles.

use crate::object::CodeKind;

/// Dark cells in a unit box: x, y, width, height, with y going up.
pub type Bars = Vec<[f64; 4]>;

/// Builds the bars, or says what is wrong with the text.
pub fn build(kind: CodeKind, data: &str) -> Result<Bars, String> {
    match kind {
        CodeKind::Ean13 => ean13(data),
        CodeKind::Qr => qr(data),
        CodeKind::Braille => Err("Braille has dots, not bars".into()),
    }
}

fn qr(data: &str) -> Result<Bars, String> {
    let code = qrcode::QrCode::new(data.as_bytes()).map_err(|_| "This text is too long for a QR code".to_string())?;
    let n = code.width();
    let cells = code.to_colors();
    let u = 1.0 / n as f64;
    let mut out = Vec::new();
    for y in 0..n {
        let mut x = 0;
        while x < n {
            let start = x;
            while x < n && cells[y * n + x] == qrcode::Color::Dark {
                x += 1;
            }
            if x > start {
                out.push([start as f64 * u, 1.0 - (y + 1) as f64 * u, (x - start) as f64 * u, u]);
            }
            x += 1;
        }
    }
    Ok(out)
}

/// Last digit of an EAN-13 number, worked out from the first twelve.
pub fn ean_check_digit(d: &[u8]) -> u8 {
    let sum: u32 = d.iter().take(12).enumerate().map(|(i, v)| u32::from(*v) * if i % 2 == 0 { 1 } else { 3 }).sum();
    ((10 - sum % 10) % 10) as u8
}

fn ean13(data: &str) -> Result<Bars, String> {
    let mut d: Vec<u8> = data.chars().filter_map(|c| c.to_digit(10).map(|v| v as u8)).collect();
    if d.len() != data.trim().len() || !(12..=13).contains(&d.len()) {
        return Err("EAN-13 needs 12 or 13 digits".into());
    }
    let check = ean_check_digit(&d);
    if d.len() == 12 {
        d.push(check);
    } else if d[12] != check {
        return Err(format!("The last digit should be {check}"));
    }
    const L: [&str; 10] = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
    const SIDES: [&str; 10] = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];
    let flip = |s: &str| -> String { s.chars().map(|c| if c == '0' { '1' } else { '0' }).collect() };
    let mut bits = String::from("101");
    for (i, side) in SIDES[d[0] as usize].chars().enumerate() {
        let l = L[d[i + 1] as usize];
        bits += &if side == 'L' { l.to_string() } else { flip(l).chars().rev().collect() };
    }
    bits += "01010";
    for v in &d[7..13] {
        bits += &flip(L[*v as usize]);
    }
    bits += "101";
    let u = 1.0 / 95.0;
    let mut out = Vec::new();
    let b: Vec<char> = bits.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let s = i;
        while i < b.len() && b[i] == '1' {
            i += 1;
        }
        if i > s {
            let guard = s < 3 || (45..50).contains(&s) || s >= 92;
            let y = if guard { 0.0 } else { 0.07 };
            out.push([s as f64 * u, y, (i - s) as f64 * u, 0.7 - y]);
        }
        i += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ean_checks_its_last_digit() {
        assert_eq!(ean_check_digit(&[4, 0, 0, 6, 3, 8, 1, 3, 3, 3, 9, 3]), 1);
        assert!(build(CodeKind::Ean13, "4006381333931").is_ok());
        assert!(build(CodeKind::Ean13, "4006381333932").unwrap_err().contains('1'));
        assert!(build(CodeKind::Ean13, "12").is_err());
    }

    #[test]
    fn ean_has_thirty_bars() {
        assert_eq!(build(CodeKind::Ean13, "400638133393").unwrap().len(), 30);
    }
}
