//! ECMA groups E and F: wraps around cans and bottles, and boxes that fit no other group.
//! The numbers come from the public index; the shapes are our own reading of its titles.

use super::blank::{piece, tray, Piece};
use super::{Board, Design};

const E: &str = "Folding carton/ECMA E, wraps";
const F: &str = "Folding carton/ECMA F, other boxes";

/// Number, title, length and width of the top, sides, and the goods: diameter or box, height, rows.
struct Wrap {
    no: &'static str,
    title: &'static str,
    /// Goods stand below a sunken top.
    sunken: bool,
    locked: bool,
    closed_ends: bool,
    /// The necks come through holes in the top.
    necks: bool,
    handle: bool,
    round: bool,
    rows: u8,
}

const fn wrap(no: &'static str, title: &'static str, rows: u8, round: bool) -> Wrap {
    Wrap { no, title, sunken: false, locked: false, closed_ends: true, necks: false, handle: false, round, rows }
}

const WRAPS: &[Wrap] = &[
    wrap("E10.20.00.00", "Cans in one row, glued", 1, true),
    Wrap { closed_ends: false, ..wrap("E10.21.00.00", "Cans in one row, glued, open ends", 1, true) },
    Wrap { locked: true, ..wrap("E10.30.00.00", "Cans in one row, locked", 1, true) },
    Wrap { locked: true, closed_ends: false, ..wrap("E10.31.00.00", "Cans in one row, locked, open ends", 1, true) },
    Wrap { sunken: true, ..wrap("E11.20.00.00", "Cans in one row, sunken top, glued", 1, true) },
    Wrap { sunken: true, locked: true, ..wrap("E11.30.00.00", "Cans in one row, sunken top, locked", 1, true) },
    wrap("E12.20.00.00", "Cans in two rows, glued", 2, true),
    Wrap { locked: true, ..wrap("E12.30.00.00", "Cans in two rows, locked", 2, true) },
    Wrap { sunken: true, ..wrap("E13.20.00.00", "Cans in two rows, sunken top, glued", 2, true) },
    Wrap { sunken: true, locked: true, ..wrap("E13.30.00.00", "Cans in two rows, sunken top, locked", 2, true) },
    Wrap { closed_ends: false, ..wrap("E20.10.00.00", "Bottles in one row, covered caps", 1, true) },
    Wrap { necks: true, closed_ends: false, ..wrap("E21.10.00.00", "Bottles in one row, necks outside", 1, true) },
    Wrap { necks: true, ..wrap("E21.20.00.00", "Bottles in one row, necks outside, closed ends", 1, true) },
    Wrap { closed_ends: false, ..wrap("E22.10.00.00", "Bottles in two rows, covered caps", 2, true) },
    wrap("E22.20.00.00", "Bottles in two rows, covered caps, closed ends", 2, true),
    Wrap { handle: true, ..wrap("E22.22.00.00", "Bottles in two rows, with a handle", 2, true) },
    Wrap { necks: true, closed_ends: false, ..wrap("E23.10.00.00", "Bottles in two rows, necks outside", 2, true) },
    Wrap { necks: true, ..wrap("E23.20.00.00", "Bottles in two rows, necks outside, closed ends", 2, true) },
    wrap("E30.20.00.00", "Boxes in one row, glued", 1, false),
    Wrap { locked: true, ..wrap("E30.30.00.00", "Boxes in one row, locked", 1, false) },
    wrap("E31.20.00.00", "Boxes in two rows, glued", 2, false),
    Wrap { handle: true, ..wrap("E31.22.00.00", "Boxes in two rows, with a handle", 2, false) },
];

