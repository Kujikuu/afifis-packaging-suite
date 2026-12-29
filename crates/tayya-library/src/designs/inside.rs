//! More of what goes in and around a box: platforms with other openings, dividers, sleeves with
//! windows, pillow packs, and rigid boxes with windows, platforms and ribbons.

use super::blank::{piece, Piece, Reach};
use super::rigid::{covered, new as rigid, sized, Shell, LID};
use super::{Board, Design};

const PLATFORMS: &str = "Inserts/Platforms";
const CRADLES: &str = "Inserts/Collars and cradles";
const DIVIDERS: &str = "Inserts/Dividers";
const CUSHIONS: &str = "Inserts/Cushions and corners";
const SLEEVES: &str = "Folding carton/Sleeves";
const CURVED: &str = "Folding carton/Curved boxes";

/// Code, title, folder, base (`~` for upside down), length, width, sides, sizes.
/// A title that ends with `*` is made of corrugated board.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const LEGS: &str = "T wall=H {tab=min(H-2,14)} B wall=H {tab=min(H-2,14)} L wall=H R wall=H";

#[rustfmt::skip]
const ROWS: &[Row] = &[
    ("IN 120", "Platform with a heart opening", PLATFORMS, "~panel", "L", "B", "T heart=B*0.2:wmin(L,B)*0.55 @", &[("L", "120"), ("B", "100"), ("H", "30")]),
    ("IN 121", "Platform with an oval opening", PLATFORMS, "~panel", "L", "B", "T oval=B*0.2:wL*0.6:hB*0.6 @", &[("L", "120"), ("B", "80"), ("H", "30")]),
    ("IN 122", "Platform with one square opening", PLATFORMS, "~panel", "L", "B", "T window=B*0.2 @", &[("L", "120"), ("B", "80"), ("H", "30"), ("WW", "L*0.6"), ("WH", "B*0.6")]),
    ("IN 123", "Platform for one jar, legs on four sides", PLATFORMS, "~panel", "L", "B", "T round=min(L,B)*0.65:yB*0.5 @", &[("L", "90"), ("B", "90"), ("H", "35")]),
    ("IN 124", "Platform for two jars", PLATFORMS, "~panel", "L", "B", "@", &[("L", "150"), ("B", "75"), ("H", "35"), ("DH1", "min(L/2,B)*0.7")]),
    ("IN 125", "Platform for four jars", PLATFORMS, "~panel", "L", "B", "@", &[("L", "150"), ("B", "150"), ("H", "35"), ("DH1", "min(L,B)*0.35")]),
    ("IN 126", "Platform for nine chocolates", PLATFORMS, "~panel", "L", "B", "@", &[("L", "120"), ("B", "120"), ("H", "18"), ("DH1", "min(L,B)*0.25")]),
    ("IN 127", "Platform with a handle strap", PLATFORMS, "~panel", "L", "B", "T strap=B*0.5 @", &[("L", "180"), ("B", "120"), ("H", "25")]),
    ("IN 128", "Platform with a coin slot", PLATFORMS, "~panel", "L", "B", "T coin=B*0.5 @", &[("L", "80"), ("B", "80"), ("H", "20")]),
    ("IN 129", "Raised floor, plain, legs on two sides", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H", &[("L", "180"), ("B", "120"), ("H", "25")]),
    ("IN 130", "Raised floor, plain, glued corners", PLATFORMS, "~panel", "L", "B", "@", &[("L", "180"), ("B", "120"), ("H", "25")]),
    ("IN 131", "Low tray that lifts out, with two handles", PLATFORMS, "panel", "L", "B", "T wall=H {tab=14} B wall=H {tab=14} L wall=H+20:r10 hand=18 R wall=H+20:r10 hand=18", &[("L", "180"), ("B", "120"), ("H", "25"), ("HW", "45"), ("HH", "14")]),

    ("IN 220", "Collar for a jar lid", CRADLES, "~panel", "L", "L", "T round=L*0.72:yL*0.5 wall=H B wall=H L wall=H R wall=H", &[("L", "90"), ("H", "20")]),
    ("IN 221", "Holder for a round tin, holes above and below", CRADLES, "panel", "L", "B", "T round=min(L,B)*0.7:yB*0.5 wall=H lid=B:s3 round=min(L,B)*0.7:yB*0.5 wall=H-1:s4", &[("L", "90"), ("B", "90"), ("H", "50")]),
    ("IN 222", "Cradle with two walls and round openings", CRADLES, "panel", "L", "B", "T wall=H round=H*0.6:yH*0.5 B wall=H round=H*0.6:yH*0.5", &[("L", "80"), ("B", "140"), ("H", "60")]),

    ("IN 320", "Zigzag divider, seven cells", DIVIDERS, "frame", "W1", "H", "R pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90 pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90 pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90", &[("W1", "40"), ("B", "80"), ("H", "70")]),
    ("IN 321", "Wall with two wings", DIVIDERS, "frame", "L", "H", "R pad=B:a90 L pad=B:a90", &[("L", "120"), ("B", "90"), ("H", "70")]),
    ("IN 322", "Divider shaped like an H", DIVIDERS, "frame", "L", "H", "R pad=B/2:a90 L pad=B/2:a-90", &[("L", "120"), ("B", "90"), ("H", "70")]),
    ("IN 323", "Double wall that stands by itself", DIVIDERS, "frame", "L", "H", "T pad=25 pad=H", &[("L", "150"), ("H", "70")]),
    ("IN 324", "Frame with four walls", DIVIDERS, "frame", "L", "H", "R pad=B pad=L pad=B glue=15:o1", &[("L", "150"), ("B", "100"), ("H", "60")]),

    ("IN 420", "Corner post with a folded core *", CUSHIONS, "frame", "B", "H", "R pad=B:a90 pad=20:a90 pad=B-20:a90 pad=B-20:a-90 pad=20:a90", &[("B", "60"), ("H", "220")]),
    ("IN 421", "Edge protector in the shape of a U *", CUSHIONS, "frame", "B", "H", "R pad=H*0.15:a90 L pad=H*0.15:a90", &[("B", "40"), ("H", "400")]),
    ("IN 422", "Edge protector in the shape of an L *", CUSHIONS, "frame", "B", "H", "R pad=B:a90", &[("B", "60"), ("H", "400")]),
    ("IN 423", "Liner for three sides *", CUSHIONS, "frame", "L", "H", "R pad=B:a90 L pad=B:a90", &[("L", "280"), ("B", "180"), ("H", "200")]),
    ("IN 424", "Liner for four sides *", CUSHIONS, "frame", "L", "H", "R pad=B pad=L pad=B-1", &[("L", "280"), ("B", "180"), ("H", "200")]),

    ("SL 120", "Sleeve with a window", SLEEVES, "panel", "L", "B", "T wall=H lid=B window=B*0.2 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35"), ("WW", "L*0.65"), ("WH", "B*0.6")]),
    ("SL 121", "Sleeve with a round window", SLEEVES, "panel", "L", "B", "T wall=H lid=B round=B*0.65:yB*0.5 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 122", "Sleeve with an oval window", SLEEVES, "panel", "L", "B", "T wall=H lid=B oval=B*0.2:wL*0.65:hB*0.6 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 123", "Sleeve with a heart window", SLEEVES, "panel", "L", "B", "T wall=H lid=B heart=B*0.22:wB*0.6 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 124", "Sleeve with a window with a round top", SLEEVES, "frame", "L", "H", "R wall=B wall=L wall=B glue=18:o1 T arch=H*0.18:wL*0.6:hH*0.6", &[("L", "90"), ("B", "40"), ("H", "140")]),
    ("SL 125", "Sleeve with air slots in the sides", SLEEVES, "panel", "L", "B", "T wall=H vents=H*0.2:hH*0.6 lid=B wall=H:s10 vents=H*0.2:hH*0.6 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "45")]),
    ("SL 126", "Sleeve with a tear-out opening", SLEEVES, "panel", "L", "B", "T wall=H lid=B slot=0-B*0.5 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 127", "Sleeve with a handle strap", SLEEVES, "panel", "L", "B", "T wall=H lid=B strap=B*0.5 wall=H:s10 glue=20:s11:o-1", &[("L", "220"), ("B", "140"), ("H", "70")]),
    ("SL 128", "Sleeve with a coin slot", SLEEVES, "panel", "L", "B", "T wall=H lid=B coin=B*0.5 wall=H:s10 glue=20:s11:o-1", &[("L", "120"), ("B", "90"), ("H", "60")]),
    ("SL 129", "Sleeve with three sides", SLEEVES, "panel", "L", "B", "T wall=B:a120 wall=B:a120:s3 glue=18:a120:s4:o1", &[("L", "180"), ("B", "60")]),
    ("SL 130", "Sleeve with five sides, like a house", SLEEVES, "panel", "L", "B", "T wall=H lid=B*0.62:a90-acos(0.5/0.62):s3 lid=B*0.62:a2*acos(0.5/0.62):s4 wall=H:a90-acos(0.5/0.62):s10 glue=18:s11:o-1", &[("L", "120"), ("B", "80"), ("H", "60")]),
    ("SL 131", "Sleeve with six sides", SLEEVES, "panel", "L", "B", "T wall=B:a60 wall=B:a60:s3 wall=B:a60:s4 wall=B:a60:s5 wall=B:a60:s6 glue=15:a60:s7:o1", &[("L", "150"), ("B", "40")]),
    ("SL 132", "Sleeve with ends turned in", SLEEVES, "panel", "L", "B", "T wall=H lid=B {inner=20:s2} wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 133", "Sleeve with a header and a hanging hole", SLEEVES, "frame", "L", "H", "R wall=B wall=L wall=B glue=18:o1 T pad=40:a0:r8 euro=14", &[("L", "90"), ("B", "30"), ("H", "120")]),
    ("SL 134", "Sleeve closed at one end, thumb cut at the other", SLEEVES, "panel", "L", "B", "R wall=H-1:s12:i1 tuck=18:s13 T wall=H lid=B {<thumb=12} wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
    ("SL 135", "Sleeve that opens with a perforated line", SLEEVES, "panel", "L", "B", "T wall=H lid=B tear=B*0.5 wall=H:s10 glue=20:s11:o-1", &[("L", "160"), ("B", "100"), ("H", "35")]),
];

fn build(r: &Row) -> Design {
    let (code, title, folder, base, length, width, sides, sizes) = *r;
    let board = if title.ends_with('*') { Board::Corrugated } else { Board::Carton };
    let new = Design::new(code, title.trim_end_matches([' ', '*']), folder, board);
    // `@` stands for legs on four sides; what comes before it is cut into the platform.
    let text = if sides.starts_with("T ") && sides.ends_with('@') { sides.replace('@', LEGS.trim_start_matches("T ")) } else { sides.replace('@', LEGS) };
    let upside_down = base.starts_with('~');
    let base = if base.ends_with("frame") { "frame" } else { "panel" };
    let mut d = piece(new, None, &Piece { base, length, width, level: -1, upside_down, sides: &text }).0;
    // Round openings in rows: goods in a row, rows.
    if let Some((nc, nr)) = match code {
        "IN 124" => Some((2, 1)),
        "IN 125" => Some((2, 2)),
        "IN 126" => Some((3, 3)),
        _ => None,
    } {
        let (across, down) = (format!("L/{nc}"), format!("B/{nr}"));
        d = d.on("deck_holes", 0, &["tl", "tr"]).with("NC", nc).with("NR", nr).with("DM", across).with("DHR", "DH1").with("DPY", down);
        d = d.note("DH1 is the size of the holes.");
    }
    for (n, v) in sizes {
        d = d.set(n, v);
    }
    d
}

/// Strips that slot into each other: how many each way.
fn grids() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, along, across) in [
        (330, "Cross in carton, four cells", 1, 1),
        (331, "Grid in carton, six cells", 2, 1),
        (332, "Grid in carton, nine cells", 2, 2),
        (333, "Grid in carton, twelve cells", 3, 2),
        (334, "Grid in carton, sixteen cells", 3, 3),
        (335, "Grid in carton, twenty-four cells", 5, 3),
    ] {
        let d = Design::new(&format!("IN {no}"), title, DIVIDERS, Board::Carton).base("divider");
        let with = |d: Design, l: &str, slots: i32, up: &str| d.with("DL", l).with("DN", slots).with("DH2", "H").with("DU", up);
        let d = with(d, "L", along, "No").on("beyond", 0, &["l0", "r0"]).with("OFF", "H+15");
        let mut d = with(d.on("divider", 1, &["s", "e"]), "B", across, "Yes");
        d.pieces = 2;
        v.push(sized(d, 160, 120, 30).note(&format!("Cut {across} of the long strip and {along} of the short one.")));
    }
    v
}

