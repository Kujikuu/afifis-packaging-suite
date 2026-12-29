//! Printed things around a product: carrier bags with other tops, mailers, cards with windows,
//! tickets, tags and bands. They add to what `stationery` holds, and the numbers are our own.

use super::blank::{piece, tray, Piece};
use super::ecma_a::TOP;
use super::stationery::{bag, new, over_the_front, sized, Row, Sizes, FLAT_BAG, FOLDERS};
use super::Design;

/// Any bottom with any top and any window: number, title, bottom, top, window, sizes.
const BAGS: &[(&str, &str, &str, &str, &str, [i32; 3])] = &[
    ("BG 130", "Bag with cord handles, crash-lock bottom", "crash_lock", "hem", "", [240, 100, 320]),
    ("BG 131", "Bag with cord handles, snap-lock bottom", "snap_lock", "hem", "", [240, 100, 320]),
    ("BG 132", "Bag with cord handles, round window", "web_seal", "hem", "round", [240, 100, 320]),
    ("BG 133", "Bag with cord handles, heart window", "web_seal", "hem", "heart", [200, 90, 260]),
    ("BG 134", "Bag with cord holes, plain bottom", "web_seal", "holes", "", [200, 90, 260]),
    ("BG 135", "Bag with cord holes, crash-lock bottom", "crash_lock", "holes", "", [200, 90, 260]),
    ("BG 136", "Bag with cord holes, heart window", "crash_lock", "holes", "heart", [180, 80, 220]),
    ("BG 137", "Bag with cut-out handles, snap-lock bottom", "snap_lock", "hands", "", [260, 110, 320]),
    ("BG 138", "Bag with cut-out handles, round window", "web_seal", "hands", "round", [260, 110, 320]),
    ("BG 139", "Bag with cut-out handles, oval window", "crash_lock", "hands", "oval", [260, 110, 320]),
    ("BG 140", "Bag with a flap, snap-lock bottom", "snap_lock", "flap", "", [180, 80, 220]),
    ("BG 141", "Bag with a pointed flap over the front", "web_seal", "point", "", [180, 80, 220]),
    ("BG 142", "Bag with a pointed flap, crash-lock bottom", "crash_lock", "point", "", [180, 80, 220]),
    ("BG 143", "Open bag, crash-lock bottom", "crash_lock", "", "", [160, 90, 240]),
    ("BG 144", "Open bag, snap-lock bottom", "snap_lock", "", "", [160, 90, 240]),
    ("BG 145", "Food bag with a wavy edge, round window", "web_seal", "waves", "round", [180, 110, 300]),
    ("BG 146", "Bread bag with a tall window", "web_seal", "", "arch", [120, 70, 380]),
    ("BG 147", "Coffee bag, sealed top and bottom, round window", "web_seal", "sealed", "round", [90, 60, 240]),
    ("BG 149", "Bag for warm food, air slots in the front", "web_seal", "", "vents", [200, 120, 300]),
];