impl Wrap {
    fn design(&self) -> Design {
        let bottles = self.no.starts_with("E2");
        // Everything hangs on the top panel, which is as long as the goods in a row.
        let bottom = |male: bool| match (self.locked, male) {
            (true, true) => "male=NR*DM*0.5+14".to_string(),
            (true, false) => "female=NR*DM*0.5+10".to_string(),
            (false, true) => "pad=NR*DM*0.6:s6".to_string(),
            (false, false) => "pad=NR*DM*0.6:s5:o1".to_string(),
        };
        let side = |edge: &str, male: bool| {
            let mut s = format!("{edge} ");
            if edge == "T" && self.necks {
                s += "holes=DM ";
            }
            if edge == "T" && self.handle {
                s += "hand=NR*DM*0.5 ";
            }
            s += if self.sunken { "pad=RD:a-90:s2 wall=HP+RD:a180:s3 " } else { "wall=HP:s3 " };
            s += &bottom(male);
            s + if self.round && !bottles { " ^cans=DM " } else { " " }
        };
        let mut sides = side("T", true) + &side("B", false);
        if self.closed_ends {
            sides += "L ear=HP*0.45:q6:r8:s2 R ear=HP*0.45:q6:r8:s2";
        }
        let d = Design::new(self.no, self.title, E, Board::Carton);
        let mut d = piece(d, None, &Piece { base: "panel", length: "NC*DM", width: "NR*DM", level: -1, upside_down: true, sides: &sides }).0;
        d = d.set("NC", if self.rows == 1 { 4 } else { 3 }).set("NR", self.rows);
        d = if bottles {
            d.set("DM", 62).set("HP", if self.necks { 150 } else { 215 })
        } else if self.round {
            d.set("DM", 66).set("HP", 115)
        } else {
            d.set("DM", 70).set("HP", 90)
        };
        if self.necks {
            d = d.set("ND", 30);
        }
        if self.sunken {
            d = d.set("RD", 12);
        }
        d.note("NC is the number of goods in a row, NR the rows, DM the size of one, HP its height.")
    }
}

