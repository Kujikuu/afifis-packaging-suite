//! More bags, envelopes, folders, cards and calendars, and the small printed things that shops use:
//! header cards, blister cards, tags and bands. The numbers are our own.

use super::blank::{piece, tray, Piece};
use super::ecma_a::{BOTTOM, TOP};
use super::{Board, Design};

pub(super) type Sizes = &'static [(&'static str, &'static str)];
/// Number, title, base, length, width, sides, sizes.
pub(super) type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, Sizes);

pub(super) fn new(no: &str, title: &str, folder: &str) -> Design {
    Design::new(no, title, folder, Board::Carton)
}

pub(super) fn sized(mut d: Design, sizes: Sizes) -> Design {
    for (n, v) in sizes {
        d = d.set(n, v);
    }
    d
}

/// Seams on both sides and the bottom for a bag of two panels.
pub(super) const FLAT_BAG: &str = "B wall=B-2:a180:s2:i0.5 L glue=12:a180:q6:r2 R glue=12:a180:q6:r2";

/// A glued paper bag without a top: closed at the bottom, and with a crease in both sides.
pub(super) fn bag(no: &str, title: &str, bottom: &'static str) -> Design {
    let mut d = new(no, title, "Bags").base("base4").on("glue_flap", 0, &["b0", "t0"]).on(bottom, 0, BOTTOM).mirrored();
    // The block bottom has no cuts.
    if bottom != "web_seal" {
        d = d.with("LP", 1);
    }
    d.on("bag_gusset", 0, &["t1", "t2"]).on("bag_gusset", 0, &["t3", "t4"]).set("SF", 20).set("GL", 18).set("GLA", 5)
}

/// A panel over the opening, and one more that goes down over the front.
pub(super) fn over_the_front(d: Design) -> Design {
    let d = d.on("leaf", 0, &["t2", "t3"]).with("LH", "B").with("LS", 6).with("LN", 1);
    let lid = d.last();
    d.on("leaf", lid, &["l1", "r1"])
}

