//! Shipping cartons with ends that FEFCO has no number for, a mailing tube, and trays for a film
//! or with grips. The numbers are our own.

use super::blank::tray;
use super::corrugated::{body, end, sized};
use super::{Board, Design};

const FOLDER: &str = "Shipping cartons";
const SLOTTED: &str = "rsc_flaps";
const SNAP: &str = "snap_lock";
const CRASH: &str = "crash_lock";

/// Number, title, top (or nothing), panel of its lid, bottom.
#[rustfmt::skip]
const PAIRS: &[(u32, &str, &str, u8, &str)] = &[
    (700, "Tuck top with tongue lock, slotted bottom", "tongue_tuck", 1, SLOTTED),
    (701, "Tuck top with tongue lock, snap-lock bottom", "tongue_tuck", 1, SNAP),
    (702, "Tuck top with tongue lock, crash-lock bottom", "tongue_tuck", 1, CRASH),
    (703, "Claw lock top, snap-lock bottom", "claw_lock", 1, SNAP),
    (704, "Claw lock top, crash-lock bottom", "claw_lock", 1, CRASH),
    (705, "Carrying box with gable top, crash-lock bottom", "gable_top", 3, CRASH),
    (706, "Carrying box with gable top, slotted bottom", "gable_top", 3, SLOTTED),
    (707, "Carrying box with two handles, snap-lock bottom", "twin_handle", 1, SNAP),
    (708, "Carrying box with two handles, crash-lock bottom", "twin_handle", 1, CRASH),
    (709, "Bin with a snap-lock bottom, open top", "", 1, SNAP),
];

/// What is cut into a slotted box.
fn cut_boxes() -> Vec<Design> {
    let slotted = |no: u32, title: &str| end(end(body(no, title, FOLDER), SLOTTED, true, 1), SLOTTED, false, 1);
    let sides = |d: Design, all: &[[&str; 2]], f: &dyn Fn(Design) -> Design, part: &'static str| all.iter().fold(d, |d, e| f(d.on(part, 0, e)));
    let long = [["t0", "t1"], ["t2", "t3"]];
    vec![
        sized(
            sides(
                slotted(710, "Slotted box with a window in the front"),
                &long[..1],
                &|d| d.with("WW", "W*0.5").with("WH", "H*0.45").with("WY", "H*0.28"),
                "window",
            ),
            [320, 220, 220],
        ),
        sized(
            sides(slotted(711, "Slotted box with air holes"), &long, &|d| d.with("DM", 24).with("NC", 4).with("NR", 2).with("HGD", "H"), "hole_grid"),
            [400, 280, 200],
        ),
        sized(sides(slotted(712, "Slotted box with a perforated opening"), &long[..1], &|d| d.with("OC", "0-H*0.5"), "tear_slot"), [320, 220, 220]),
    ]
}

pub fn all() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, top, panel, bottom) in PAIRS {
        let mut d = end(body(*no, title, FOLDER), bottom, true, 1);
        if !top.is_empty() {
            d = end(d, top, false, *panel);
        }
        // The two handles fold best from a box that is not much deeper than wide.
        v.push(sized(d.set("A", "L"), [280, 180, 180]));
    }
    v.extend(cut_boxes());
    // Three walls and a double one, closed by triangles that stand on their ends.
    let ear = |deep: u8| format!("{{ear=S*0.8:qS*0.46:r4:o{deep}:i1:s{}}}", 7 + deep);
    let d = tray(
        Design::new("CR 720", "Triangular mailing tube, no glue", &format!("Corrugated/{FOLDER}"), Board::Corrugated),
        "L",
        "S",
        &format!("T wall=S:a120:s2 {} wall=S:a120:s3 {} inner=S-3*d()-1:a120:s4:o1:i0", ear(2), ear(1)),
    );
    v.push(d.set("L", 600).set("S", 90));
    for (no, title, text, h) in [
        (
            500,
            "Tray with a rim turned out",
            "T wall=H {tab=12} pad=12:a-90:s4:q12 B wall=H {tab=12} pad=12:a-90:s4:q12 L wall=H pad=12:a-90:s4:q12 R wall=H pad=12:a-90:s4:q12",
            35,
        ),
        (501, "Tray with grips in the ends", "T wall=H {tab=30} B wall=H {tab=30} L wall=H hand=28 R wall=H hand=28", 60),
        (502, "Tray with high ends and grips", "T wall=H {tab=30} B wall=H {tab=30} L wall=HE0:r14 hand=24 R wall=HE0:r14 hand=24", 50),
    ] {
        let d = tray(Design::new(&format!("TR {no}"), title, "Folding carton/Boxes with lids/Open trays", Board::Carton), "L", "B", text);
        let d = d.set("L", 220).set("B", 150).set("H", h);
        v.push(if no == 502 { d.set("HE0", 100) } else { d });
    }
    v
}