fn bags() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, bottom, top, window, [a, b, h]) in BAGS {
        let mut d = bag(no, title, bottom);
        let both = [["t0", "t1"], ["t2", "t3"]];
        let back = &["t2", "t3"];
        match *top {
            "hem" => d = d.on("bag_top", 0, TOP),
            "holes" => d = both.iter().fold(d, |d, ends| d.on("cord_holes", 0, ends)),
            "hands" => d = both.iter().fold(d, |d, ends| d.on("hand_hole", 0, ends).with("HW", 80).with("HH", 25).with("HE", 40)),
            "flap" => d = over_the_front(d).with("LH", "H*0.3").with("LS", 7).with("LO", -1).with("LR", 12).with("LN", 6),
            "point" => {
                d = d.on("leaf", 0, back).with("LH", "B").with("LS", 6).with("LN", 1);
                let lid = d.last();
                d = d.on("point_flap", lid, &["l1", "r1"]).with("PFH", "H*0.4").with("LA", 90).with("LS", 7).with("LO", -1);
            }
            "sealed" => d = d.on("web_seal", 0, TOP),
            "waves" => {
                for i in 0..4 {
                    d = d.on("wave_edge", 0, &[TOP[i], TOP[i + 1]]).with("WVN", if i % 2 == 0 { 14 } else { 9 }).with("WVH", 4);
                }
            }
            _ => {}
        }
        let front = &["t0", "t1"];
        d = match *window {
            "round" => d.on("round_hole", 0, front).with("RDM", "min(W*0.55,H*0.4)").with("RY", "0-H*0.6"),
            "heart" => d.on("heart_window", 0, front).with("HTW", "W*0.5").with("HTY", "H*0.4"),
            "oval" => d.on("oval_window", 0, front).with("OWW", "W*0.6").with("OWH", "H*0.35").with("OWY", "H*0.4"),
            "arch" => d.on("arch_window", 0, front).with("AWW", "W*0.45").with("AWH", "H*0.55").with("AWY", "H*0.25"),
            "vents" => d.on("vent_slots", 0, front).with("VSY", "H*0.25").with("VSH", "H*0.12"),
            _ => d,
        };
        v.push(d.on("front_here", 0, front).set("A", a).set("B", b).set("H", h));
    }
    let flat = |back: &str| FLAT_BAG.replace("B wall=B-2:a180:s2:i0.5", &format!("B wall=B-2:a180:s2:i0.5 {back}"));
    let rows: Vec<(&str, &str, String, Sizes)> = vec![
        ("BG 160", "Flat bag with a square flap", format!("T lid=TH:a180:s9:q4:r3:o-1 {}", flat("")), &[("L", "160"), ("B", "220"), ("TH", "50")]),
        ("BG 161", "Flat bag with a hanging hole", format!("T euro=14 {}", flat("")), &[("L", "120"), ("B", "170")]),
        ("BG 162", "Flat bag with a window", format!("T window=B*0.3 {}", flat("")), &[("L", "150"), ("B", "210"), ("WW", "L*0.6"), ("WH", "B*0.4")]),
        ("BG 163", "Flat bag with a round window", format!("T round=L*0.6:yB*0.5 {}", flat("")), &[("L", "150"), ("B", "200")]),
        ("BG 164", "Flat bag with a heart window", format!("T heart=B*0.3:wL*0.5 {}", flat("")), &[("L", "130"), ("B", "170")]),
        ("BG 165", "Flat bag with a thumb cut", format!("T thumb=12 {}", flat("")), &[("L", "150"), ("B", "200")]),
        (
            "BG 166",
            "Flat bag with a tear strip below the flap",
            format!("T strip=18 lid=TH:a180:s9:q4:r3:o-1 {}", flat("")),
            &[("L", "160"), ("B", "230"), ("TH", "45")],
        ),
    ];
    v.extend(rows.into_iter().map(|(no, title, text, sizes)| sized(tray(new(no, title, "Bags"), "L", "B", &text), sizes)));
    v
}