fn pillows() -> Vec<Design> {
    let new = |no: u32, title: &str| Design::new(&format!("CV {no}"), title, CURVED, Board::Carton).base("pillow");
    let front = ["m0", "m1"];
    vec![
        new(111, "Pillow pack with a round window").on("round_hole", 0, &front).with("RDM", "min(L,H)*0.45").with("RY", 0),
        new(112, "Pillow pack with a heart window").on("heart_window", 0, &front).with("HTW", "min(L,H)*0.45").with("HTY", "0-H*0.2"),
        new(113, "Pillow pack with an oval window").on("oval_window", 0, &front).with("OWW", "L*0.55").with("OWH", "H*0.35").with("OWY", "0-H*0.175"),
        new(114, "Pillow pack with a hanging hole")
            .on("euro_hole", 0, &front)
            .with("EY", "0-H*0.5+PD+8")
            .on("euro_hole", 0, &["m1", "m2"])
            .with("EY", "0-H*0.5+PD+8")
            .set("H", 180),
    ]
}

/// Rigid boxes with something cut into the lid or lying in the base.
fn rigids() -> Vec<Design> {
    let mut v = Vec::new();
    let window = |d: Design, part: usize, kind: &str, b: &str| {
        let ends = ["tl", "tr"];
        match kind {
            "round" => d.on("round_hole", part, &ends).with("RDM", "min(L,B)*0.6").with("RY", format!("0-({b})/2")),
            "heart" => d.on("heart_window", part, &ends).with("HTW", "min(L,B)*0.6").with("HTY", format!("({b})/2-min(L,B)*0.28")),
            _ => d.on("oval_window", part, &ends).with("OWW", "L*0.65").with("OWH", "B*0.6").with("OWY", format!("({b}-B*0.6)/2")),
        }
    };
    for (no, title, kind) in [(160, "Lid with a round window", "round"), (161, "Lid with a heart window", "heart"), (162, "Lid with an oval window", "oval")] {
        let mut before = None;
        let (d, _, _) = covered(rigid(no, title), &mut before, &Shell("L", "B", "H", 0), false);
        let (d, board, cover) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 1), true);
        let d = window(d, board, kind, "B+2*GT+1");
        let d = window(d, cover, kind, "B+4*GT+1");
        v.push(sized(d, 200, 150, 50).set("LH0", 25).note("LH0 is the height of the lid."));
    }
    // Goods in the base: a floor that lifts them, a hole for one jar, a card with slits.
    for (no, title, what) in [
        (163, "Lid and base with a raised floor", "floor"),
        (164, "Lid and base with a platform for one jar", "jar"),
        (165, "Lid and base with a platform for a card", "card"),
        (166, "Lid and base with a tray that lifts out", "tray"),
        (167, "Lid and base with a frame", "frame"),
    ] {
        let mut before = None;
        let (d, _, _) = covered(rigid(no, title), &mut before, &Shell("L", "B", "H", 0), false);
        let legs = "T pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90";
        let walls = "T wall=HI {tab=12} B wall=HI {tab=12} L wall=HI R wall=HI";
        let (text, down) = if what == "tray" { (walls, false) } else { (legs, true) };
        let (mut d, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L-2", width: "B-2", level: 1, upside_down: down, sides: text });
        let ends = ["tl", "tr"];
        d = match what {
            "jar" => d.on("round_hole", r.part, &ends).with("RDM", "min(L,B)*0.6").with("RY", "0-(B-2)/2"),
            "card" => d.on("card_slits", r.part, &ends).with("BCW", "L*0.7").with("BCH", "B*0.6").with("BCY", "B*0.2"),
            "frame" => d.on("window", r.part, &ends).with("WW", "L*0.75").with("WH", "B*0.7").with("WY", "B*0.15"),
            _ => d,
        };
        before = Some(r);
        let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 2), true);
        v.push(sized(d, 180, 140, 60).set("LH0", 25).set("HI", "H*0.5").note("LH0 is the height of the lid, HI of what lies in the base."));
    }
    // Boxes that stand up: a tall base and a lid on top, and one for a bottle.
    for (no, title, l, h, lid) in [(168, "Tall lid and base for a candle", 90, 110, "H*0.35"), (169, "Tall lid and base for a bottle", 100, 330, "H*0.3")] {
        let mut before = None;
        let (d, _, _) = covered(rigid(no, title), &mut before, &Shell("L", "B", "H", 0), false);
        let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 1), true);
        v.push(sized(d, l, l, h).set("LH0", lid).note("LH0 is the height of the lid."));
    }
    // Two boxes on each other under one lid.
    let mut before: Option<Reach> = None;
    let (d, _, _) = covered(rigid(170, "Two bases on each other and a lid"), &mut before, &Shell("L", "B", "H", 0), false);
    let (d, _, _) = covered(d, &mut before, &Shell("L", "B", "H", 1), false);
    let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 2), true);
    v.push(sized(d, 180, 140, 40).set("LH0", 25).note("LH0 is the height of the lid."));
    v
}

pub fn all() -> Vec<Design> {
    [ROWS.iter().map(build).collect(), grids(), pillows(), rigids()].concat()
}
