//! Rigid boxes: shells of grey board, and the paper that goes around each of them.
//! The numbers are our own. GT is the grey board thickness, TN the turn-in of the paper.

use super::blank::{piece, Piece, Reach};
use super::{Board, Design};

const FOLDER: &str = "Rigid boxes";

/// Lifts a grey board shell to the inside of its paper.
fn in_paper(mut d: Design, shell: usize) -> Design {
    d.uses[shell].binds.push(("PU", "GT".into()));
    d
}

/// Walls of a shell.
fn shell(h: &str) -> String {
    format!("T wall={h} B wall={h} L wall={h} R wall={h}")
}

/// Walls of its paper, which is turned in over their edges.
fn paper(h: &str) -> String {
    format!("T wall={h}+2*GT {{tab=10}} inner=TN B wall={h}+2*GT {{tab=10}} inner=TN L wall={h}+2*GT inner=TN R wall={h}+2*GT inner=TN")
}

/// Grey board shell and the paper around it. `sides` is the height of the walls.
fn first() -> Vec<Design> {
    let four = |no: &str, title: &str, lid: &str| {
        let mut d = Design::new(no, title, FOLDER, Board::Carton);
        let mut before = None;
        // The lid goes over the base, so it is wider by the boards and the paper.
        for (l, b, sides, level) in
            [("L", "B", shell("H"), 0), ("L+2*GT+1", "B+2*GT+1", shell(lid), 1), ("L+2*GT", "B+2*GT", paper("H"), 0), ("L+4*GT+1", "B+4*GT+1", paper(lid), 1)]
        {
            let (next, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: l, width: b, level, upside_down: level == 1, sides: &sides });
            d = next;
            before = Some(r);
        }
        in_paper(d, 0).set("L", 200).set("B", 150).set("H", 60).set("LH0", 25).set("GT", 2).set("TN", 15)
    };
    let mut v = vec![
        four("RB 101", "Lid and base, low lid", "LH0").note("Two shells of grey board and the paper for each. GT is the grey board thickness, TN the turn-in."),
        four("RB 102", "Lid and base, full depth lid", "H")
            .note("Two shells of grey board and the paper for each. GT is the grey board thickness, TN the turn-in."),
    ];
    // Book style: a case around a tray.
    let d = Design::new("RB 103", "Book box: case and tray", FOLDER, Board::Carton);
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+8", width: "B+6", level: -1, upside_down: false, sides: "T pad=H+4 pad=B+6:s3 pad=H+2:s4" });
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides: &shell("H") });
    let d = in_paper(d, r.part);
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+2*GT", width: "B+2*GT", level: 0, upside_down: false, sides: &paper("H") });
    v.push(d.set("L", 220).set("B", 160).set("H", 50).set("GT", 2).set("TN", 15).note("The case closes with a flap on the front, usually with magnets."));
    // Drawer: a tray in a sleeve.
    let d = Design::new("RB 104", "Drawer box: sleeve and tray", FOLDER, Board::Carton);
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides: &shell("H") });
    let d = in_paper(d, r.part);
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L+2*GT", width: "B+2*GT", level: 0, upside_down: false, sides: &paper("H") });
    let (d, _) = piece(
        d,
        Some(&r),
        &Piece {
            base: "panel",
            length: "L",
            width: "B+2*GT+2",
            level: -1,
            upside_down: false,
            sides: "T wall=H+GT+2 lid=B+2*GT+2 wall=H+GT+2:s10 glue=15:s11:o0",
        },
    );
    v.push(d.set("L", 180).set("B", 110).set("H", 40).set("GT", 2).set("TN", 15));
    // Shoulder box: the base is low, and a neck stands up in it for the lid.
    let d = Design::new("RB 105", "Shoulder box: base, neck and lid", FOLDER, Board::Carton);
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides: &shell("H*0.5") });
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L-2*GT", width: "B-2*GT", level: 0, upside_down: false, sides: &shell("H*0.8") });
    let d = in_paper(d, r.part);
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L", width: "B", level: 1, upside_down: true, sides: &shell("H*0.5-1") });
    v.push(d.set("L", 160).set("B", 160).set("H", 90).set("GT", 2).note("GT is the grey board thickness. Every shell gets its own paper."));
    let slip = Design::new("RB 106", "Slipcase for books", FOLDER, Board::Carton);
    let (slip, _) = piece(
        slip,
        None,
        &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: false, sides: "T wall=H:s1 lid=B+1:s4 L wall=H:s2 B wall=H:s3 {tab=0.6*H}" },
    );
    v.push(slip.set("L", 160).set("B", 230).set("H", 40).note("Open on the side where the books go in."));
    v
}