fn mailers() -> Vec<Design> {
    const FOLDER: &str = "Envelopes";
    // The two sides meet in the middle of the back and the bottom goes over them.
    const MIDDLE: &str = "L wall=L*0.5:a180:s2 R wall=L*0.5+12:a180:s3:o-1 B glue=22:a180:s4:q10:r3:o-2";
    const SIDES: &str = "B wall=B*0.72:a180:s3:o1 L glue=14:a180:q12:r4:o2 R glue=14:a180:q12:r4:o2";
    const THICK: &str = "B wall=H:s2 wall=B-1:s3 L wall=H:s1 glue=14:s4:q6:o1 R wall=H:s1 glue=14:s4:q6:o1";
    let rows: Vec<(&str, &str, String, Sizes)> = vec![
        ("EN 130", "Envelope with a seam in the middle", format!("T lid=TH:a180:s9:q12:r8:o-2 {MIDDLE}"), &[("L", "162"), ("B", "229"), ("TH", "40")]),
        (
            "EN 131",
            "Envelope with a seam in the middle and a window",
            format!("T window=B*0.5 lid=TH:a180:s9:q12:r8:o-2 {MIDDLE}"),
            &[("L", "220"), ("B", "110"), ("TH", "35"), ("WW", "90"), ("WH", "35")],
        ),
        (
            "EN 132",
            "Envelope with a seam in the middle, square flap",
            format!("T lid=TH:a180:s9:q2:r2:o-2 {MIDDLE}"),
            &[("L", "110"), ("B", "220"), ("TH", "35")],
        ),
        (
            "EN 133",
            "Envelope with a string closure",
            format!("T lid=TH:a180:s9:q12:r8 round=5:y12 {}", SIDES.replace("o1 L", "o1 round=5:y32 L")),
            &[("L", "240"), ("B", "170"), ("TH", "60")],
        ),
        ("EN 134", "Envelope with a heart window", format!("T heart=B*0.25:wB*0.5 lid=TH:a180:s9:q10:r6 {SIDES}"), &[("L", "165"), ("B", "120"), ("TH", "50")]),
        (
            "EN 135",
            "Envelope with a window across the front",
            format!("T window=B*0.15 lid=TH:a180:s9:q10:r6 {SIDES}"),
            &[("L", "229"), ("B", "162"), ("TH", "50"), ("WW", "L*0.8"), ("WH", "B*0.6")],
        ),
        (
            "EN 136",
            "Envelope with a reply card on the flap",
            format!("T lid=TH:a180:s9 tear=4 lid=B*0.8:a180:s8:o-1 {SIDES}"),
            &[("L", "160"), ("B", "110"), ("TH", "100")],
        ),
        (
            "EN 140",
            "Mailer with thick sides and a tear strip",
            format!("T wall=H+d():s8 lid=TH:s9:r8 strip=TH*0.35 {THICK}"),
            &[("L", "250"), ("B", "180"), ("H", "20"), ("TH", "70")],
        ),
        (
            "EN 141",
            "Mailer with thick sides and a window",
            format!("T window=B*0.25 wall=H+d():s8 lid=TH:s9:r8 {THICK}"),
            &[("L", "220"), ("B", "160"), ("H", "20"), ("TH", "60"), ("WW", "L*0.6"), ("WH", "B*0.45")],
        ),
        (
            "EN 142",
            "Mailer with thick sides, opens on the short side",
            format!("T wall=H+d():s8 lid=TH:s9:q15:r10 {THICK}"),
            &[("L", "160"), ("B", "240"), ("H", "25"), ("TH", "60")],
        ),
        (
            "EN 144",
            "Letter that is its own envelope, folded in three",
            "B wall=B-1:a180:s2 {glue=12:a180:s4:q5} T lid=B*0.85:a180:s9:r4:o-1".into(),
            &[("L", "210"), ("B", "99")],
        ),
        (
            "EN 145",
            "Letter with a reply card that tears off",
            "B wall=B-1:a180:s2 {glue=12:a180:s4:q5} T lid=B*0.7:a180:s9:o-1 tear=25".into(),
            &[("L", "210"), ("B", "105")],
        ),
        (
            "EN 146",
            "Sleeve for papers with a thumb cut",
            "T thumb=14 B wall=B:a180:s2:i0.5 {thumb=0.1} L glue=12:a180:q6:r2 R glue=12:a180:q6:r2".replace("{thumb=0.1} ", ""),
            &[("L", "210"), ("B", "148")],
        ),
        (
            "EN 147",
            "Seed packet with a window",
            "T window=B*0.3 lid=25:a180:s9:q4:r3:o-2 R pad=L-1:a180:s2 {>glue=10:a180:s3} L glue=10:a180:s4:q4:o-1".into(),
            &[("L", "80"), ("B", "115"), ("WW", "L*0.6"), ("WH", "B*0.4")],
        ),
        ("EN 148", "Cash envelope with a round flap", format!("T lid=TH:a180:s9:r45 {SIDES}"), &[("L", "180"), ("B", "85"), ("TH", "46")]),
        (
            "EN 149",
            "Wallet with two pockets",
            "R pad=L:a165:s6 {>tuck=B*0.7:a180:s4:o0:i0:r0[-,glue=10:a180:s3]} B tuck=B*0.7:a180:s4:o0:i0:r0 {>glue=10:a180:s3}".into(),
            &[("L", "160"), ("B", "100")],
        ),
    ];
    rows.into_iter().map(|(no, title, text, sizes)| sized(tray(new(no, title, FOLDER), "L", "B", &text), sizes)).collect()
}