fn bags() -> Vec<Design> {
    const FOLDER: &str = "Bags";
    let front = |d: Design| d.on("front_here", 0, &["t0", "t1"]);
    let hands = |d: Design| d.on("hand_hole", 0, &["t0", "t1"]).on("hand_hole", 0, &["t2", "t3"]).set("HW", 80).set("HH", 25).set("HE", 40);
    let window = |d: Design| d.on("window", 0, &["t0", "t1"]).with("WW", "W*0.6").with("WH", "H*0.4").with("WY", "H*0.35");
    let holes = |d: Design| {
        let mut d = d;
        for ends in [["t0", "t1"], ["t2", "t3"]] {
            d = d.on("cord_holes", 0, &ends);
        }
        d
    };
    let flap = |d: Design, depth: &str| over_the_front(d).with("LH", depth).with("LS", 7).with("LO", -1).with("LR", 12).with("LN", 6);
    let mut v = vec![
        front(window(bag("BG 109", "Carrier bag with cord handles and a window", "web_seal").on("bag_top", 0, TOP))),
        front(hands(bag("BG 110", "Carrier bag with cut-out handles, crash-lock bottom", "crash_lock"))),
        front(holes(bag("BG 111", "Gift bag with cord holes, snap-lock bottom", "snap_lock"))),
        front(flap(bag("BG 112", "Bag with a flap over the front", "web_seal"), "H*0.3")),
        front(bag("BG 113", "Coffee bag, sealed top and bottom", "web_seal").on("web_seal", 0, TOP)),
    ];
    let mut waves = bag("BG 114", "Food bag with a wavy edge", "web_seal");
    for i in 0..4 {
        waves = waves.on("wave_edge", 0, &[TOP[i], TOP[i + 1]]).with("WVN", if i % 2 == 0 { 14 } else { 9 }).with("WVH", 4);
    }
    v.push(front(waves));
    v.push(front(window(bag("BG 115", "Bread bag with a window", "web_seal"))));
    let sizes: [[i32; 3]; 7] = [[240, 100, 320], [240, 100, 300], [180, 90, 240], [220, 90, 300], [90, 60, 260], [180, 110, 320], [160, 90, 340]];
    let mut v: Vec<Design> = v.into_iter().zip(sizes).map(|(d, [a, b, h])| d.set("A", a).set("B", b).set("H", h)).collect();
    // A wall in the middle keeps two bottles apart.
    let mut d = new("BG 116", "Bag for two bottles with a divider", FOLDER).base("base4");
    for (i, depth) in ["B-1", "A/2", "B-4*d()-1"].into_iter().enumerate() {
        let ends = if i == 0 { ["b0", "t0"] } else { ["l1", "r1"] };
        d = d.on("leaf", i, &ends).with("LH", depth).with("LS", 1).with("LI", if i == 0 { "H*0.08" } else { "0" }).with("LO", 1).with("LN", 5);
    }
    d = d.on("leaf", 3, &["l1", "r1"]).with("LH", 14).with("LS", 1).with("LQ", 6).with("LN", 7).on("crash_lock", 0, BOTTOM).mirrored().with("LP", 1);
    v.push(front(hands(d)).set("A", 180).set("B", 90).set("H", 380));
    // Flat bags.
    const FLAT: &[Row] = &[
        ("BG 120", "Flat bag, open top", "panel", "L", "B", FLAT_BAG, &[("L", "130"), ("B", "180")]),
        ("BG 121", "Flat bag with a hand hole", "panel", "L", "B", "", &[("L", "250"), ("B", "340")]),
        ("BG 122", "Pocket for a sandwich, one corner open", "panel", "L", "B", "B wall=B-2:a180:s2:i0.5 L glue=12:a180:q6:r2", &[("L", "160"), ("B", "160")]),
        ("BG 123", "Pocket for cutlery", "panel", "L", "B", "B wall=B*0.72:a180:s2:i0.5 L glue=8:a180:q4:r2 R glue=8:a180:q4:r2", &[("L", "70"), ("B", "230")]),
    ];
    for r in FLAT {
        v.push(if r.0 == "BG 121" {
            let d = tray(new(r.0, r.1, FOLDER), "L", "B", &format!("T hand=35 {FLAT_BAG}"));
            let back = d.uses.iter().position(|u| u.component == "leaf").expect("the back");
            sized(d.on("hand_hole", back, &["l1", "r1"]).set("HE", 35).set("HW", 80).set("HH", 25), r.6)
        } else {
            super::wraps::row(r, FOLDER, Board::Carton)
        });
    }
    v
}