/// Boxes that are one flat panel with others around it: number, title, base, length, width, sides, sizes.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const OTHERS: &[Row] = &[
    ("E40.50.00.00", "Bar sleeve, glued", "panel", "L", "B", "T wall=H lid=B wall=H:s10 glue=B*0.5:s11:o0", &[("L", "150"), ("B", "60"), ("H", "12")]),
    ("E40.80.00.00", "Bar wrap, folded", "panel", "L", "B", "T wall=H lid=B B wall=H {tab=12} L wall=H R wall=H", &[("L", "150"), ("B", "60"), ("H", "12")]),
    (
        "E40.81.00.00",
        "Bar folder, locked",
        "panel",
        "L",
        "B",
        "T wall=H lid=B tuck=H:r4 B wall=H {tab=12} L wall=H R wall=H",
        &[("L", "150"), ("B", "70"), ("H", "14")],
    ),
    (
        "E40.82.00.00",
        "Bar folder with tuck and dust flaps",
        "panel",
        "L",
        "B",
        "T wall=H {tab=12} lid=B {ear=H} tuck=H:r4 B wall=H {tab=12} L wall=H dust=20 R wall=H dust=20",
        &[("L", "150"), ("B", "70"), ("H", "14")],
    ),
    (
        "F10.11.00.00",
        "Double sleeve",
        "frame",
        "L",
        "H",
        "R wall=B wall=L/2-d() wall=B-2*d() glue=12:a-90:s3:o0 L wall=B wall=L/2-d() wall=B-2*d() glue=12:a-90:s3:o0",
        &[("L", "120"), ("B", "45"), ("H", "90")],
    ),
    (
        "F20.41.00.00",
        "Hinged lid pack",
        "frame",
        "L",
        "H-LB",
        "B wall=B wall=H*0.72 {tab=B-1} T pad=LB:a0 {ear=B-1:q0:r0:o0} lid=B cover=LB:a90:o-1 L ear=B-0.5:q0:r2:s3:o0 R ear=B-0.5:q0:r2:s3:o0",
        &[("L", "56"), ("B", "23"), ("H", "88"), ("LB", "32")],
    ),
    (
        "F20.60.00.00",
        "Tray with a hinged glued cover",
        "panel",
        "L",
        "B",
        "T wall=H {tab=14} lid=B+2*d() {ear=H-1:q0:r2:o0} cover=H-1:a90:o-1 {tab=12} B wall=H {tab=14} L wall=H R wall=H",
        &[("L", "150"), ("B", "100"), ("H", "25")],
    ),
    (
        "F50.01.00.00",
        "Open sleeve for display",
        "panel",
        "L",
        "B",
        "T wall=H lid=B wall=H:s10 glue=15:s11 L tuck=20:s12:r8 R tuck=20:s12:r8",
        &[("L", "120"), ("B", "60"), ("H", "60")],
    ),
    (
        "F60.01.00.00",
        "Flat wallet with tuck flap",
        "panel",
        "L",
        "B",
        "B wall=B-2:a180:s2:i0.5 T lid=TH:a180:s9:q8:r10 L glue=12:a180:q8:r2 R glue=12:a180:q8:r2",
        &[("L", "150"), ("B", "110"), ("TH", "35")],
    ),
    (
        "F60.02.00.00",
        "Flat wallet with a deep flap",
        "panel",
        "L",
        "B",
        "B wall=B-2:a180:s2:i0.5 T lid=TH:a180:s9:q25:r12 L glue=12:a180:q8:r2 R glue=12:a180:q8:r2",
        &[("L", "160"), ("B", "115"), ("TH", "60")],
    ),
    (
        "F60.11.00.00",
        "Wallet with a spine",
        "panel",
        "L",
        "B",
        "B wall=H wall=B-2 T wall=H:s8 lid=TH:s9:r10 L glue=H:s1 {<glue=10} R glue=H:s1",
        &[("L", "160"), ("B", "115"), ("H", "10"), ("TH", "50")],
    ),
    ("F60.91.00.00", "Folder without end flap", "panel", "L", "B", "R pad=L-1:a180:s5 {<glue=12:a180}", &[("L", "120"), ("B", "180")]),
    (
        "F60.92.00.00",
        "Folder with end flap",
        "panel",
        "L",
        "B",
        "R pad=H:s4 pad=L-1:s5 T lid=30:a180:s9:q10:r6 B glue=14:a180:q4",
        &[("L", "120"), ("B", "180"), ("H", "6")],
    ),
    ("F80.01.00.00", "Flat inlay", "panel", "L", "B", "", &[("L", "120"), ("B", "80")]),
    ("F80.02.00.00", "Inlay with two side panels", "panel", "L", "B", "L pad=H:a-90 R pad=H:a-90", &[("L", "120"), ("B", "80"), ("H", "20")]),
    (
        "F80.03.00.00",
        "Inlay with four side panels",
        "panel",
        "L",
        "B",
        "L pad=H:a-90 R pad=H:a-90 T pad=H:a-90 B pad=H:a-90",
        &[("L", "120"), ("B", "80"), ("H", "20")],
    ),
    (
        "F80.11.00.00",
        "Platform for five bottles",
        "panel",
        "L",
        "B",
        "T holes=L/5 pad=H:a-90 pad=15:a-90:s3 B pad=H:a-90 pad=15:a-90:s3 L pad=H:a-90 R pad=H:a-90",
        &[("L", "250"), ("B", "50"), ("H", "30")],
    ),
    (
        "F80.13.00.00",
        "Platform for three bottles",
        "panel",
        "L",
        "B",
        "T holes=L/3 pad=H:a-90 pad=15:a-90:s3 B pad=H:a-90 pad=15:a-90:s3 L pad=H:a-90 R pad=H:a-90",
        &[("L", "180"), ("B", "60"), ("H", "30")],
    ),
    (
        "F80.21.00.00",
        "Two compartments",
        "frame",
        "L",
        "H",
        "R wall=B wall=L/2-d() wall=B-2*d() L wall=B wall=L/2-d() wall=B-2*d()",
        &[("L", "120"), ("B", "50"), ("H", "60")],
    ),
    (
        "F80.22.00.00",
        "Three compartments",
        "frame",
        "L",
        "H",
        "R wall=B wall=L/3-d() wall=B-2*d() L wall=B wall=L/3-d() wall=B-2*d()",
        &[("L", "150"), ("B", "50"), ("H", "60")],
    ),
    (
        "F80.23.00.00",
        "Slanted compartments",
        "frame",
        "L",
        "H",
        "R wall=B wall=L/2:s2 wall=sqrt((L/2)^2+B^2)-4:a180-atan2(B,L/2):s3",
        &[("L", "140"), ("B", "60"), ("H", "60")],
    ),
    ("F80.51.00.00", "Single card", "panel", "L", "B", "", &[("L", "90"), ("B", "55")]),
    ("F80.52.00.00", "Folded card", "panel", "L", "B", "R pad=L-1:a180:s2", &[("L", "105"), ("B", "148")]),
    ("F80.53.00.00", "Card folded in three", "panel", "L", "B", "R pad=L-1:a180:s2 L pad=L-2:a180:s3:o-1", &[("L", "99"), ("B", "210")]),
];