/// Cards that lie on a table while they are drawn: number, title, sides, sizes.
const CARDS: &[(&str, &str, &str, Sizes)] = &[
    ("FD 170", "Leaflet with five panels, zigzag", "R pad=L:a150:s6 pad=L:a-150:s5 L pad=L:a-150:s4 pad=L:a150:s3", &[("L", "100"), ("B", "210")]),
    ("FD 171", "Leaflet with six panels, zigzag", "R pad=L:a150:s6 pad=L:a-150:s5 pad=L:a150:s4 L pad=L:a-150:s3 pad=L:a150:s2", &[("L", "100"), ("B", "210")]),
    ("FD 172", "Leaflet with a gate fold, four panels", "R pad=L-1:a180:s4 L pad=L:a170:s6:o-1 pad=L-1:a180:s2", &[("L", "105"), ("B", "210")]),
    ("FD 173", "Leaflet with short panels, each a step longer", "R pad=L*0.85:a180:s4 L pad=L*0.7:a180:s6:o-1", &[("L", "148"), ("B", "210")]),
    ("FD 174", "Greeting card with a round window", "T round=L*0.6:yB*0.45 R pad=L:a150", &[("L", "120"), ("B", "170")]),
    ("FD 175", "Greeting card with an oval window", "T oval=B*0.2:wL*0.6:hB*0.5 R pad=L:a150", &[("L", "120"), ("B", "170")]),
    ("FD 176", "Greeting card with a heart window", "T heart=B*0.3:wL*0.55 R pad=L:a150", &[("L", "120"), ("B", "170")]),
    ("FD 177", "Greeting card with a window with a round top", "T arch=B*0.18:wL*0.55:hB*0.6 R pad=L:a150", &[("L", "120"), ("B", "170")]),
    ("FD 178", "Card with three panels, round window", "T round=L*0.6:yB*0.45 R pad=L-1:a150 L pad=L-1:a180:s2:o1", &[("L", "120"), ("B", "170")]),
    ("FD 179", "Card with three panels, oval window", "T oval=B*0.2:wL*0.6:hB*0.5 R pad=L-1:a150 L pad=L-1:a180:s2:o1", &[("L", "120"), ("B", "170")]),
    ("FD 180", "Card with three panels, heart window", "T heart=B*0.3:wL*0.55 R pad=L-1:a150 L pad=L-1:a180:s2:o1", &[("L", "120"), ("B", "170")]),
    ("FD 181", "Card with three panels, window with a round top", "T arch=B*0.18:wL*0.55:hB*0.6 R pad=L-1:a150 L pad=L-1:a180:s2:o1", &[("L", "120"), ("B", "170")]),
    ("FD 182", "Invitation with a gate fold and a pocket", "R pad=L/2:a160:s6 L pad=L/2:a160:s6 B tuck=B*0.4:a180:s4:o0:i0:r0 {glue=10:a180:s3}", &[("L", "150"), ("B", "210")]),
    ("FD 183", "Invitation, four flaps over each other", "R pad=L*0.6:a180:s4:q15:r10 L pad=L*0.6:a180:s5:q15:r10:o-1 B pad=B*0.6:a180:s6:q15:r10:o-2 T pad=B*0.6:a180:s7:q15:r10:o-3", &[("L", "150"), ("B", "150")]),
    ("FD 184", "Folder with a round window and a pocket", "T round=60:yB*0.3 R pad=L:a160:s6 {>tuck=PH:a180:s4:o0:i0:r0[-,glue=15:a180:s3]} B", &[("L", "220"), ("B", "305"), ("PH", "85")]),
    ("FD 185", "Folder with a window and a pocket", "T window=B*0.2 R pad=L:a160:s6 {>tuck=PH:a180:s4:o0:i0:r0[-,glue=15:a180:s3]}", &[("L", "220"), ("B", "305"), ("PH", "85"), ("WW", "L*0.5"), ("WH", "45")]),
    ("FD 186", "Folder with a spine and a closing flap", "R pad=SP:a90:s6 pad=L:a90:s7 pad=SP:a85:s8 pad=60:a85:s9:q20:r15 B tuck=PH:a180:s4:o0:i0:r0 {>glue=15:a180:s3}", &[("L", "220"), ("B", "305"), ("PH", "85"), ("SP", "8")]),
    ("FD 187", "Folder for an elastic band", "T cords=15 R pad=L:a160:s6 B dust=70:a180:s5:q8:o-1 L dust=60:a180:s4:q8:o1", &[("L", "230"), ("B", "315"), ("CPX", "L*0.85")]),
    ("FD 188", "Document wallet with a tuck flap", "B wall=SP:s2 wall=B*0.8:s3 L glue=18:a180:s1:q10:o-1 R glue=18:a180:s1:q10:o-1 T wall=SP+1:s8 tuck=80:s9:q25:r15:o1", &[("L", "320"), ("B", "235"), ("SP", "12")]),
    ("FD 189", "Menu with three panels and corner slits", "R pad=L:a80:s6 L pad=L-1:a80:s7", &[("L", "150"), ("B", "230")]),
    ("FD 190", "Ticket with a stub that tears off", "T tear=50", &[("L", "70"), ("B", "180")]),
    ("FD 191", "Card with three coupons", "T tear=45 tear=90 tear=135", &[("L", "100"), ("B", "210")]),
    ("FD 192", "Card with a reply card", "T tear=5 pad=B:a165", &[("L", "148"), ("B", "105")]),
    ("FD 193", "Strip of vouchers that tear off, zigzag", "R tear=4 pad=L:a150:s6 L tear=4 pad=L:a-150:s4", &[("L", "100"), ("B", "150")]),
    ("FD 194", "Bookmark with a round end and a hole", "T dome=20", &[("L", "50"), ("B", "150")]),
    ("FD 195", "Bookmark that folds over the page", "T pad=B:a175", &[("L", "35"), ("B", "50")]),
    ("FD 196", "Photo strip that folds, five pictures", "T oval=B*0.15:wL*0.7:hB*0.7 R pad=L:a120:s6 oval=L*0.15:wB*0.7:hL*0.7 pad=L:a-120:s5 oval=L*0.15:wB*0.7:hL*0.7 L pad=L:a-120:s4 oval=L*0.15:wB*0.7:hL*0.7 pad=L:a120:s3 oval=L*0.15:wB*0.7:hL*0.7", &[("L", "90"), ("B", "110")]),
];

