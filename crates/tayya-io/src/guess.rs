//! Guesses which line style is meant by a layer name, a colour or a dash pattern.

use tayya_model::style::*;

/// What a file tells about a line.
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// Names that may say what the line is, best one first: the layer, the group, the spot colour.
    pub names: Vec<String>,
    pub color: Option<[u8; 3]>,
    pub dashed: bool,
}

impl Look {
    /// The style, or `None` when nothing in the file gives it away.
    pub fn style(&self) -> Option<StyleId> {
        self.names.iter().find_map(|n| from_name(n)).or_else(|| from_color(self.color?, self.dashed))
    }
}

/// Only letters and digits, in small letters, so "Half_Cutting" and "half cutting" are the same.
fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Words found in layer names, most telling first. Several are German, Italian, French and
/// Spanish, because die files travel.
const WORDS: &[(&[&str], StyleId)] = &[
    (&["cutcrease", "creasecut", "cutscore", "cutfold", "stanzrill"], CUT_CREASE),
    (&["halfcut", "kisscut", "partialcut", "anritz"], HALF_CUTTING),
    (&["reversecrease", "reversecreasing", "reversescore", "reversefold", "backcrease", "backscore"], REVERSE_CREASING),
    (&["perf", "zipper", "tearline", "tearstrip"], PERFORATING),
    (&["bleed", "beschnitt", "abbondanza"], BLEED),
    (&["glue", "gluing", "adhesive", "varnishfree", "kleb", "colla"], GLUE),
    (&["counterplate", "matrix", "pertinax"], COUNTERPLATE),
    (&["compensat"], COMPENSATING),
    (&["strip"], STRIPPING),
    (&["nick"], NICK),
    (&["dimension", "measure", "bemass", "quote", "cote"], DIMENSIONS),
    (&["annotation", "annot", "text", "note", "legend", "title"], ANNOTATION),
    (&["centerline", "centreline", "axis", "axes"], AXES),
    (&["sheet"], SHEET),
    (&["crease", "creasing", "score", "scoring", "fold", "rill", "rille", "falz", "cordon", "piega", "pliage", "pliegue", "hendido"], CREASING),
    (&["cut", "knife", "dieline", "trim", "stanz", "schnitt", "messer", "taglio", "fustella", "coupe", "decoupe", "corte", "troquel"], CUTTING),
    (&["plot", "draw"], PLOTTING),
];

pub fn from_name(name: &str) -> Option<StyleId> {
    let n = plain(name);
    if n.is_empty() {
        return None;
    }
    if let Some(s) = system_styles().iter().find(|s| plain(&s.name) == n) {
        return Some(s.id);
    }
    if n == "dim" || n == "dims" || n.starts_with("dimline") {
        return Some(DIMENSIONS);
    }
    WORDS.iter().find(|(words, _)| words.iter().any(|w| n.contains(w))).map(|w| w.1)
}

/// Black and grey say nothing, so they give `None`.
pub fn from_color(c: [u8; 3], dashed: bool) -> Option<StyleId> {
    let far = |s: &Style| (0..3).map(|i| (i32::from(s.color[i]) - i32::from(c[i])).abs()).max().unwrap_or(255);
    let styles = system_styles();
    let near = styles.iter().min_by_key(|s| far(s))?;
    if far(near) <= 4 {
        return Some(near.id);
    }
    let [r, g, b] = c.map(f64::from);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    if hi - lo < 40.0 {
        return dashed.then_some(CREASING);
    }
    let hue = 60.0
        * if hi == r {
            (g - b) / (hi - lo)
        } else if hi == g {
            2.0 + (b - r) / (hi - lo)
        } else {
            4.0 + (r - g) / (hi - lo)
        };
    Some(match hue.rem_euclid(360.0) {
        h if !(20.0..345.0).contains(&h) => {
            if dashed {
                CREASING
            } else {
                CUTTING
            }
        }
        h if h < 42.0 => HALF_CUTTING,
        h if h < 75.0 => PERFORATING,
        h if h < 270.0 => CREASING,
        _ => BLEED,
    })
}

/// AutoCAD colour numbers, as die makers use them.
pub fn from_aci(aci: i32) -> Option<StyleId> {
    match aci {
        1 => Some(CUTTING),
        2 => Some(PERFORATING),
        3 | 5 => Some(CREASING),
        4 => Some(CUT_CREASE),
        6 => Some(BLEED),
        _ => None,
    }
}

/// AutoCAD line type names.
pub fn from_linetype(name: &str) -> Option<StyleId> {
    let n = plain(name);
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["continuous", "bylayer", "byblock"]) {
        return None;
    }
    from_name(name).or_else(|| {
        if has(&["center", "dashdot", "phantom", "divide"]) {
            Some(AXES)
        } else if has(&["dot"]) {
            Some(PERFORATING)
        } else if has(&["dash", "hidden"]) {
            Some(CREASING)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_understood() {
        for (n, s) in [
            ("CUT", CUTTING),
            ("Cut-Crease", CUT_CREASE),
            ("Half_Cutting", HALF_CUTTING),
            ("score lines", CREASING),
            ("FOLD", CREASING),
            ("Perf 3x3", PERFORATING),
            ("Stanzkontur", CUTTING),
            ("Dims", DIMENSIONS),
            ("Glue area", GLUE),
            ("Reverse Creasing", REVERSE_CREASING),
        ] {
            assert_eq!(from_name(n), Some(s), "{n}");
        }
        assert_eq!(from_name("0"), None);
        assert_eq!(from_name("Layer 1"), None);
    }

    #[test]
    fn colours_are_understood() {
        assert_eq!(from_color([255, 0, 0], false), Some(CUTTING));
        assert_eq!(from_color([0, 0, 255], false), Some(CREASING));
        assert_eq!(from_color([0, 200, 0], false), Some(CREASING));
        assert_eq!(from_color([0, 0, 0], false), None);
        for s in system_styles() {
            assert_eq!(from_color(s.color, false), Some(s.id));
        }
    }
}