pub(super) fn new(no: u32, title: &str) -> Design {
    Design::new(&format!("RB {no}"), title, FOLDER, Board::Carton).set("GT", 2).set("TN", 15)
}

pub(super) fn sized(d: Design, l: i32, b: i32, h: i32) -> Design {
    d.set("L", l).set("B", b).set("H", h)
}

/// One shell with its paper: inside length and width, height, place in the stack.
pub(super) struct Shell<'a>(pub &'a str, pub &'a str, pub &'a str, pub i32);

/// Adds a shell and its paper. The highest shell of a box is its lid. Returns both part numbers.
pub(super) fn covered(d: Design, before: &mut Option<Reach>, s: &Shell, lid: bool) -> (Design, usize, usize) {
    let (d, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: s.0, width: s.1, level: s.3, upside_down: lid, sides: &shell(s.2) });
    let board = r.part;
    let d = if lid { d } else { in_paper(d, board) };
    let (l, b) = (format!("{}+2*GT", s.0), format!("{}+2*GT", s.1));
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: &l, width: &b, level: s.3, upside_down: lid, sides: &paper(s.2) });
    let cover = r.part;
    *before = Some(r);
    (d, board, cover)
}

pub(super) const LID: (&str, &str) = ("L+2*GT+1", "B+2*GT+1");

/// Base, something that lies in it or under it, and a lid.
fn lidded() -> Vec<Design> {
    let mut v = Vec::new();
    // A foot that is wider than the box.
    let mut before = None;
    let (d, _, _) = covered(new(110, "Lid and base on a wide foot"), &mut before, &Shell("L", "B", "H", 1), false);
    let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "H-3", 2), true);
    let (d, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L+4*GT+10", width: "B+4*GT+10", level: 0, upside_down: false, sides: "" });
    let turn = "T inner=TN:q6 B inner=TN:q6 L inner=TN:q6 R inner=TN:q6";
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+4*GT+10", width: "B+4*GT+10", level: 0, upside_down: false, sides: turn });
    v.push(sized(d, 120, 120, 80).note("The foot is a flat board under the base. The lid stands on it."));
    // Windows, grids and platforms.
    for (no, title) in [
        (111, "Lid with a window"),
        (112, "Lid and base with a grid inside"),
        (113, "Lid and base with a platform with holes"),
        (114, "Lid and base with steps inside"),
    ] {
        let mut before = None;
        let (mut d, _, _) = covered(new(no, title), &mut before, &Shell("L", "B", "H", 0), false);
        let inside = |d: Design, before: &mut Option<Reach>, width: &str, sides: &str, down: bool| {
            let (d, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L-2", width, level: 1, upside_down: down, sides });
            let part = r.part;
            *before = Some(r);
            (d, part)
        };
        match no {
            113 => {
                let part;
                (d, part) = inside(d, &mut before, "B-2", "T pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90", true);
                d = d
                    .on("deck_holes", part, &["tl", "tr"])
                    .with("NC", 3)
                    .with("NR", 2)
                    .with("DM", "L/3")
                    .with("DHR", "DH1")
                    .with("DPY", "(B-2)/2")
                    .set("DH1", 38)
                    .set("HI", "H*0.6");
            }
            114 => d = inside(d, &mut before, "B/3", "T pad=SH pad=B/3-1:a-90:s3 pad=SH:s4 pad=B/3-1:a-90:s5 B pad=SH*0.5:a-90", false).0.set("SH", 14),
            _ => {}
        }
        let (mut d, board, cover) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 2), true);
        if no == 111 {
            for part in [board, cover] {
                d = d
                    .on("window", part, &["tl", "tr"])
                    .with("WW", "L*0.7")
                    .with("WH", "B*0.65")
                    .with("WY", "(W2-B*0.65)/2".replace("W2", if part == board { "(B+2*GT+1)" } else { "(B+4*GT+1)" }));
            }
        }
        if no == 112 {
            let mut r = before.expect("a lid");
            for (i, (length, slots, up)) in [("L-1", 3, "No"), ("B-1", 2, "Yes")].into_iter().enumerate() {
                d = d
                    .on("beyond", r.part, &if i == 0 { ["tl", "tr"] } else { ["l0", "r0"] })
                    .with("OFF", if i == 0 { format!("{}+30", r.up) } else { "H+20".into() });
                let line = d.last();
                d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DH2", "H-3").with("DU", up);
                r = Reach { part: d.last(), up: "0".into() };
                d.pieces += 1;
            }
        }
        d = sized(d, 210, 150, 45).set("LH0", 25);
        v.push(d.note(match no {
            113 => "LH0 is the height of the lid, HI of the platform, DH1 the size of the holes.",
            114 => "LH0 is the height of the lid, SH of a step.",
            _ => "LH0 is the height of the lid.",
        }));
    }
    // A band of paper around the closed box.
    let mut before = None;
    let (d, _, _) = covered(new(115, "Lid and base with a paper band"), &mut before, &Shell("L", "B", "H", 0), false);
    let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "LH0", 1), true);
    let band = "T wall=H+3*GT+1 lid=B+4*GT+2 wall=H+3*GT+1:s10 glue=20:s11:o-1";
    let (d, _) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L*0.35", width: "B+4*GT+2", level: 2, upside_down: false, sides: band });
    v.push(sized(d, 200, 140, 40).set("LH0", 20).note("LH0 is the height of the lid."));
    v
}