/// The same for cards that stand up.
const STANDING: &[Row] = &[
    (
        "FD 200",
        "Tent card with a window",
        "frame",
        "L",
        "B",
        "T window=B*0.2 pad=B:a180-2*asin(FT/2/B):s2 pad=FT:a90+asin(FT/2/B):s3",
        &[("L", "150"), ("B", "100"), ("FT", "50"), ("WW", "L*0.6"), ("WH", "B*0.55")],
    ),
    ("FD 202", "Card that stands with two wings", "frame", "L", "B", "R pad=L*0.5:a60:q12 L pad=L*0.5:a60:q12", &[("L", "150"), ("B", "200")]),
    ("FD 203", "Screen with three panels", "frame", "L", "B", "R pad=L:a50 L pad=L:a50", &[("L", "120"), ("B", "200")]),
    ("FD 204", "Screen with four panels, zigzag", "frame", "L", "B", "R pad=L:a60 pad=L:a-60 L pad=L:a-60", &[("L", "100"), ("B", "200")]),
    ("FD 205", "Screen with windows with round tops", "frame", "L", "B", "T arch=B*0.15:wL*0.6:hB*0.6 R pad=L:a50 L pad=L:a50", &[("L", "120"), ("B", "200")]),
];

fn cards() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, text, sizes) in CARDS {
        let text = text.trim_end_matches(" B");
        let mut d = tray(new(no, title, FOLDERS), "L", "B", text);
        d = match *no {
            // The hole is in the round end, above the edge.
            "FD 194" => d.on("round_hole", 0, &["tl", "tr"]).with("RDM", 4).with("RY", 8),
            "FD 189" => d.on("card_slits", 0, &["tl", "tr"]).with("BCW", "L-12").with("BCH", "B-12").with("BCY", 6),
            _ => d,
        };
        v.push(sized(d, sizes));
    }
    for r in STANDING {
        let mut d = piece(new(r.0, r.1, FOLDERS), None, &Piece { base: r.2, length: r.3, width: r.4, level: -1, upside_down: false, sides: r.5 }).0;
        if r.0 == "FD 200" {
            d = d.set("PA", "asin(FT/2/B)");
        }
        v.push(sized(d, r.6));
    }
    // More pop-up cards: middle, width, depth and height of every step.
    type Step = (&'static str, &'static str, i32, i32);
    const POPUPS: [(&str, &str, &[Step]); 3] = [
        ("FD 210", "Pop-up card with two steps", &[("W*0.3", "W*0.3", 25, 50), ("W*0.7", "W*0.3", 40, 30)]),
        ("FD 211", "Pop-up card with a stage", &[("W*0.5", "W*0.75", 45, 25)]),
        (
            "FD 212",
            "Pop-up card with five towers",
            &[
                ("W*0.14", "W*0.12", 20, 30),
                ("W*0.32", "W*0.14", 30, 55),
                ("W*0.5", "W*0.12", 40, 75),
                ("W*0.68", "W*0.14", 30, 45),
                ("W*0.86", "W*0.12", 20, 60),
            ],
        ),
    ];
    for (no, title, steps) in POPUPS {
        let mut d = tray(new(no, title, FOLDERS), "L", "B", "R pad=L:a90:s2");
        for (middle, width, depth, height) in steps {
            d = d.on("popup_box", 0, &["tr", "br"]).with("PUX", middle).with("PUW", width).with("PUD", depth).with("PUH", height);
        }
        v.push(d.set("L", 130).set("B", 190));
    }
    v
}

