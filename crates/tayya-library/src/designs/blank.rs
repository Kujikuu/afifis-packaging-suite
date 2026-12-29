//! A short way to write boxes that fold out of one flat panel: trays, folders, wraps and pads.
//!
//! ```text
//! T wall=H {tab=40} lid=B {ear=30} tuck=35  B wall=H {tab=40}  L roll=H  R roll=H
//! ```
//!
//! `T`, `R`, `B` and `L` pick a side of the base: top, right, bottom, left. After it come the
//! panels on that side, one hanging on the other, each with its depth. Braces hold what hangs on
//! both ends of the panel before them; `<` and `>` in front keep it to the left or the right one.
//! `^` in front of a hole puts it on the fold that the last panel hangs on, and `~` in front puts
//! something on the inner wall of a double wall.
//! Inside braces, `|` hangs one more panel on the outer edge of a flap, and `[a,b]` hangs panels on
//! its two ends: `a` on the end near the fold, `b` on the far one, `-` for none.
//! Options follow a colon: `a` fold angle, `s` step, `q` slant, `r` corner radius, `i` narrower on
//! each side, `o` board thicknesses below its neighbours.

use super::Design;

/// Where a piece starts and how it is shown.
pub(super) struct Piece<'a> {
    /// `panel` lies on the table, `frame` stands up.
    pub base: &'static str,
    pub length: &'a str,
    pub width: &'a str,
    /// Place in the stack when the box has more pieces, or -1.
    pub level: i32,
    pub upside_down: bool,
    pub sides: &'a str,
}

/// The base of a piece, and how far the piece reaches above it, as a formula.
#[derive(Clone)]
pub(super) struct Reach {
    pub part: usize,
    pub up: String,
}

/// Name number, fold angle and step for each kind of plain panel.
fn plain(kind: &str) -> Option<(u8, i32, i32)> {
    Some(match kind {
        "wall" => (0, 90, 2),
        "lid" => (1, 90, 9),
        "tuck" => (2, 90, 8),
        "ear" => (3, 90, 8),
        "dust" => (4, 90, 6),
        "inner" => (5, 180, 6),
        "cover" => (6, 90, 10),
        "glue" => (7, 90, 1),
        "pad" => (8, 90, 2),
        _ => return None,
    })
}

const LEFT: [&str; 2] = ["l0", "l1"];
const RIGHT: [&str; 2] = ["r1", "r0"];

