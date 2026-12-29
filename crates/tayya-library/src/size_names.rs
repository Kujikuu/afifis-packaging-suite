//! What the sizes of a design are called. Parts bring names for their own sizes, and this file has
//! names for the short ones that only a design uses, like `HF` for the height at the front.

use crate::Design;
use tayya_model::ParamTable;

/// Short name of a size and what a person reads.
pub const NAMES: &[(&str, &str)] = &[
    ("L", "Length"),
    ("B", "Width"),
    ("H", "Height"),
    ("S", "Side length"),
    ("LH0", "Height of the lid"),
    ("LB", "Height of the lid"),
    ("HB", "Height of the base"),
    ("HF", "Height at the front"),
    ("H1", "Height at the front"),
    ("H2", "Height at the back"),
    ("HH", "Height of the body"),
    ("HT", "Height of the header"),
    ("HL", "Height of the tray"),
    ("HP", "Height of the back"),
    ("HA", "Height of the handle"),
    ("HC", "Height"),
    ("HI", "Height of the platform"),
    ("HN", "Height of the upper platform"),
    ("HS", "Height of the edges"),
    ("HE0", "Height of the ends"),
    ("HR", "Height of the runners"),
    ("BR", "Width of the runners"),
    ("SH", "Height of a step"),
    ("SL", "Height of the shelf edges"),
    ("BP", "Depth of one pocket"),
    ("PO", "Width of the posts"),
    ("PH", "Height of the pocket"),
    ("PT0", "Depth of the pen tray"),
    ("PW", "Width of one panel"),
    ("BW", "Width of the hollow walls"),
    ("W0", "Width"),
    ("W1", "Width of one cell"),
    ("FT", "Depth of the foot"),
    ("TH", "Height of the closing flap"),
    ("SP", "Thickness of the spine"),
    ("OV", "Overlap of the flaps"),
    ("GL", "Width of the glue flap"),
    ("EL", "Length of the folded ends"),
    ("RD", "Depth of the sunken top"),
    ("RW", "Side of a groove"),
    ("GW", "Bottom of a groove"),
    ("DM", "Diameter"),
    ("ND", "Size of the holes"),
    ("DH1", "Size of the holes"),
    ("NC", "Number in a row"),
    ("NR", "Number of rows"),
    ("GT", "Thickness of the grey board"),
    ("TN", "Paper turned in at the edges"),
];

/// Designs in which a short name stands for something else.
const OTHERWISE: &[(&str, &[&str], &str)] = &[
    ("HB", &["CR 400", "CR 401", "CR 402"], "Height of the lower platform"),
    ("HF", &["DS 341", "DS 706"], "Height of the foot"),
    ("HL", &["RB 120"], "Height of the lid"),
];

/// Sizes that parts bring along but that do nothing in these designs, because others set them.
/// A code also stands for all the codes that begin with it.
const UNUSED: &[(&str, &[&str])] = &[
    ("L", &["BC 10", "BC 11", "BC 13", "BC 16", "E1", "E2", "E3", "IN 405", "FEFCO 0902", "FEFCO 098", "FEFCO 099"]),
    (
        "B",
        &[
            "BC 10",
            "BC 11",
            "BC 13",
            "BC 16",
            "E1",
            "E2",
            "E3",
            "CR 720",
            "CT 113",
            "CT 160",
            "FD 104",
            "FD 105",
            "FEFCO 0903",
            "FEFCO 0913",
            "IN 201",
            "IN 202",
            "IN 208",
            "IN 220",
            "RB 150",
        ],
    ),
    ("NR", &["BC 162", "BC 163"]),
    ("LH0", &["RB 102"]),
    ("GT", &["RB 120", "RB 125", "RB 133"]),
    ("TN", &["RB 120", "RB 121", "RB 124", "RB 125", "RB 133"]),
    ("HS", &["BC 105"]),
];

pub fn is_unused(size: &str, design: &Design) -> bool {
    UNUSED.iter().any(|u| u.0 == size && u.1.iter().any(|c| design.code.starts_with(c)))
}

/// The names of OTHERWISE, for the test that looks for missing translations.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().map(|n| n.1).chain(OTHERWISE.iter().map(|o| o.2)).chain(GOODS.iter().map(|g| g.1))
}

/// Wraps for goods in rows speak of the goods.
const GOODS: &[(&str, &str)] = &[("DM", "Width of one item"), ("HP", "Height of one item")];

fn name_of(size: &str, design: Option<&Design>, goods: bool) -> Option<&'static str> {
    let own = design.and_then(|d| OTHERWISE.iter().find(|o| o.0 == size && o.1.contains(&d.code.as_str()))).map(|o| o.2);
    let of_goods = || GOODS.iter().find(|g| goods && g.0 == size).map(|g| g.1);
    own.or_else(of_goods).or_else(|| NAMES.iter().find(|n| n.0 == size).map(|n| n.1))
}

/// Gives every main size without a name the one that people know.
/// Sizes that follow others, written as a formula, move behind the ones that a person types.
pub fn name_sizes(table: &mut ParamTable, design: Option<&Design>) {
    let goods = table.get("NC").is_some();
    for r in table.rows.iter_mut().filter(|r| r.group == "Main" && !r.hidden) {
        if design.is_some_and(|d| is_unused(&r.name, d)) {
            r.hidden = true;
            continue;
        }
        if !r.note.is_empty() || (r.name == "H2" && r.expr == "H") {
            continue;
        }
        if let Some(name) = name_of(&r.name, design, goods) {
            r.note = name.into();
            if r.expr.parse::<f64>().is_err() {
                r.group = "Details".into();
            }
        }
    }
}