fn envelopes() -> Vec<Design> {
    const FOLDER: &str = "Envelopes";
    const PLAIN: &str = "B wall=B*0.7:a180:s3:r6:o1 T lid=TH:a180:s9:q18:r12 L glue=14:a180:q14:r4:o2 R glue=14:a180:q14:r4:o2";
    const DEEP: &str = "B wall=B-1:a180:s2:i0.5 T lid=TH:a180:s9:q8:r10:o-1 L glue=12:a180:q8:r2 R glue=12:a180:q8:r2";
    let rows: Vec<Row> = vec![
        (
            "EN 110",
            "Envelope with a square flap",
            "panel",
            "L",
            "B",
            "B wall=B*0.7:a180:s3:o1 T lid=B*0.45:a180:s9:q3:r2 L glue=14:a180:q10:r4:o2 R glue=14:a180:q10:r4:o2",
            &[("L", "165"), ("B", "120")],
        ),
        ("EN 113", "Envelope with a window", "panel", "L", "B", "", &[("L", "220"), ("B", "110"), ("TH", "45")]),
        ("EN 114", "Envelope with two windows", "panel", "L", "B", "", &[("L", "220"), ("B", "110"), ("TH", "45")]),
        ("EN 115", "Envelope with a tear strip", "panel", "L", "B", "", &[("L", "229"), ("B", "162"), ("TH", "70")]),
        (
            "EN 116",
            "Envelope with a second flap for the way back",
            "panel",
            "L",
            "B",
            "B wall=B*0.7:a180:s3:o1 T lid=TH:a180:s9:o-1 lid=TH-4:a0:s9 L glue=14:a180:q14:r4:o2 R glue=14:a180:q14:r4:o2",
            &[("L", "220"), ("B", "110"), ("TH", "40")],
        ),
        (
            "EN 117",
            "Envelope with thick sides",
            "panel",
            "L",
            "B",
            "B wall=H:s2 wall=B-1:s3 T wall=H+d():s8 lid=TH:s9:r8 L wall=H:s1 glue=14:s4:q6:o1 R wall=H:s1 glue=14:s4:q6:o1",
            &[("L", "250"), ("B", "180"), ("H", "25"), ("TH", "60")],
        ),
        ("EN 118", "Money envelope with a tongue lock", "panel", "L", "B", "", &[("L", "90"), ("B", "170"), ("TH", "45")]),
        (
            "EN 119",
            "Seed packet, open top",
            "panel",
            "L",
            "B",
            "R pad=L-1:a180:s2 {>glue=10:a180:s3} L glue=10:a180:s4:q4:o-1 T lid=25:a180:s9:q4:r3:o-2",
            &[("L", "80"), ("B", "115")],
        ),
        (
            "EN 120",
            "Envelope with a round window for a disc",
            "panel",
            "L",
            "B",
            "B wall=B-1:a180:s2:i0.5 T lid=30:a180:s9:q8:r8:o-1 L glue=10:a180:q8:r2 R glue=10:a180:q8:r2",
            &[("L", "126"), ("B", "126")],
        ),
        (
            "EN 121",
            "Ticket wallet",
            "panel",
            "L",
            "B",
            "B wall=B*0.6:a180:s2:i0.5 L glue=10:a180:q5:r2 R glue=10:a180:q5:r2 T lid=B*0.85:a180:s9:r5:o-1",
            &[("L", "210"), ("B", "100")],
        ),
        (
            "EN 122",
            "Card mailer with a tear strip",
            "panel",
            "L",
            "B",
            "B wall=H wall=B-1 T wall=H+d():s8 lid=TH:s9 L glue=30:a180:q20 R glue=30:a180:q20",
            &[("L", "250"), ("B", "350"), ("H", "5"), ("TH", "80")],
        ),
    ];
    let mut v = Vec::new();
    for r in rows {
        let mut d = match r.0 {
            "EN 113" | "EN 114" => tray(new(r.0, r.1, FOLDER), "L", "B", PLAIN),
            "EN 115" => tray(new(r.0, r.1, FOLDER), "L", "B", &PLAIN.replace("q18:r12", "q6:r4 strip=TH*0.45")),
            "EN 118" => tray(new(r.0, r.1, FOLDER), "L", "B", DEEP),
            _ => super::wraps::row(&r, FOLDER, Board::Carton),
        };
        d = match r.0 {
            // The windows are in the front, seen from inside on the sheet.
            "EN 113" => d.on("window", 0, &["tl", "tr"]).with("WW", 90).with("WH", 35).with("WY", "B*0.45"),
            "EN 114" => d
                .on("window", 0, &["tl", "tr"])
                .with("WW", 90)
                .with("WH", 30)
                .with("WY", "B*0.55")
                .on("window", 0, &["tl", "tr"])
                .with("WW", 90)
                .with("WH", 20)
                .with("WY", "B*0.15"),
            "EN 118" => {
                let back = d.uses.iter().position(|u| u.component == "leaf").expect("the back");
                d.on("half_slit", back, &["l1", "r1"])
            }
            "EN 120" => d.on("round_hole", 0, &["bl", "br"]).with("RY", "B*0.5").with("RDM", "min(L,B)*0.75"),
            "EN 122" => {
                let lid = d.uses.iter().rposition(|u| u.binds.iter().any(|b| b.0 == "LH" && b.1 == "TH")).expect("the flap");
                d.on("tear_strip", lid, &["l1", "r1"]).with("TY", "TH*0.4")
            }
            _ => d,
        };
        v.push(sized(d, r.6));
    }
    // Four pointed or round flaps that meet on the back.
    for (no, title, curve, l, b) in [
        ("EN 108", "Envelope with pointed flaps", 0.0, 165, 120),
        ("EN 109", "Envelope with a round flap", 0.7, 165, 120),
        ("EN 112", "Petal envelope, four round flaps", 1.0, 150, 150),
    ] {
        let mut d = new(no, title, FOLDER).base("panel");
        let petals = no == "EN 112";
        for (ends, height, name, step, out) in [
            (["tr", "br"], "L*0.5", 1, 2, 2),
            (["bl", "tl"], "L*0.5", 1, 2, 2),
            (["br", "bl"], if petals { "B*0.5" } else { "B*0.62" }, 2, 3, 1),
            (["tl", "tr"], if petals { "B*0.5" } else { "B*0.6" }, 0, 9, 0),
        ] {
            let bend = if name == 0 || petals { curve } else { 0.0 };
            d = d.on("point_flap", 0, &ends).with("PFH", height).with("LS", step).with("LO", out).with("PFN", name).with("PFC", bend);
        }
        v.push(d.set("L", l).set("B", b));
    }
    let d = tray(
        new("EN 111", "Envelope with a pointed flap, opens on the short side", FOLDER),
        "L",
        "B",
        "B wall=B-1:a180:s2:i0.5 L glue=12:a180:q8:r2 R glue=12:a180:q8:r2",
    );
    v.push(d.on("point_flap", 0, &["tl", "tr"]).with("PFH", "L*0.4").with("LS", 9).with("LO", -1).set("L", 115).set("B", 165));
    v
}