/// Adds one panel. Returns true when more panels can hang on it.
fn hang(mut d: Design, token: &str, on: usize, ends: &[&str; 2]) -> (Design, bool, String) {
    let mut words = token.split(':');
    let (kind, depth) = words.next().and_then(|w| w.split_once('=')).unwrap_or_else(|| panic!("{token} needs a depth"));
    let options: Vec<(&str, &str)> = words.map(|w| w.split_at(1)).collect();
    if let Some((name, angle, step)) = plain(kind) {
        d = d.on("leaf", on, ends).with("LH", depth).with("LN", name);
        let find = |k: &str| options.iter().find(|o| o.0 == k).map(|o| o.1.to_string());
        d = d.with("LA", find("a").unwrap_or(angle.to_string())).with("LS", find("s").unwrap_or(step.to_string()));
        for (k, p) in [("q", "LQ"), ("r", "LR"), ("i", "LI"), ("o", "LO")] {
            // Dust flaps and tucks slip under what closes after them.
            let usual = match (kind, k) {
                ("dust" | "tuck" | "ear" | "glue", "o") => "1",
                ("dust", "q") | ("ear", "q") => "3",
                ("dust" | "tuck" | "ear", "r") => "5",
                ("ear" | "tuck" | "inner", "i") => "1",
                _ => "0",
            };
            d = d.with(p, find(k).unwrap_or(usual.into()));
        }
        return (d, true, depth.into());
    }
    let right = ends == &RIGHT;
    let yes = |b: bool| if b { "Yes" } else { "No" };
    match kind {
        "tab" => (d.on("corner_tab", on, ends).with("CT", depth).with("CA", 6), false, depth.into()),
        "web" => (d.on("web_corner", on, ends).with("BR", yes(right)), false, depth.into()),
        "webout" => (d.on("web_corner", on, ends).with("BR", yes(right)).with("XI", "No"), false, depth.into()),
        "diag" => (d.on("fold_flat", on, ends).with("BR", yes(right)), false, "0".into()),
        "roll" => (d.on("roll_wall", on, ends).with("H", depth), true, format!("2*({depth})+4*d()")),
        "roll2" => (d.on("roll_wall", on, ends).with("H", depth).with("RS", 2), true, format!("2*({depth})+4*d()")),
        "hollow" => (d.on("buffer_wall", on, ends).with("H", depth), true, format!("2*({depth})+BW*2")),
        "hollow2" => (d.on("buffer_wall", on, ends).with("H", depth).with("RS", 2), true, format!("2*({depth})+BW*2")),
        "hand" => (d.on("hand_hole", on, ends).with("HE", depth), true, "0".into()),
        "male" => (d.on("lock_male", on, ends).with("LH", depth), true, depth.into()),
        "female" => (d.on("lock_female", on, ends).with("LH", depth), true, depth.into()),
        "holes" => {
            // `n2` puts them in two rows.
            let rows = options.iter().find(|o| o.0 == "n").map_or("1", |o| o.1);
            (d.on("neck_holes", on, ends).with("DM", depth).with("NR", rows), true, "0".into())
        }
        "cups" => (d.on("cup_cuts", on, ends).with("CH", depth), true, "0".into()),
        "lug" => (d.on("stack_lug", on, ends).with("SG", depth), true, "0".into()),
        "notch" => (d.on("stack_notch", on, ends).with("SG", depth), true, "0".into()),
        "hook" => (d.on("hook_cut", on, ends).with("HD", depth), true, "0".into()),
        "slots" => (d.on("wall_slots", on, ends).with("SD", depth), true, "0".into()),
        "cans" => (d.on("can_slots", on, ends).with("DM", depth), true, "0".into()),
        "window" => (d.on("window", on, ends).with("WY", depth), true, "0".into()),
        "thumb" => (d.on("thumb_cut", on, ends).with("TC", depth), true, "0".into()),
        "hooks" => (d.on("hook_rows", on, ends).with("HKY", depth), true, "0".into()),
        "bags" => (d.on("slit_rows", on, ends).with("SLY", depth), true, "0".into()),
        "hanger" => (d.on("hang_hook", on, ends).with("HOY", depth), true, "0".into()),
        "tear" => (d.on("tear_line", on, ends).with("TLY", depth), true, "0".into()),
        "cords" => (d.on("cord_pair", on, ends).with("CPY", depth), true, "0".into()),
        "tag" => (d.on("tag_end", on, ends).with("TGH", depth), false, depth.into()),
        "dome" => (d.on("header_panel", on, ends).with("HB", depth).with("HBR", format!("min(W/2,{depth})-0.1")), false, depth.into()),
        "coil" => (d.on("coil_holes", on, ends).with("CLY", depth), true, "0".into()),
        "doors" => (d.on("cell_doors", on, ends).with("CDY", depth), true, "0".into()),
        "euro" => (d.on("euro_hole", on, ends).with("EY", depth), true, "0".into()),
        "slot" => (d.on("tear_slot", on, ends).with("OC", depth), true, "0".into()),
        "strip" => (d.on("tear_strip", on, ends).with("TY", depth), true, "0".into()),
        "round" | "arch" | "oval" | "heart" | "vents" | "strap" | "coin" => {
            // Openings with a shape. `y` is where a round one has its middle, `w` and `h` are sizes.
            let at = |k: &str, usual: &str| options.iter().find(|o| o.0 == k).map_or(usual.to_string(), |o| o.1.to_string());
            let d = match kind {
                "round" => d.on("round_hole", on, ends).with("RDM", depth).with("RY", format!("0-({})", at("y", "W/2"))),
                "arch" => d.on("arch_window", on, ends).with("AWY", depth).with("AWW", at("w", "W*0.6")).with("AWH", at("h", "W*0.5")),
                "oval" => d.on("oval_window", on, ends).with("OWY", depth).with("OWW", at("w", "W*0.6")).with("OWH", at("h", "W*0.4")),
                "heart" => d.on("heart_window", on, ends).with("HTY", depth).with("HTW", at("w", "W*0.4")),
                "vents" => d.on("vent_slots", on, ends).with("VSY", depth).with("VSH", at("h", "20")),
                "strap" => d.on("strap", on, ends).with("STY", depth),
                _ => d.on("coin_slot", on, ends).with("CSY", format!("0-({depth})")),
            };
            (d, true, "0".into())
        }
        "point" => (d.on("point_flap", on, ends).with("PFH", depth).with("LA", 90).with("LS", 10).with("LO", -1), false, depth.into()),
        "slits" => (d.on("shelf_slits", on, ends).with("SY", depth), true, "0".into()),
        "front" => (d.on("lid_front", on, ends).with("H", depth), false, depth.into()),
        _ => panic!("unknown kind of panel: {token}"),
    }
}

