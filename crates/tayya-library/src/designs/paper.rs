//! Bags, envelopes and folders. The numbers are our own.

use super::{Board, Design};

const TOP: &[&str] = &["t0", "t1", "t2", "t3", "t4"];
const BOTTOM: &[&str] = &["b0", "b1", "b2", "b3", "b4"];

#[derive(PartialEq)]
enum Top {
    /// Folded in, with holes for a cord.
    Hem,
    Handles,
    Plain,
}

fn bag(no: u32, title: &str, a: i32, b: i32, h: i32, top: Top) -> Design {
    let mut d =
        Design::new(&format!("BG {no}"), title, "Bags", Board::Carton).base("base4").on("glue_flap", 0, &["b0", "t0"]).on("web_seal", 0, BOTTOM).mirrored();
    d = d.on("bag_gusset", 0, &["t1", "t2"]).on("bag_gusset", 0, &["t3", "t4"]);
    if top == Top::Hem {
        d = d.on("bag_top", 0, TOP);
    } else if top == Top::Handles {
        d = d.on("hand_hole", 0, &["t0", "t1"]).on("hand_hole", 0, &["t2", "t3"]).set("HW", 80).set("HH", 25).set("HE", 45);
    }
    d.set("A", a).set("B", b).set("H", h).set("SF", 20).set("GL", 18).set("GLA", 5)
}

/// Number, title, base, length, width, sides, sizes.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const POCKET: &str = "B wall=B-1:a180:s2:i0.5 T lid=TH:a180:s9:q8:r10:o-1 L glue=12:a180:q8:r2 R glue=12:a180:q8:r2";
const WALLET: &str = "B wall=B*0.7:a180:s3:r6:o1 T lid=TH:a180:s9:q18:r12 L glue=14:a180:q14:r4:o2 R glue=14:a180:q14:r4:o2";

const ENVELOPES: &[Row] = &[
    ("EN 101", "Envelope C6", "panel", "L", "B", WALLET, &[("L", "162"), ("B", "114"), ("TH", "50")]),
    ("EN 102", "Envelope DL", "panel", "L", "B", WALLET, &[("L", "220"), ("B", "110"), ("TH", "45")]),
    ("EN 103", "Envelope C5", "panel", "L", "B", WALLET, &[("L", "229"), ("B", "162"), ("TH", "60")]),
    ("EN 104", "Envelope C5, opens on the short side", "panel", "L", "B", POCKET, &[("L", "162"), ("B", "229"), ("TH", "40")]),
    ("EN 105", "Envelope C4, opens on the short side", "panel", "L", "B", POCKET, &[("L", "229"), ("B", "324"), ("TH", "45")]),
    ("EN 106", "Square envelope", "panel", "L", "B", WALLET, &[("L", "155"), ("B", "155"), ("TH", "65")]),
    (
        "EN 107",
        "Board mailer with a spine",
        "panel",
        "L",
        "B",
        "B wall=H wall=B-1 T wall=H+d():s8 lid=TH:s9:r6 L glue=30:a180:q20 R glue=30:a180:q20",
        &[("L", "250"), ("B", "350"), ("H", "5"), ("TH", "60")],
    ),
];

const FOLDERS: &[Row] = &[
    (
        "FD 101",
        "A4 folder with one pocket",
        "panel",
        "L",
        "B",
        "R pad=L:a180:s6:o-1 B tuck=80:a180:s4:o0:i0:r0 {>glue=15:a180:s3}",
        &[("L", "220"), ("B", "305")],
    ),
    (
        "FD 102",
        "A4 folder with two pockets",
        "panel",
        "L",
        "B",
        "R pad=L:a160:s6 {>tuck=80:a180:s4:o0:i0:r0[-,glue=15:a180:s3]} B tuck=80:a180:s4:o0:i0:r0 {>glue=15:a180:s3}",
        &[("L", "220"), ("B", "305")],
    ),
    (
        "FD 103",
        "A4 folder with a spine and a pocket",
        "panel",
        "L",
        "B",
        "R pad=SP+d():s6 pad=L:s7 B wall=SP:s4 wall=80:s5 {>glue=15:s3}",
        &[("L", "220"), ("B", "305"), ("SP", "8")],
    ),
    (
        "FD 106",
        "A5 folder with one pocket",
        "panel",
        "L",
        "B",
        "R pad=L:a180:s6:o-1 B tuck=60:a180:s4:o0:i0:r0 {>glue=12:a180:s3}",
        &[("L", "155"), ("B", "215")],
    ),
    ("FD 107", "Leaflet with three panels, folded in", "panel", "L", "B", "R pad=L:a180:s6 L pad=L-1:a180:s4:o2", &[("L", "100"), ("B", "210")]),
    ("FD 108", "Leaflet with three panels, zigzag", "panel", "L", "B", "R pad=L:a150:s6 pad=L:a-150:s5", &[("L", "100"), ("B", "210")]),
    ("FD 109", "Greeting card", "panel", "L", "B", "R pad=L:a150", &[("L", "120"), ("B", "170")]),
    ("FD 110", "Greeting card, gate fold", "panel", "L", "B", "R pad=L/2-0.5:a160 L pad=L/2-0.5:a160", &[("L", "150"), ("B", "150")]),
    ("FD 104", "Card for a disc, two panels", "panel", "L", "L-15", "R pad=L-1:a180:s6 T glue=12:a180:q4 B glue=12:a180:q4", &[("L", "140")]),
    ("FD 105", "Case for a disc, three panels", "panel", "L", "L-15", "R pad=8:s5 pad=L:s6 L pad=6:s3 pad=L-2:s4", &[("L", "140")]),
];

pub fn all() -> Vec<Design> {
    let mut v = vec![
        bag(101, "Carrier bag with cord handles", 240, 100, 320, Top::Hem),
        bag(102, "Carrier bag with cut-out handles", 240, 100, 320, Top::Handles),
        bag(103, "Bottle bag with cord handles", 120, 90, 360, Top::Hem),
        bag(104, "Wide gift bag with cord handles", 320, 120, 240, Top::Hem),
        bag(105, "Small gift bag with cord handles", 140, 70, 180, Top::Hem),
        bag(106, "Tall bag with cut-out handles", 180, 80, 400, Top::Handles),
        bag(107, "Flat-bottom bag, plain top", 150, 90, 320, Top::Plain),
        bag(108, "Food bag, plain top", 260, 150, 340, Top::Plain),
    ];
    v.extend(ENVELOPES.iter().map(|r| super::wraps::row(r, "Envelopes", Board::Carton)));
    v.extend(FOLDERS.iter().map(|r| super::wraps::row(r, "Folders and cards", Board::Carton)));
    v
}