pub(super) const FOLDERS: &str = "Folders and cards";

/// Folders for papers. `P` puts the first pocket below the left panel.
fn folders() -> Vec<Design> {
    const POCKET: &str = "B tuck=PH:a180:s4:o0:i0:r0 {>glue=15:a180:s3}";
    const RIGHT: &str = "tuck=PH:a180:s4:o0:i0:r0[-,glue=15:a180:s3]";
    let rows: Vec<(&str, &str, String)> = vec![
        ("FD 111", "A4 folder with one pocket and card slits", format!("R pad=L:a160:s6 {POCKET}")),
        ("FD 112", "A4 folder with a slanted pocket", "R pad=L:a160:s6".into()),
        ("FD 113", "A4 folder with two slanted pockets", "R pad=L:a160:s6".into()),
        ("FD 114", "A4 folder with a spine and two pockets", format!("R pad=SP:a80:s6 pad=L:a80:s7 {{>{RIGHT}}} {POCKET}")),
        ("FD 115", "Folder with three panels, pocket in the middle", "R pad=L:a80:s6 L pad=L-1:a80:s7 B tuck=PH:a180:s4:o0:i0:r0 {glue=15:a180:s3}".into()),
        ("FD 116", "Folder with three panels, two pockets", format!("R pad=L:a80:s6 {{>{RIGHT}}} L pad=L-1:a80:s7 {POCKET}")),
        ("FD 117", "Folder with four panels", "R pad=L:a60:s6 pad=L-2:a60:s5 L pad=L-1:a70:s7 B tuck=PH:a180:s4:o0:i0:r0 {glue=15:a180:s3}".into()),
        ("FD 118", "Folder with a closing flap", format!("R pad=L:a160:s6 pad=60:a160:s7:q20:r15 {POCKET}")),
        ("FD 119", "File folder with a tab", "R pad=L:a150:s6 T pad=0.5:a0".into()),
        ("FD 120", "Folder with a deep pocket for samples", "R pad=L:a85:s6 B wall=SP:s4 wall=PH:s5 {wall=SP:s3}".into()),
        ("FD 121", "Folder with double panels", format!("R pad=L:a160:s6 B tuck=PH:a180:s4:o-1:i0:r0 {{>glue=15:a180:s3}} T inner=B*0.98:s2")),
        ("FD 122", "Folder with an upright pocket", "R pad=L:a160:s6 L tuck=PH:a180:s4:o0:i0:r0 {glue=14:a180:s3}".into()),
        ("FD 123", "Wallet folder with three flaps", "R pad=SP:a90:s6 pad=L:a90:s7 B dust=70:a180:s5:q8 T dust=70:a180:s5:q8 L dust=70:a180:s4:q8:o2".into()),
        ("FD 124", "Menu holder with corner slits", "R pad=L:a160:s6".into()),
    ];
    let mut v = Vec::new();
    for (no, title, text) in rows {
        let mut d = tray(new(no, title, FOLDERS), "L", "B", &text);
        let slits = |d: Design, on: usize, ends: [&str; 2]| d.on("card_slits", on, &ends).with("BCY", "PH*0.15").with("BCH", "min(55,PH*0.7)");
        d = match no {
            "FD 111" => {
                let pocket = d.uses.iter().position(|u| matches!(&u.at, super::At::On(0, e) if e[0] == "br")).expect("the pocket");
                slits(d, pocket, ["l1", "r1"])
            }
            "FD 112" | "FD 113" => {
                d = d.on("slant_pocket", 0, &["br", "bl"]).with("SPF", "Yes");
                let p = d.last();
                d = d.on("leaf", p, &["r1", "r0"]).with("LH", 14).with("LA", 180).with("LS", 3).with("LQ", 4).with("LO", 1).with("LN", 7);
                if no == "FD 113" {
                    d = d.on("slant_pocket", 1, &["r1", "r0"]);
                    let p = d.last();
                    d = d.on("leaf", p, &["l0", "l1"]).with("LH", 14).with("LA", 180).with("LS", 3).with("LQ", 4).with("LO", 1).with("LN", 7);
                }
                d
            }
            "FD 119" => {
                // The tab takes the place of the thin strip.
                d.uses.pop();
                d.on("header_panel", 0, &["tl", "tr"]).with("HB", 12).with("HBR", 5)
            }
            "FD 124" => d.on("card_slits", 0, &["tl", "tr"]).with("BCW", "L-12").with("BCH", "B-12").with("BCY", 6),
            _ => d,
        };
        d = d.set("L", if matches!(no, "FD 124") { 160 } else { 220 }).set("B", if matches!(no, "FD 124") { 230 } else { 305 });
        if text.contains("PH") {
            d = d.set("PH", if no == "FD 122" { 90 } else { 85 });
        }
        if text.contains("SP") {
            d = d.set("SP", if no == "FD 120" { 15 } else { 8 });
        }
        v.push(d);
    }
    v
}