/// Tags, header cards, blister cards and bands.
const RETAIL: &[Row] = &[
    ("CT 130", "Hang tag with a narrower end", "frame", "L", "H", "T tag=14", &[("L", "50"), ("H", "80")]),
    ("CT 131", "Hang tag with a round end", "frame", "L", "H", "T dome=20", &[("L", "50"), ("H", "70")]),
    ("CT 132", "Hang tag with a price that tears off", "frame", "L", "H", "T tag=14 B pad=22:a0", &[("L", "50"), ("H", "80")]),
    ("CT 133", "Hang tag, folded at the top", "frame", "L", "H", "T pad=H:a165", &[("L", "50"), ("H", "80")]),
    ("CT 134", "Hang tag with a heart window", "frame", "L", "H", "T heart=H*0.3:wL*0.5 tag=14", &[("L", "55"), ("H", "85")]),
    ("CT 135", "Header card with a window", "frame", "L", "H", "T window=H*0.2 pad=H:a170", &[("L", "140"), ("H", "55"), ("WW", "L*0.6"), ("WH", "H*0.4")]),
    ("CT 136", "Header card with an outline above the hook", "frame", "L", "H", "T dome=25 euro=0.1", &[("L", "120"), ("H", "60")]),
    ("CT 137", "Blister card with a round window, folded over", "frame", "L", "H", "T pad=H-1:a180", &[("L", "120"), ("H", "190")]),
    ("CT 138", "Blister card with a doubled lower edge", "frame", "L", "H", "T euro=14 B pad=14:a180:s2", &[("L", "120"), ("H", "190")]),
    ("CT 139", "Card for a necklace", "frame", "L", "H", "T cords=10 B pad=30:a180", &[("L", "60"), ("H", "90"), ("CPX", "L*0.5")]),
    ("CT 140", "Card for hair clips", "frame", "L", "H", "T euro=12 L pad=10:a180 R pad=10:a180", &[("L", "70"), ("H", "120")]),
    ("CT 141", "Card with a pocket below", "frame", "L", "H", "T euro=14 B pad=H*0.4:a180:s3 {glue=8:a180:s2}", &[("L", "90"), ("H", "150")]),
    ("CT 142", "Card that holds a tube or a pen in two slits", "frame", "L", "H", "T euro=12 bags=40", &[("L", "60"), ("H", "190"), ("SLN", "2")]),
    (
        "CT 151",
        "Belly band with a round window",
        "panel",
        "L",
        "B",
        "T wall=H lid=B round=min(L*0.6,40):yB*0.5 wall=H:s10 glue=15:s11:o-1",
        &[("L", "70"), ("B", "160"), ("H", "35")],
    ),
    (
        "CT 152",
        "Belly band with a tear strip",
        "panel",
        "L",
        "B",
        "T wall=H lid=B strip=B*0.45 wall=H:s10 glue=15:s11:o-1",
        &[("L", "60"), ("B", "150"), ("H", "25")],
    ),
    (
        "CT 153",
        "Soap band with a window",
        "panel",
        "L",
        "B",
        "T wall=H lid=B window=B*0.25 wall=H:s10 glue=B*0.8:s11:o-1",
        &[("L", "60"), ("B", "55"), ("H", "22"), ("WW", "L*0.6"), ("WH", "B*0.5")],
    ),
    (
        "CT 154",
        "Sleeve around a tray, round window",
        "panel",
        "L",
        "B",
        "T wall=H lid=B round=L*0.55:yB*0.5 wall=H:s10 glue=20:s11:o-1",
        &[("L", "120"), ("B", "160"), ("H", "40")],
    ),
    (
        "CT 155",
        "Sleeve around a tray, oval window",
        "panel",
        "L",
        "B",
        "T wall=H lid=B oval=B*0.3:wL*0.7:hB*0.35 wall=H:s10 glue=20:s11:o-1",
        &[("L", "120"), ("B", "160"), ("H", "40")],
    ),
    (
        "CT 156",
        "Sleeve around a tray, heart window",
        "panel",
        "L",
        "B",
        "T wall=H lid=B heart=B*0.25:wL*0.5 wall=H:s10 glue=20:s11:o-1",
        &[("L", "120"), ("B", "160"), ("H", "40")],
    ),
    (
        "CT 157",
        "Sleeve around a tray, air slots in the sides",
        "panel",
        "L",
        "B",
        "T wall=H vents=H*0.2:hH*0.5 lid=B wall=H:s10 vents=H*0.2:hH*0.5 glue=20:s11:o-1",
        &[("L", "140"), ("B", "180"), ("H", "50")],
    ),
    (
        "CT 158",
        "Sleeve around a tray, open at the bottom",
        "panel",
        "L",
        "B",
        "T wall=H tuck=30:a90 B wall=H tuck=30:a90",
        &[("L", "120"), ("B", "160"), ("H", "40")],
    ),
    (
        "CT 159",
        "Sleeve around a tray, with a tear strip",
        "panel",
        "L",
        "B",
        "T wall=H lid=B strip=B*0.45 wall=H:s10 glue=20:s11:o-1",
        &[("L", "110"), ("B", "160"), ("H", "40")],
    ),
    (
        "CT 160",
        "Band around a jar, seal over the lid",
        "panel",
        "L",
        "L",
        "T wall=H:q4:r6 B wall=H:q4:r6 L wall=H*0.4:q8:r6 R wall=H*0.4:q8:r6",
        &[("L", "45"), ("H", "70")],
    ),
];