/// Boxes whose lid hangs on the base, and cases that wrap around a tray.
fn hinged() -> Vec<Design> {
    let mut v = Vec::new();
    let lid = "T wall=HB wall=HL:a0 lid=B {ear=HL:q0:r0:o0:i0} cover=HL:a90 B wall=HB L wall=HB R wall=HB";
    for (no, title, neck) in [(120, "Box with a hinged lid", false), (121, "Box with a hinged lid and a neck", true)] {
        let (d, r) = piece(new(no, title), None, &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides: lid });
        let mut d = d;
        if neck {
            let ring = "R pad=B-2*GT pad=L-2*GT-1 L pad=B-2*GT";
            d = piece(d, Some(&r), &Piece { base: "frame", length: "L-2*GT", width: "HB+HL*0.6", level: -1, upside_down: false, sides: ring }).0;
        }
        d = d.set("L", 200).set("B", 140).set("HB", 45).set("HL", 25);
        v.push(d.note("HB is the height of the base, HL of the lid. The boards are separate, and the paper makes the hinge."));
    }
    // Cases around a tray: two doors, and two trays that close like a book.
    for (no, title, case) in [
        (122, "Case with two doors and a tray", "L pad=H+4 pad=L/2+3:s3 R pad=H+4 pad=L/2+3:s3"),
        (123, "Book box with a tuck at the front", "T pad=H+4 pad=B+6:s3 pad=H+2:s4 tuck=20:a90:s5"),
    ] {
        let (d, r) = piece(new(no, title), None, &Piece { base: "panel", length: "L+8", width: "B+6", level: 0, upside_down: false, sides: case });
        let mut before = Some(r);
        let (d, _, _) = covered(d, &mut before, &Shell("L", "B", "H", 1), false);
        v.push(sized(d, 220, 160, 50));
    }
    let three = "T wall=H B wall=H R wall=H";
    let (d, r) = piece(
        new(124, "Clamshell box for documents"),
        None,
        &Piece { base: "panel", length: "L+8", width: "B+8", level: -1, upside_down: false, sides: "L pad=H+10:a0 pad=L+8:a0" },
    );
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: false, sides: three });
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+2*GT+1", width: "B+2*GT+1", level: -1, upside_down: false, sides: three });
    v.push(sized(d, 230, 310, 45).note("Two trays are glued to a cover. The bigger one closes over the smaller one."));
    // Flat for the post, a box in the shop.
    let fold = "T wall=H {tab=H*0.8} lid=B+2 cover=H-2:o-1 B wall=H {tab=H*0.8} L wall=H {diag=1} R wall=H {diag=1}";
    let (d, _) =
        piece(new(125, "Folding box with a magnet lid"), None, &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: false, sides: fold });
    v.push(sized(d, 230, 170, 70).note("The corners fold flat. A loose board on the bottom keeps the box in shape."));
    let cover = "T inner=TN:q8 B inner=TN:q8 L inner=TN:q8 R inner=TN:q8";
    let (d, r) = piece(
        new(126, "Hard cover: boards and paper"),
        None,
        &Piece { base: "panel", length: "2*L+SP+4*GT+6", width: "B+6", level: 0, upside_down: false, sides: cover },
    );
    let mut d = d;
    let mut before = r;
    for width in ["L+3", "SP", "L+3"] {
        let (next, r) = piece(d, Some(&before), &Piece { base: "panel", length: width, width: "B+6", level: -1, upside_down: false, sides: "" });
        d = next;
        before = r;
    }
    v.push(d.set("L", 150).set("B", 210).set("SP", 20).note("L and B are the size of the pages, SP the thickness of the book."));
    v
}