/// Leaflets, greeting cards and calendars.
fn cards() -> Vec<Design> {
    const ROWS: &[Row] = &[
        ("FD 130", "Leaflet with four panels, zigzag", "panel", "L", "B", "R pad=L:a150:s6 pad=L:a-150:s5 L pad=L:a-150:s4", &[("L", "100"), ("B", "210")]),
        (
            "FD 131",
            "Leaflet with four panels, folded in half twice",
            "panel",
            "L",
            "B",
            "R pad=L-1:a180:s5 L pad=L:a170:s7:o-2 pad=L-1:a180:s4",
            &[("L", "100"), ("B", "210")],
        ),
        (
            "FD 132",
            "Leaflet with four panels, rolled up",
            "panel",
            "L",
            "B",
            "R pad=L-1:a180:s6:o-2 pad=L-2:a180:s5:o-1 pad=L-3:a180:s4",
            &[("L", "100"), ("B", "210")],
        ),
        ("FD 133", "Card with a cross fold", "panel", "L", "B", "R pad=L-1:a180:s4 T pad=B-1:a165:s6", &[("L", "105"), ("B", "148")]),
        ("FD 134", "Greeting card with a window", "panel", "L", "B", "", &[("L", "120"), ("B", "170")]),
        ("FD 135", "Pop-up card with one step", "panel", "L", "B", "R pad=L:a90:s2", &[("L", "120"), ("B", "170")]),
        ("FD 136", "Pop-up card with three steps", "panel", "L", "B", "R pad=L:a90:s2", &[("L", "130"), ("B", "190")]),
        (
            "FD 137",
            "Tent card for a table",
            "frame",
            "L",
            "B",
            "T pad=B:a180-2*asin(FT/2/B):s2 pad=FT:a90+asin(FT/2/B):s3",
            &[("L", "150"), ("B", "100"), ("FT", "50")],
        ),
        ("FD 138", "Card with a window in the middle panel", "panel", "L", "B", "", &[("L", "120"), ("B", "170")]),
        (
            "FD 139",
            "Invitation with a pocket",
            "panel",
            "L",
            "B",
            "R pad=L-1:a80:s6 L pad=L-1:a80:s7 B tuck=B*0.45:a180:s4:o0:i0:r0 {glue=10:a180:s3}",
            &[("L", "125"), ("B", "175")],
        ),
        ("FD 140", "Gate fold card, panels overlap", "panel", "L", "B", "R pad=L/2+8:a160 L pad=L/2+8:a165:o-1", &[("L", "150"), ("B", "150")]),
        ("FD 141", "Folder for a photo", "panel", "L", "B", "", &[("L", "170"), ("B", "230")]),
        ("FD 142", "Gift card holder", "panel", "L", "B", "T pad=B:a165:s6 B tuck=B*0.55:a180:s4:o0:i0:r0 {glue=8:a180:s3}", &[("L", "105"), ("B", "72")]),
        ("FD 150", "Desk calendar on a stand", "panel", "L", "B", "", &[("L", "210"), ("B", "80"), ("H", "160")]),
        ("FD 151", "Desk calendar with a pen tray", "panel", "L", "B", "", &[("L", "210"), ("B", "70"), ("H", "150")]),
        ("FD 152", "Wall calendar with a hanging hole", "frame", "L", "B", "T euro=14 B pad=B:a0", &[("L", "210"), ("B", "210")]),
    ];
    let mut v = Vec::new();
    for r in ROWS {
        let apex = "acos(B/2/H)";
        let mut d = match r.0 {
            "FD 134" => tray(new(r.0, r.1, FOLDERS), "L", "B", "R pad=L:a150"),
            "FD 138" => tray(new(r.0, r.1, FOLDERS), "L", "B", "R pad=L-1:a150 L pad=L-1:a180:s2:o1"),
            "FD 141" => tray(new(r.0, r.1, FOLDERS), "L", "B", "R pad=L:a150 L pad=L-1:a180:s2:o1"),
            "FD 150" => tray(
                new(r.0, r.1, FOLDERS),
                "L",
                "B",
                &format!("T pad=H:a180-{apex} coil=6 pad=H:a2*{apex}:s3 ^coil=6 pad=B-1:a180-{apex}:s4:o1 tuck=20:a180-{apex}:s5"),
            ),
            "FD 151" => tray(
                new(r.0, r.1, FOLDERS),
                "L",
                "B",
                &format!("T pad=H:a180-{apex} coil=6 pad=H:a2*{apex}:s3 ^coil=6 glue=B-4:a180-{apex}:s4 B pad=PT0:a0 pad=18:a90:s2 pad=PT0-1:a0"),
            ),
            _ => super::wraps::row(r, FOLDERS, Board::Carton),
        };
        let hole = |d: Design| d.on("window", 0, &["tl", "tr"]).with("WW", "L*0.68").with("WH", "B*0.6").with("WY", "B*0.2").with("WR", 2);
        d = match r.0 {
            "FD 134" | "FD 138" | "FD 141" => hole(d),
            "FD 151" => d.set("PT0", 45),
            "FD 137" => d.set("PA", "asin(FT/2/B)"),
            "FD 135" => d.on("popup_box", 0, &["tr", "br"]),
            "FD 136" => {
                for (middle, depth, height) in [("W*0.2", 25, 35), ("W*0.5", 40, 65), ("W*0.8", 25, 35)] {
                    d = d.on("popup_box", 0, &["tr", "br"]).with("PUX", middle).with("PUW", "W*0.18").with("PUD", depth).with("PUH", height);
                }
                d
            }
            _ => d,
        };
        v.push(sized(d, r.6));
    }
    v
}