fn retail() -> Vec<Design> {
    const FOLDER: &str = "Cards, tags and bands";
    let mut v = Vec::new();
    for r in RETAIL {
        let upside_down = matches!(r.0, "CT 158" | "CT 160");
        let mut d = piece(new(r.0, r.1, FOLDER), None, &Piece { base: r.2, length: r.3, width: r.4, level: -1, upside_down, sides: r.5 }).0;
        let top = &["tl", "tr"];
        d = match r.0 {
            "CT 131" => d.on("round_hole", 0, top).with("RDM", 4).with("RY", 10),
            "CT 133" => d.on("round_hole", 0, top).with("RDM", 4).with("RY", -9).on("round_hole", 0, top).with("RDM", 4).with("RY", 9),
            "CT 137" => d.on("round_hole", 0, top).with("RDM", "L*0.6").with("RY", "0-H*0.6").on("euro_hole", 0, top).on("euro_hole", 1, &["r0", "l0"]),
            "CT 138" => d.on("window", 0, top).with("WW", "L*0.7").with("WH", "H*0.45").with("WY", "H*0.3"),
            _ => d,
        };
        v.push(sized(d, r.6));
    }
    v
}

pub fn all() -> Vec<Design> {
    [bags(), mailers(), cards(), retail()].concat()
}

#[cfg(test)]
mod tests {
    use super::{super::Board, *};

    #[test]
    fn cards_are_carton() {
        assert!(all().iter().all(|d| d.board == Board::Carton));
    }
}