/// Drawers and slipcases.
fn sliding() -> Vec<Design> {
    let mut v = Vec::new();
    let sleeve = |h: &str| format!("T wall={h} lid=B+2*GT+2 wall={h}:s10 glue=15:s11:o-1");
    for (no, title, cut) in [(130, "Drawer box with a ribbon hole, closed back", ""), (131, "Drawer box with thumb cuts in the sleeve", "{thumb=11}")] {
        let mut before = None;
        let (d, board, cover) = covered(new(no, title), &mut before, &Shell("L", "B", "H", 0), false);
        let mut d = d;
        if no == 130 {
            for part in [board, cover] {
                d = d.on("round_hole", part, &["bl", "tl"]).with("RY", "H*0.5").with("RDM", 6);
            }
        }
        let sides = sleeve("H+2*GT+2").replace(" wall=H+2*GT+2:s10", &format!(" {cut} wall=H+2*GT+2:s10"));
        let sides = if no == 130 { format!("{sides} R dust=H+2*GT+1:q0:r0:s8") } else { sides };
        let (d, _) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L+2*GT", width: "B+2*GT+2", level: 1, upside_down: false, sides: &sides });
        v.push(sized(d, 180, 110, 40));
    }
    let mut before = None;
    let (d, _, _) = covered(new(132, "Box with two drawers"), &mut before, &Shell("L", "B", "H", 0), false);
    let (d, _, _) = covered(d, &mut before, &Shell("L", "B", "H", 1), false);
    let (d, r) =
        piece(d, before.as_ref(), &Piece { base: "panel", length: "L+2*GT", width: "B+2*GT+2", level: 2, upside_down: false, sides: &sleeve("2*H+5*GT+4") });
    let (d, _) =
        piece(d, Some(&r), &Piece { base: "panel", length: "L+2*GT", width: "B+2*GT+1", level: -1, upside_down: false, sides: "T pad=10:a-90 B pad=10:a-90" });
    v.push(sized(d, 180, 120, 35).note("The loose shelf is glued into the sleeve between the drawers."));
    let slip = "T wall=H:s1 lid=B+1:s4 L wall=H:s2 B wall=H:s3 {tab=0.6*H}";
    let (d, r) =
        piece(new(133, "Slipcase with a divider"), None, &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: false, sides: slip });
    let (d, _) =
        piece(d, Some(&r), &Piece { base: "panel", length: "L-1", width: "B-1", level: -1, upside_down: false, sides: "L glue=12 T glue=12 B glue=12" });
    v.push(sized(d, 160, 230, 60).note("Open on the side where the books go in."));
    let (d, r) = piece(
        new(134, "Slipcase and a box with a lid"),
        None,
        &Piece {
            base: "panel",
            length: "L+4*GT+2",
            width: "B+4*GT+2",
            level: -1,
            upside_down: false,
            sides: &slip.replace('H', "(H+2*GT+2)").replace("B+1", "B+4*GT+3"),
        },
    );
    let mut before = Some(r);
    let (d, _, _) = covered(d, &mut before, &Shell("L", "B", "H", 0), false);
    let (d, _, _) = covered(d, &mut before, &Shell(LID.0, LID.1, "H", 1), true);
    v.push(sized(d, 150, 200, 35));
    v
}