/// Cards that carry a product, tags and bands.
fn retail() -> Vec<Design> {
    const FOLDER: &str = "Cards, tags and bands";
    const ROWS: &[Row] = &[
        ("CT 101", "Header card for a bag", "frame", "L", "H", "T euro=14 pad=H:a170", &[("L", "120"), ("H", "45")]),
        ("CT 102", "Blister card, folded over", "frame", "L", "H", "T pad=H-1:a180", &[("L", "120"), ("H", "190")]),
        ("CT 103", "Blister card that stands", "frame", "L", "H", "T euro=14 B pad=B:a90 pad=H*0.35:a90", &[("L", "120"), ("H", "190"), ("B", "40")]),
        ("CT 104", "Backing card with a folded top", "frame", "L", "H", "T euro=30 pad=22:a180", &[("L", "90"), ("H", "140")]),
        ("CT 105", "Hang tag, folded", "frame", "L", "H", "R pad=L:a165", &[("L", "50"), ("H", "90")]),
        ("CT 106", "Hang tag with three panels", "frame", "L", "H", "R pad=L-1:a80:s2 L pad=L-1:a80:s3", &[("L", "50"), ("H", "90")]),
        ("CT 107", "Card for earrings", "frame", "L", "H", "T euro=12 B pad=14:a180", &[("L", "55"), ("H", "80")]),
        ("CT 108", "Belly band, glued", "panel", "L", "B", "T wall=H lid=B wall=H:s10 glue=15:s11:o-1", &[("L", "60"), ("B", "160"), ("H", "35")]),
        ("CT 109", "Belly band, open", "panel", "L", "B", "R pad=L*0.5:a180:s3 L pad=L*0.5+15:a180:s4:o-1", &[("L", "210"), ("B", "70")]),
        ("CT 110", "Sock card, folded over", "frame", "L", "H", "T pad=B:a90 pad=H:a90", &[("L", "90"), ("H", "60"), ("B", "12")]),
        (
            "CT 111",
            "Soap band",
            "panel",
            "L",
            "B",
            "T wall=H lid=B wall=H:s10 glue=B*0.8:s11:o-1 L tuck=8:a90:s12:r3 R tuck=8:a90:s12:r3",
            &[("L", "60"), ("B", "55"), ("H", "22")],
        ),
        ("CT 112", "Napkin ring", "panel", "L", "B", "R pad=H pad=L pad=H-1 glue=15:o1", &[("L", "50"), ("B", "40"), ("H", "20")]),
        ("CT 113", "Card with a tuck flap", "frame", "L", "H", "T pad=30:a180:s2 B pad=H*0.4:a180:s3", &[("L", "80"), ("H", "130")]),
        ("CT 114", "Saddle card for a jar", "panel", "L", "B", "T wall=H:q6 B wall=H:q6", &[("L", "35"), ("B", "80"), ("H", "60")]),
        (
            "CT 115",
            "Sleeve around a tray, cut-out in the front",
            "panel",
            "L",
            "B",
            "T wall=H lid=B window=B*0.2 wall=H:s10 glue=20:s11:o-1",
            &[("L", "120"), ("B", "160"), ("H", "40")],
        ),
        ("CT 116", "Key card holder", "panel", "L", "B", "R pad=L:a165:s6 B tuck=B*0.5:a180:s4:o0:i0:r0 {>glue=8:a180:s3}", &[("L", "62"), ("B", "95")]),
    ];
    let mut v = Vec::new();
    for r in ROWS {
        let mut d = match r.0 {
            "CT 114" => piece(new(r.0, r.1, FOLDER), None, &Piece { base: r.2, length: r.3, width: r.4, level: -1, upside_down: true, sides: r.5 }).0,
            "CT 113" => tray(new(r.0, r.1, FOLDER), "L", "H", "T pad=32:a180:s2:q6:r8 B pad=H*0.4:a180:s3"),
            _ => super::wraps::row(r, FOLDER, Board::Carton),
        };
        d = match r.0 {
            "CT 102" => d.on("window", 0, &["tl", "tr"]).with("WW", "L*0.7").with("WH", "H*0.5").with("WY", "H*0.3").on("euro_hole", 0, &["tl", "tr"]).on(
                "euro_hole",
                1,
                &["r0", "l0"],
            ),
            "CT 105" | "CT 106" => d.on("round_hole", 0, &["tl", "tr"]).with("RY", -9).with("RDM", 4),
            "CT 101" => d.on("euro_hole", 2, &["r0", "l0"]),
            "CT 107" => d.on("round_hole", 0, &["bl", "br"]).with("RY", "H*0.45").with("RDM", 2),
            "CT 115" => d.set("WW", "L*0.65").set("WH", "B*0.5"),
            _ => d,
        };
        v.push(sized(d, r.6));
    }
    // Part of a big ring. The component moves it down to the origin, or the plotter would travel far.
    let d = new("CT 120", "Sleeve for a paper cup", FOLDER)
        .base("arc_sleeve")
        .on("glue_flap", 0, &["t1", "b1"])
        .with("FA", "2*acos(cos(15)/cos(7.5*(DM-DM2)/sqrt(H^2+((DM-DM2)/2)^2)))")
        .with("GLA", 4);
    v.push(d.set("DM", 86).set("DM2", "DM-10").set("H", 60));
    v
}

