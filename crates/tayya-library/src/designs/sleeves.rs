//! Sleeves around boxes and trays, carriers for cans, more pillow packs, and cards that hang on a
//! bottle neck. The numbers are our own.

use super::blank::{piece, Piece};
use super::{Board, Design};

const SLEEVES: &str = "Folding carton/Sleeves";
const CANS: &str = "Folding carton/Bottle and cup carriers";
const CURVED: &str = "Folding carton/Curved boxes";
const CARDS: &str = "Cards, tags and bands";

/// Code, title, folder, base (`~` for upside down), length, width, sides, sizes.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, i32)]);

/// A sleeve is the bottom, a wall, the top, the other wall and a glue flap.
#[rustfmt::skip]
const ROWS: &[Row] = &[
    ("SL 101", "Sleeve with thumb cuts", SLEEVES, "panel", "L", "B", "T wall=H lid=B {thumb=12} wall=H:s10 glue=20:s11:o-1", &[("L", 160), ("B", 100), ("H", 35)]),
    ("SL 102", "Sleeve closed at one end", SLEEVES, "panel", "L", "B", "R wall=H-1:s12:i1 tuck=18:s13 T wall=H lid=B wall=H:s10 glue=20:s11:o-1", &[("L", 160), ("B", 100), ("H", 35)]),
    ("SL 103", "Sleeve with a stop at each end", SLEEVES, "panel", "L", "B", "T wall=H lid=B {ear=H*0.5:s12:i12} wall=H:s10 glue=20:s11:o-1", &[("L", 160), ("B", 100), ("H", 35)]),
    ("SL 104", "Sleeve with locks, no glue", SLEEVES, "~panel", "L", "B", "T wall=H male=B*0.5+14 B wall=H female=B*0.5+10", &[("L", 160), ("B", 100), ("H", 35)]),
    ("SL 105", "Sleeve with a tear strip", SLEEVES, "panel", "L", "B", "T wall=H lid=B wall=H:s10 glue=20:s11:o-1", &[("L", 160), ("B", 100), ("H", 35)]),
    ("SL 106", "Sleeve with a middle wall, two boxes side by side", SLEEVES, "panel", "L", "B", "T wall=H lid=B wall=H:s10 pad=B/2:s11:o-1 wall=H-2:s12", &[("L", 120), ("B", 140), ("H", 40)]),
    ("SL 107", "Sleeve with a shelf, two boxes one above the other", SLEEVES, "panel", "L", "B", "B wall=H-1 T wall=2*H lid=B wall=H:s10 pad=B-1:a90:s11 glue=20:a-90:s12:o1", &[("L", 120), ("B", 90), ("H", 40)]),
    ("SL 108", "Sleeve with a round opening for a jar lid", SLEEVES, "panel", "L", "B", "T wall=H lid=B wall=H:s10 glue=20:s11:o-1", &[("L", 80), ("B", 80), ("H", 70), ("DM", 60)]),
    ("SL 109", "Sleeve with a hanging hole in the top", SLEEVES, "frame", "L", "H", "T euro=0-20 wall=B:s2 wall=H:s3 wall=B:s4 glue=20:s5:o-1", &[("L", 110), ("B", 35), ("H", 120)]),
    ("SL 110", "Sleeve that leans at the front", SLEEVES, "panel", "L", "B", "T wall=H lid=B*0.6:s3 wall=sqrt(H^2+(B*0.4)^2):a90-atan(B*0.4/H):s10 glue=18:a90+atan(B*0.4/H):s11:o-1", &[("L", 140), ("B", 100), ("H", 70)]),
    ("SL 111", "Sleeve with a raised handle", SLEEVES, "panel", "L", "B", "T wall=H lid=B/2:s3 cover=HA:a-90:s4:q25:r12 hand=26 B wall=H lid=B/2:s3 cover=HA:a-90:s4:q25:r12 hand=26", &[("L", 200), ("B", 130), ("H", 100), ("HA", 60)]),

    ("BC 160", "Top carrier for cans, one row", CANS, "~panel", "NC*DM", "DM", "T wall=22:a75 B wall=22:a75", &[("DM", 66), ("NC", 3), ("NR", 1)]),
    ("BC 161", "Top carrier for cans, two rows", CANS, "~panel", "NC*DM", "2*DM", "T wall=22:a75 B wall=22:a75", &[("DM", 66), ("NC", 3), ("NR", 2)]),
    ("BC 162", "Wrap for cans in two rows with finger holes", CANS, "~panel", "NC*DM", "2*DM", "T wall=HP pad=2*DM*0.6:s6 ^cans=DM B wall=HP pad=2*DM*0.6:s5:o1 ^cans=DM", &[("DM", 66), ("NC", 3), ("NR", 2), ("HP", 115)]),
    ("BC 163", "Wrap for cans in two rows with a handle strap", CANS, "~panel", "NC*DM", "2*DM", "T wall=HP pad=2*DM*0.6:s6 ^cans=DM B wall=HP pad=2*DM*0.6:s5:o1 ^cans=DM L ear=HP*0.45:q6:r8:s2 R ear=HP*0.45:q6:r8:s2", &[("DM", 66), ("NC", 3), ("NR", 2), ("HP", 115)]),

    ("CT 117", "Matchbook cover", CARDS, "panel", "L", "B", "B pad=10:a180 T pad=6:a90:s2 pad=B-3:a88:s3", &[("L", 50), ("B", 50)]),
    ("CT 118", "Bottle neck card", CARDS, "frame", "L", "H", "T pad=DM+16:a90", &[("L", 60), ("H", 90), ("DM", 32)]),
    ("CT 119", "Bottle neck card, front and back", CARDS, "frame", "L", "H", "T pad=DM+16:a90 pad=H:a90", &[("L", 60), ("H", 90), ("DM", 32)]),
];