pub(super) fn row((no, title, base, length, width, sides, sizes): &Row, folder: &str, board: Board) -> Design {
    let d = Design::new(no, title, folder, board);
    let mut d = piece(d, None, &Piece { base, length, width, level: -1, upside_down: false, sides }).0;
    for (n, v) in *sizes {
        d = d.set(n, v);
    }
    d
}

/// Food boxes with walls that lean out: a tray, and one with a lid of the same shape.
fn sloping(no: &str, title: &str, with_lid: bool) -> Design {
    // Walls get wider towards their edge, so the slant is below 0. SL is the slope.
    let lean = "atan(SL)";
    let wall = format!("wall=HS:a90-{lean}:q0-H*SL {{glue=14:aacos(SL^2/(1+SL^2)):q11:o1}}");
    let plain = format!("wall=HS:a90-{lean}:q0-H*SL");
    let lid = if with_lid {
        // The back wall of the lid narrows again, then come its top and its other walls.
        format!("pad=HS:a2*{lean}:q H*SL:s7 {{glue=14:aacos(SL^2/(1+SL^2)):q11:o1}} lid=B:a90-{lean}:s8 {{{plain}}} cover=HS:a90-{lean}:q0-H*SL:s8 {{glue=14:aacos(SL^2/(1+SL^2)):q11:o1}}").replace("q H", "qH")
    } else {
        String::new()
    };
    let sides = format!("T {wall} {lid} B {wall} L {plain} R {plain}");
    let d = tray(Design::new(no, title, F, Board::Carton), "L", "B", &sides);
    d.set("L", 100)
        .set("B", 100)
        .set("H", 38)
        .set("SL", 0.25)
        .set("HS", "H*sqrt(1+SL^2)")
        .note("SL is how far the walls lean out for each millimetre of height.")
}

fn two_trays() -> Design {
    let d = Design::new("F10.82.00.00", "Lid and base", F, Board::Carton);
    let sides = "T wall=H {tab=14} B wall=H {tab=14} L wall=H R wall=H";
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides });
    let lid = sides.replace("wall=H", "wall=LH0");
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+3*d()+0.6", width: "B+3*d()+0.6", level: 1, upside_down: true, sides: &lid });
    d.set("L", 140).set("B", 100).set("H", 45).set("LH0", 25).note("LH0 is the height of the lid.")
}

/// Boxes that get their shape from curved fold lines.
fn curved() -> Vec<Design> {
    let new = |code: &str, title: &str, base: &'static str| Design::new(code, title, "Folding carton/Curved boxes", Board::Carton).base(base);
    vec![
        new("F70.01.00.00", "Pillow pack", "pillow"),
        new("CV 101", "Pillow pack, long and flat", "pillow").set("L", 90).set("H", 230).set("PD", 12),
        new("CV 102", "Pillow pack, small and deep", "pillow").set("L", 80).set("H", 80).set("PD", 18),
        new("CV 103", "Scoop for fries", "scoop"),
        new("CV 104", "Scoop for popcorn, same height all around", "scoop").set("L", 120).set("H", 170).set("HF", "H"),
        new("CV 105", "Scoop for fries, wider at the top", "scoop").set("L", 80).set("LT", "L*1.5").set("PT", "PD*LT/L"),
        new("CV 106", "Pillow pack, narrower at one end", "pillow_tapered"),
    ]
}

pub fn all() -> Vec<Design> {
    let mut v: Vec<Design> = WRAPS.iter().map(Wrap::design).collect();
    v.extend(OTHERS.iter().map(|r| row(r, if r.0.starts_with('E') { E } else { F }, Board::Carton)));
    v.push(two_trays());
    v.extend(curved());
    v.push(sloping("F40.62.00.00", "Food tray with sloping walls", false));
    v.push(sloping("F40.71.00.00", "Burger box", true));
    v
}