/// Cases for discs and records.
fn discs() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, base, text, l, b) in [
        ("FD 160", "Disc case with four panels", "panel", "R pad=8:s5 pad=L:s6 T glue=12:a180:q4 B glue=12:a180:q4 L pad=6:s3 pad=L-2:s4", 140, 125),
        ("FD 161", "Disc sleeve with a round window", "panel", "R pad=L-1:a180:s6 T glue=12:a180:q4 B glue=12:a180:q4", 125, 125),
        ("FD 162", "Gatefold sleeve for a record", "panel", "R pad=L:a165:s6 T glue=15:a180:q6 B glue=15:a180:q6 L pad=L-1:a180:s3:o-1", 315, 315),
        ("FD 163", "Slipcase for discs", "panel", "T wall=H:s1 lid=B+1:s4 L wall=H:s2 B wall=H:s3 {tab=0.8*H}", 128, 128),
    ] {
        let mut d = piece(new(no, title, FOLDERS), None, &Piece { base, length: "L", width: "B", level: -1, upside_down: false, sides: text }).0;
        if no == "FD 161" {
            d = d.on("round_hole", 0, &["bl", "br"]).with("RY", "B*0.5").with("RDM", "min(L,B)*0.7");
        }
        d = d.set("L", l).set("B", b);
        v.push(if no == "FD 163" { d.set("H", 14) } else { d });
    }
    v
}

pub fn all() -> Vec<Design> {
    [bags(), envelopes(), folders(), cards(), retail(), discs()].concat()
}