/// Lid and base with many sides: a shell and its paper for both.
fn many_sided() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, n, side) in [
        (140, "Three-sided lid and base", 3, 150),
        (141, "Six-sided lid and base", 6, 75),
        (142, "Eight-sided lid and base", 8, 55),
        (143, "Twelve-sided lid and base, nearly round", 12, 38),
    ] {
        let half = (180.0 / f64::from(n)).to_radians();
        // From the middle to a side and to a corner, for each millimetre of the side.
        let (short, long, grow) = (0.5 / half.tan(), 0.5 / half.sin(), 2.0 * half.tan());
        let mut d = new(no, title);
        let mut before: Option<usize> = None;
        for (room, height, level, turned) in [("0", "H", 0, false), ("GT", "H", 0, true), ("GT+0.5", "LH0", 1, false), ("2*GT+0.5", "LH0", 1, true)] {
            if let Some(b) = before {
                d = d.on("beyond", b, &["p1", &format!("p{n}")]).with("OFF", format!("(S+4*GT)*{:.3}+(2*H+4*GT+2*TN)*1.1+20", short + 2.0 * long));
                let line = d.last();
                d = d.on("poly_base", line, &["s", "e"]);
                d.pieces += 1;
            } else {
                d = d.base("poly_base");
            }
            d = d.with("N", n).with("S", format!("S+({room})*{grow:.4}")).with("PV", level).with("PT", if level > 0 { "Yes" } else { "No" });
            if level == 0 && !turned {
                d = d.with("PU", "GT");
            }
            let part = d.last();
            before = Some(part);
            for i in 1..=n {
                let on = [format!("p{i}"), format!("p{}", i % n + 1)];
                d = d.on("leaf", part, &on).with("LH", if turned { format!("{height}+2*GT") } else { height.to_string() });
                let wall = d.last();
                if turned {
                    d = d.on("leaf", wall, &["l1", "r1"]).with("LH", "TN").with("LA", 180).with("LS", 6).with("LQ", 1).with("LN", 5);
                    // Every wall of the paper is glued to the next one.
                    d = d.on("corner_tab", wall, &["r1", "r0"]).with("FA", 360 / n).with("CT", 9);
                }
            }
        }
        v.push(d.set("S", side).set("H", 60).set("LH0", 25).note("LH0 is the height of the lid. GT is the grey board thickness, TN the turn-in."));
    }
    v
}

/// Boxes that fall open when the lid comes off.
fn surprise() -> Vec<Design> {
    let d = Design::new("RB 150", "Explosion box: three layers and a lid", FOLDER, Board::Carton);
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L", width: "L", level: 0, upside_down: false, sides: &shell("L") });
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L-6", width: "L-6", level: 1, upside_down: false, sides: &shell("(L-6)") });
    let (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L-12", width: "L-12", level: 2, upside_down: false, sides: &shell("(L-12)") });
    let lid = "T wall=LH0 {tab=14} B wall=LH0 {tab=14} L wall=LH0 R wall=LH0";
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+3*d()+1", width: "L+3*d()+1", level: 3, upside_down: true, sides: lid });
    vec![d.set("L", 100).set("LH0", 25).note("The walls are held up only by the lid. The layers are glued into each other on their bottoms.")]
}

pub fn all() -> Vec<Design> {
    [first(), lidded(), hinged(), sliding(), many_sided(), surprise()].concat()
}