/// Words that cut something into the panel before them.
const HOLES: [&str; 28] = [
    "tear", "cords", "round", "arch", "oval", "heart", "vents", "strap", "coin", "coil", "hooks", "bags", "hanger", "doors", "euro", "slot", "strip", "hand",
    "holes", "cans", "window", "thumb", "slits", "cups", "lug", "notch", "hook", "slots",
];

fn is_hole(token: &str) -> bool {
    token.split_once('=').is_some_and(|(kind, _)| HOLES.contains(&kind))
}

/// Adds what stands inside braces to one end of a panel. Returns how far the first flap reaches.
fn hang_flap(mut d: Design, text: &str, on: usize, left: bool) -> (Design, String) {
    let (mut on, mut ends) = (on, if left { LEFT } else { RIGHT });
    if let Some(inner) = text.strip_prefix('~') {
        return hang_on(d, inner, on, &if left { ["l2", "l3"] } else { ["r3", "r2"] }, left);
    }
    let mut first = String::new();
    for (i, link) in split_outside(text, '|').into_iter().enumerate() {
        let depth;
        (d, depth) = hang_on(d, link, on, &ends, left);
        if i == 0 {
            first = depth;
        }
        if !is_hole(link) {
            // The part itself comes before whatever hangs on its ends.
            on = d
                .uses
                .iter()
                .enumerate()
                .skip(on + 1)
                .filter(|(_, u)| matches!(&u.at, super::At::On(p, e) if *p == on && *e == ends))
                .map(|(i, _)| i)
                .last()
                .unwrap_or(on);
            ends = ["l1", "r1"];
        }
    }
    (d, first)
}

/// One flap with the panels on its own two ends.
fn hang_on(mut d: Design, link: &str, on: usize, ends: &[&str; 2], left: bool) -> (Design, String) {
    let (token, more) = link.split_once('[').map_or((link, ""), |(t, m)| (t, m.trim_end_matches(']')));
    let depth;
    (d, _, depth) = hang(d, token, on, ends);
    let part = d.last();
    for (i, item) in split_outside(more, ',').into_iter().enumerate().filter(|(_, t)| !t.is_empty() && *t != "-") {
        // The near end is the left one when the flap itself is on the left.
        (d, _) = hang_flap(d, item, part, (i == 0) == left);
    }
    (d, depth)
}

/// Splits at `mark`, but not inside brackets.
fn split_outside(text: &str, mark: char) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, c) in text.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            _ if c == mark && depth == 0 => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

/// Hangs the panels of `sides` around part `base`.
pub(super) fn sides(mut d: Design, base: usize, sides: &str) -> (Design, String, String) {
    let text = sides.replace('{', " { ").replace('}', " } ");
    let mut last = base;
    let mut ends = ["", ""];
    let mut inside = false;
    let mut side = "";
    let mut reach = [String::from("0"), String::from("0")];
    let mut beside = String::from("0");
    for t in text.split_whitespace() {
        match t {
            "T" | "R" | "B" | "L" => {
                last = base;
                side = t;
                ends = match t {
                    "T" => ["tl", "tr"],
                    "R" => ["tr", "br"],
                    "B" => ["br", "bl"],
                    _ => ["bl", "tl"],
                };
            }
            "{" => inside = true,
            "}" => inside = false,
            _ if inside => {
                let (token, both) = (t.trim_start_matches(['<', '>']), !t.starts_with(['<', '>']));
                let mut depth = String::new();
                if both || t.starts_with('<') {
                    (d, depth) = hang_flap(d, token, last, true);
                }
                if both || t.starts_with('>') {
                    (d, depth) = hang_flap(d, token, last, false);
                }
                if matches!(side, "L" | "R") {
                    beside = format!("max({beside},{depth})");
                }
            }
            // Cut into the fold that the last panel hangs on.
            // `^hand` and `^doors` repeat a hole or a divider on the other side of the fold.
            // Openings from fold to fold need both folds, so they come after the next panel.
            _ if t.starts_with("^cups") || t.starts_with("^doors") || t.starts_with("^coil") || t.starts_with("^hand") => {
                d = hang(d, &t[1..], last, &["r0", "l0"]).0
            }
            _ if t.starts_with('^') => d = hang(d, &t[1..], last, &["l0", "r0"]).0,
            _ if t.starts_with('~') => d = hang(d, &t[1..], last, &["r2", "l2"]).0,
            _ => {
                let (next, more, depth) = hang(d, t, last, &ends);
                d = next;
                // A hole is in the panel before it, not a panel of its own.
                let hole = is_hole(t);
                if more && !hole {
                    last = d.last();
                    ends = ["l1", "r1"];
                }
                match side {
                    "T" => reach[0] = format!("{}+{depth}", reach[0]),
                    "B" => reach[1] = format!("{}+{depth}", reach[1]),
                    _ => {}
                }
            }
        }
    }
    let [up, down] = reach;
    (d, format!("max({up},{beside})"), format!("max({down},{beside})"))
}

