//! Parts that go inside a box and hold the goods: platforms, collars, cradles, dividers and
//! cushions. The numbers are our own.

use super::blank::{piece, Piece};
use super::{Board, Design};

const PLATFORMS: &str = "Inserts/Platforms";
const CRADLES: &str = "Inserts/Collars and cradles";
const DIVIDERS: &str = "Inserts/Dividers";
const CUSHIONS: &str = "Inserts/Cushions and corners";

/// Number, title, folder, base, length, width, sides, sizes. A base that starts with `~` hangs upside
/// down, so that its walls are legs. A title that ends with `*` is made of corrugated board.
type Row = (u16, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, i32)]);

#[rustfmt::skip]
const ROWS: &[Row] = &[
    (101, "Platform for one jar, legs on two sides", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H", &[("L", 80), ("B", 80), ("H", 30), ("DM", 55)]),
    (102, "Platform for vials, legs on four sides", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H L wall=H R wall=H", &[("L", 150), ("B", 60), ("H", 35), ("DM", 20), ("NC", 5), ("NR", 2)]),
    (103, "Platform for vials with glued corners", PLATFORMS, "~panel", "L", "B", "T wall=H {tab=min(H-2,14)} B wall=H {tab=min(H-2,14)} L wall=H R wall=H", &[("L", 150), ("B", 60), ("H", 35), ("DM", 20), ("NC", 5), ("NR", 2)]),
    (104, "Platform with feet turned in", PLATFORMS, "~panel", "L", "B", "T wall=H pad=15:s3 B wall=H pad=15:s3", &[("L", 120), ("B", 90), ("H", 35), ("DM", 45), ("NC", 2), ("NR", 1)]),
    (105, "Two decks for vials, holes in both", PLATFORMS, "panel", "L", "B", "T wall=H lid=B:s3 wall=H-1:s4", &[("L", 150), ("B", 60), ("H", 40), ("DM", 20), ("NC", 5), ("NR", 2)]),
    (106, "Platform with two heights", PLATFORMS, "~panel", "L", "B", "T wall=H/2 pad=B:a-90:s3 wall=H/2:a90:s4 B wall=H", &[("L", 120), ("B", 50), ("H", 60), ("DM", 32), ("NC", 3), ("NR", 1)]),
    (107, "Platform with three heights", PLATFORMS, "~panel", "L", "B", "T wall=H/3 pad=B:a-90:s3 wall=H/3:a90:s4 pad=B:a-90:s5 wall=H/3:a90:s6 B wall=H", &[("L", 120), ("B", 40), ("H", 75), ("DM", 26), ("NC", 3), ("NR", 1)]),
    (108, "Ramp that shows the goods at an angle", PLATFORMS, "panel", "L", "B", "T wall=H lid=sqrt(B^2+H^2)-1:a90+atan(H/B):s3 glue=15:a180-atan(H/B):s4:o1", &[("L", 100), ("B", 100), ("H", 50)]),
    (109, "Platform for a phone, flaps hold it at the sides", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H L wall=H R wall=H", &[("L", 160), ("B", 90), ("H", 25)]),
    (110, "Platform for a card, four corner slits", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H L wall=H R wall=H", &[("L", 120), ("B", 85), ("H", 20)]),
    (111, "Platform for a ring, one slit", PLATFORMS, "~panel", "L", "B", "T wall=H {tab=min(H-2,14)} B wall=H {tab=min(H-2,14)} L wall=H R wall=H", &[("L", 60), ("B", 60), ("H", 20)]),
    (112, "Platform for wine glasses, stems slide in *", PLATFORMS, "~panel", "L", "B", "B wall=H", &[("L", 270), ("B", 90), ("H", 60)]),
    (113, "False bottom with finger holes", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H L wall=H R wall=H", &[("L", 180), ("B", 120), ("H", 25)]),
    (114, "Insert for a set of three, openings in different shapes", PLATFORMS, "~panel", "L", "B", "T wall=H B wall=H L wall=H R wall=H", &[("L", 200), ("B", 140), ("H", 35)]),
    (115, "Lifter with two handles for a cake", PLATFORMS, "panel", "L", "B", "L wall=H hand=18 R wall=H hand=18", &[("L", 240), ("B", 240), ("H", 110)]),

    (201, "Collar for a bottle neck, sides go down", CRADLES, "~panel", "L", "L", "T wall=H B wall=H L wall=H R wall=H", &[("L", 85), ("H", 60), ("DM", 32)]),
    (202, "Collar for a bottle neck with glued corners", CRADLES, "~panel", "L", "L", "T wall=H {tab=min(H-2,14)} B wall=H {tab=min(H-2,14)} L wall=H R wall=H", &[("L", 85), ("H", 60), ("DM", 32)]),
    (203, "Holder for a standing bottle, holes for neck and foot", CRADLES, "panel", "L", "B", "B wall=20:s4 T wall=H lid=B:s3 tuck=20:s4", &[("L", 85), ("B", 85), ("H", 220)]),
    (204, "Holder for a lying tube, holes in both ends", CRADLES, "panel", "L", "B", "L wall=H R wall=H", &[("L", 160), ("B", 60), ("H", 60), ("DM", 40)]),
    (205, "Cradle for bottles or pens, round rests *", CRADLES, "panel", "L", "B", "L wall=H R wall=H", &[("L", 240), ("B", 90), ("H", 60), ("DM", 74)]),
    (207, "Cradle for ampoules, double end walls", CRADLES, "panel", "L", "B", "L wall=H inner=H-1:i0 R wall=H inner=H-1:i0", &[("L", 60), ("B", 120), ("H", 20), ("DM", 15)]),
    (208, "Grooves for pens or tubes", CRADLES, "panel", "L", "GW", "T pad=RW:a60:s2 pad=RW:a-120:s3 pad=GW:a60:s4 pad=RW:a60:s5 pad=RW:a-120:s6 pad=GW:a60:s7", &[("L", 140), ("GW", 14), ("RW", 16)]),
    (209, "Holder for a bulb, round openings in both ends *", CRADLES, "frame", "A", "H", "R pad=A pad=A pad=A-1 glue=12:o1", &[("A", 62), ("H", 110)]),
    (210, "Frame that holds a device under a film *", CRADLES, "panel", "L", "B", "T pad=60:a150 B pad=60:a150", &[("L", 260), ("B", 180)]),

    (301, "Zigzag divider, three cells", DIVIDERS, "frame", "W1", "H", "R pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90", &[("W1", 60), ("B", 80), ("H", 70)]),
    (302, "Zigzag divider, five cells", DIVIDERS, "frame", "W1", "H", "R pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90 pad=B:a90 pad=W1:a-90 pad=B:a-90 pad=W1:a90", &[("W1", 45), ("B", 80), ("H", 70)]),
    (303, "Frame with a wall across", DIVIDERS, "frame", "L", "H", "R pad=B pad=L pad=B-1 pad=L/2:a90 pad=B-3:a90", &[("L", 160), ("B", 100), ("H", 60)]),
    (304, "Tray with one rib, two rows", DIVIDERS, "panel", "L", "B", "T pad=H:a90 pad=H:a-180:s3:o-1 pad=B:a90:s4 wall=H:s5 B wall=H", &[("L", 160), ("B", 40), ("H", 20)]),
    (305, "Tray with two ribs, three rows", DIVIDERS, "panel", "L", "B", "T pad=H:a90 pad=H:a-180:s3:o-1 pad=B:a90:s4 wall=H:s5 B pad=H:a90 pad=H:a-180:s3:o-1 pad=B:a90:s4 wall=H:s5", &[("L", 160), ("B", 36), ("H", 20)]),
    (306, "Middle wall with arms that keep bottles apart", DIVIDERS, "frame", "L", "H", "doors=H*0.35 T pad=H:a180 ^doors=H*0.35", &[("L", 140), ("H", 120), ("DM", 68)]),
    (308, "Divider with a wide foot", DIVIDERS, "frame", "L", "H", "B pad=B/2:a90 T pad=H:a180:s1:o-1 pad=B/2:a90:s3", &[("L", 150), ("H", 70), ("B", 100)]),

    (401, "Cushion with folds", CUSHIONS, "panel", "L", "B", "T pad=B:a120:s2 pad=B:a-120:s3 pad=B:a120:s4 pad=B:a-120:s5 pad=B:a120:s6", &[("L", 150), ("B", 35)]),
    (402, "Corner post, triangle *", CUSHIONS, "frame", "B", "H", "R pad=B:a90 pad=B*sqrt(2)-2:a135 glue=B*0.6:a135:o1", &[("B", 60), ("H", 220)]),
    (403, "Corner post, square *", CUSHIONS, "frame", "B", "H", "R pad=B pad=B pad=B-1 glue=B*0.7:o1", &[("B", 45), ("H", 220)]),
    (404, "Corner post with two wings *", CUSHIONS, "frame", "B", "H", "R pad=B:a-90:s5 pad=B:a90:s4 pad=B:a90:s3 L pad=B:a90:s2 pad=B:a90:s6", &[("B", 50), ("H", 220)]),
    (405, "Corner cap for a picture frame *", CUSHIONS, "panel", "B", "B", "R wall=H {<tab=H} T wall=H lid=B", &[("B", 90), ("H", 35)]),
    (406, "End cap with hollow walls *", CUSHIONS, "panel", "L", "B", "T hollow=H B hollow=H L hollow2=H R hollow2=H", &[("L", 260), ("B", 160), ("H", 50)]),
    (407, "Slip sheet with two lips *", CUSHIONS, "panel", "L", "B", "R pad=75:a30:q15 B pad=75:a30:q15", &[("L", 1200), ("B", 1000)]),
    (408, "Liner with a rim that carries a second layer *", CUSHIONS, "base4c", "", "", "", &[("A", 280), ("B", 180), ("H", 110)]),
];

fn build(r: &Row) -> Design {
    let (no, title, folder, base, length, width, text, sizes) = *r;
    let board = if title.ends_with('*') { Board::Corrugated } else { Board::Carton };
    let new = Design::new(&format!("IN {no}"), title.trim_end_matches([' ', '*']), folder, board);
    // Words before the first side cut something into the base itself.
    let mut d = if base == "base4c" {
        let mut d = new.base(base).on("glue_flap", 0, &["b0", "t0"]);
        for i in 0..4 {
            d = d.on("leaf", 0, &[format!("t{i}"), format!("t{}", i + 1)]).with("LH", 30).with("LQ", 31).with("LN", 3);
        }
        d
    } else {
        let upside_down = base.starts_with('~');
        let base = if base.ends_with("frame") { "frame" } else { "panel" };
        let (own, sides) = if text.starts_with("doors") { text.split_once(' ').expect("sides") } else { ("", text) };
        let d = piece(new, None, &Piece { base, length, width, level: -1, upside_down, sides }).0;
        match own {
            "" => d,
            _ => d.on("cell_doors", 0, &["tl", "tr"]).with("CDY", "H*0.35"),
        }
    };
    let top = ["tl", "tr"];
    let grid = |d: Design, part: usize, ends: [&str; 2]| d.on("hole_grid", part, &ends);
    let middle = |d: Design, y: &str| d.on("round_hole", 0, &["bl", "br"]).with("RY", y).with("RDM", "min(DM,min(L,B)*0.92)");
    d = match no {
        101 => middle(d, "B/2"),
        102..=104 => grid(d, 0, top),
        105 => {
            // The hinge of the upper deck runs the same way as the top edge of the lower one.
            let deck = nth_leaf(&d, 1);
            grid(grid(d, 0, top).with("DM", "DM*0.6"), deck, ["l1", "r1"])
        }
        106 => {
            let deck = nth_leaf(&d, 1);
            grid(grid(d, 0, top), deck, ["l1", "r1"])
        }
        107 => {
            let decks = [nth_leaf(&d, 1), nth_leaf(&d, 3)];
            decks.into_iter().fold(grid(d, 0, top), |d, p| grid(d, p, ["l1", "r1"]))
        }
        108 => {
            let slope = nth_leaf(&d, 1);
            d.on("round_hole", slope, &["l1", "r1"]).with("RY", "0-B*0.55").with("RDM", "min(L,B)*0.5")
        }
        109 => d.on("well", 0, &top).with("WLW", "L*0.45").with("WLH", "B*0.75").with("WLY", "B*0.125").with("WLF", "min(H-1,WLW/2-1)"),
        110 => d.on("card_slits", 0, &top).with("BCW", "L*0.72").with("BCH", "B*0.65").with("BCY", "B*0.175"),
        111 => d.on("half_slit", 0, &top).with("HSW", "L*0.45").with("HSY", "B*0.5"),
        112 => d.on("stem_slots", 0, &top).set("SSD", 45),
        113 => d
            .on("round_hole", 0, &["tr", "br"])
            .with("RY", "0-W*0.16")
            .with("RDM", 22)
            .on("round_hole", 0, &["bl", "tl"])
            .with("RY", "0-W*0.16")
            .with("RDM", 22),
        114 => d
            .on("round_hole", 0, &["bl", "tl"])
            .with("RY", "0-L*0.24")
            .with("RDM", "min(L,B)*0.45")
            .on("window", 0, &["tr", "br"])
            .with("WY", "L*0.1")
            .with("WW", "B*0.32")
            .with("WH", "L*0.38")
            .on("window", 0, &["tr", "br"])
            .with("WY", "L*0.1")
            .with("WW", "B*0.32")
            .with("WH", "L*0.38"),
        201 | 202 => d.on("round_hole", 0, &["bl", "br"]).with("RY", "L/2").with("RDM", "min(DM,L*0.92)"),
        203 => {
            let deck = nth_leaf(&d, 2);
            d.on("round_hole", 0, &["bl", "br"])
                .with("RY", "B/2")
                .with("RDM", "min(L,B)*0.88")
                .on("round_hole", deck, &["l1", "r1"])
                .with("RY", "0-B/2")
                .with("RDM", "min(L,B)*0.36")
        }
        204 => {
            let ends = [nth_leaf(&d, 0), nth_leaf(&d, 1)];
            ends.into_iter().fold(d, |d, p| d.on("round_hole", p, &["l1", "r1"]).with("RY", "0-H/2").with("RDM", "min(DM,min(B,H)*0.92)"))
        }
        205 => {
            let walls = [nth_leaf(&d, 0), nth_leaf(&d, 1)];
            walls.into_iter().fold(d, |d, p| d.on("saddles", p, &["l1", "r1"]))
        }
        207 => {
            // A double wall has its rests on the fold, half in each layer.
            let layers = [(0, ["l1", "r1"]), (1, ["r0", "l0"]), (2, ["l1", "r1"]), (3, ["r0", "l0"])].map(|(n, e)| (nth_leaf(&d, n), e));
            layers.into_iter().fold(d, |d, (p, e)| d.on("saddles", p, &e))
        }
        209 => {
            // One flap with a hole at each end of the tube.
            [top, ["br", "bl"]].into_iter().fold(d, |d, ends| {
                let d = d.on("leaf", 0, &ends).with("LH", "A-1").with("LN", 1).with("LI", 1).with("LO", 1).with("LS", 5);
                let flap = d.last();
                d.on("round_hole", flap, &["l1", "r1"]).with("RY", "0-A/2").with("RDM", "A*0.6")
            })
        }
        210 => d.on("window", 0, &top).with("WW", "L*0.7").with("WH", "B*0.7").with("WY", "B*0.15"),
        _ => d,
    };
    for (n, v) in sizes {
        d = d.set(n, v);
    }
    d
}

/// The panel number `n` of those that hang on the base or on each other.
fn nth_leaf(d: &Design, n: usize) -> usize {
    d.uses.iter().enumerate().filter(|(_, u)| u.component == "leaf").nth(n).expect("a panel").0
}

pub fn all() -> Vec<Design> {
    ROWS.iter().map(build).collect()
}