fn build(r: &Row) -> Design {
    let (code, title, folder, base, length, width, sides, sizes) = *r;
    let upside_down = base.starts_with('~');
    let part = Piece { base: if base == "frame" { "frame" } else { "panel" }, length, width, level: -1, upside_down, sides };
    let d = piece(Design::new(code, title, folder, Board::Carton), None, &part).0;
    let leaf = |n: usize| d.uses.iter().enumerate().filter(|(_, u)| u.component == "leaf").nth(n).expect("a panel").0;
    let (first, second) = (leaf(0), if d.uses.iter().filter(|u| u.component == "leaf").count() > 1 { leaf(1) } else { 0 });
    let top = ["tl", "tr"];
    let mut d = match code {
        // The strip runs across the top of the sleeve.
        "SL 105" => d.on("tear_strip", second, &["l1", "r1"]).with("TY", "B*0.45"),
        "SL 108" => d.on("round_hole", second, &["l1", "r1"]).with("RY", "0-B/2").with("RDM", "min(DM,min(L,B)*0.92)"),
        "BC 160" | "BC 161" => {
            let rows = if code == "BC 160" { 1 } else { 2 };
            let d = d.on("hole_grid", 0, &top).with("DM", "DM*0.8").with("HGD", format!("{rows}*DM"));
            if rows == 1 {
                d
            } else {
                fingers(d)
            }
        }
        "BC 162" => fingers(d),
        "BC 163" => d.on("strap", 0, &top),
        "CT 118" | "CT 119" => d.on("round_hole", first, &["l1", "r1"]).with("RY", "0-(DM+16)/2").with("RDM", "min(DM,L-8)"),
        _ => d,
    };
    for (n, v) in sizes {
        d = d.set(n, v);
    }
    d
}

/// Two finger holes in the middle of the top panel, between the cans.
fn fingers(d: Design) -> Design {
    ["W/3", "W*2/3"].into_iter().fold(d, |d, x| d.on("finger_hole", 0, &["tl", "tr"]).with("FGX", x))
}

/// Pillow packs with something cut into them.
fn pillows() -> Vec<Design> {
    let new = |code: &str, title: &str| Design::new(code, title, CURVED, Board::Carton).base("pillow");
    let both = |d: Design, part: &'static str, f: &dyn Fn(Design) -> Design| [["m0", "m1"], ["m1", "m2"]].into_iter().fold(d, |d, e| f(d.on(part, 0, &e)));
    vec![
        new("CV 107", "Pillow pack with a window").on("window", 0, &["m0", "m1"]).with("WW", "L*0.5").with("WH", "H*0.4").with("WY", "0-H*0.2"),
        both(new("CV 108", "Pillow pack with a ribbon hole"), "round_hole", &|d| d.with("RDM", 6).with("RY", "H/2-PD-9")),
        both(new("CV 109", "Pillow pack with a tear strip"), "tear_strip", &|d| d.with("TY", "0-H*0.22")),
        both(new("CV 110", "Pillow pack with a carry handle"), "hand_hole", &|d| d.with("HE", "0-H*0.5+PD+24").with("HW", 75).with("HH", 24))
            .set("L", 200)
            .set("H", 260)
            .set("PD", 30),
    ]
}

pub fn all() -> Vec<Design> {
    ROWS.iter().map(build).chain(pillows()).collect()
}