/// Adds a piece. The next pieces go above the ones before them on the sheet.
pub(super) fn piece(mut d: Design, before: Option<&Reach>, p: &Piece) -> (Design, Reach) {
    let place = |d: Design, down: &str, before: Option<&Reach>| match before {
        None => d.base(p.base),
        Some(b) => {
            let d = d.on("beyond", b.part, &["tl", "tr"]).with("OFF", format!("{}+{down}+30", b.up));
            let line = d.last();
            d.on(p.base, line, &["s", "e"])
        }
    };
    // What hangs below has to be known before the piece can be placed.
    let (_, _, down) = sides(d.clone().base(p.base), d.uses.len(), p.sides);
    if before.is_some() {
        d.pieces += 1;
    }
    d = place(d, &down, before).with("PL", p.length).with("PB", p.width).with("PV", p.level);
    if p.upside_down {
        d = d.with("PT", "Yes");
    }
    let part = d.last();
    let (d, up, _) = sides(d, part, p.sides);
    (d, Reach { part, up })
}

/// What the base needs between the creases of two opposite walls, so that `size` is free inside.
///
/// Boards fold around the middle of their thickness, so half a board of a plain wall stands inside
/// its crease; the other half makes room for the tabs in the corners. A wall that folds over itself
/// stands two and a half boards inside: its own half, a tab, and the inner wall.
pub(super) fn between(size: &str, text: &str, pair: [&str; 2]) -> String {
    let (mut boards, mut more) = (0.0, String::new());
    let words: Vec<&str> = text.split_whitespace().collect();
    let chain = |side: &str| -> Vec<&str> {
        let rest = words.iter().skip_while(|w| **w != side).skip(1);
        rest.copied().take_while(|w| !["T", "R", "B", "L"].contains(w)).collect()
    };
    // Whether such a flap hangs on the ends of such a panel. Holes in the panel stand between the two words.
    let ends = |own: &[&str], panel: &str, flap: &str| {
        let flaps = own.iter().enumerate().filter(|(_, w)| w.starts_with(flap));
        flaps.filter_map(|(i, _)| own[..i].iter().rfind(|w| !is_hole(w))).any(|w| w.starts_with(panel))
    };
    for side in pair {
        let own = chain(side);
        let has = |kind: &str| own.iter().any(|w| w.starts_with(kind));
        boards += match () {
            _ if has("roll") || (has("wall") && has("inner")) => 2.5,
            _ => 1.0,
        };
        if has("roll") {
            more += "+0.5";
        } else if has("hollow") {
            more += "+BW";
        }
        // What a lid tucks in lies between the goods and the opposite wall.
        if has("lid") && has("tuck") {
            boards += 1.0;
        }
    }
    for side in ["T", "R", "B", "L"].iter().filter(|s| !pair.contains(s)) {
        let own = chain(side);
        // Ears of a lid slip in between the goods and the walls, behind the tabs.
        if ends(&own, "lid=", "{ear=") && !own.iter().any(|w| w.starts_with("lid=40")) {
            boards += match () {
                // The second bottom lies over the ears.
                _ if own.iter().any(|w| w.starts_with("cover")) => 1.0,
                _ if text.contains("roll") => 2.0,
                _ => 3.0,
            };
        }
        // Walls that hang on the ends of other walls close the box in two layers.
        if ends(&own, "wall=", "{wall=") {
            boards += 1.0;
        }
    }
    format!("{size}+{boards}*d(){more}")
}

/// A box that is one piece, lying on its base.
pub(super) fn tray(d: Design, length: &str, width: &str, text: &str) -> Design {
    piece(d, None, &Piece { base: "panel", length, width, level: -1, upside_down: false, sides: text }).0
}

/// A box that is one piece, whose sizes are those of the room inside. In its text, `PL` and `PB`
/// are the length and width of the base.
pub(super) fn tray_for(d: Design, text: &str) -> Design {
    let (length, width) = (between("L", text, ["L", "R"]), between("B", text, ["T", "B"]));
    let sides = text.replace("PL", &format!("({length})")).replace("PB", &format!("({width})"));
    tray(d, &length, &width, &sides)
}
