//! ECMA group C: cartons with one glue seam that aren't rectangular. Prisms, cut-off pyramids
//! and pyramids with 3, 4, 5, 6 or 8 sides.

use super::{Board, Design};

/// Shape, sides, bottom and top of every code that this program builds. The index puts the
/// pointed end of a pyramid first or last; 01 is the end that stays open or comes to a point.
const CODES: &str = "
10.10.01.01 10.10.10.10 10.10.10.15 10.10.11.11 10.10.20.20 10.10.20.21 10.10.90.20
10.30.11.10 10.30.11.11 10.30.20.20 10.30.20.21 10.30.90.90
10.40.10.10 10.40.11.11 10.40.20.20 10.40.60.20 10.40.60.21 10.40.90.90
10.50.10.10 10.50.11.11 10.50.90.90
20.10.10.10 20.10.11.11 20.10.20.20 20.10.90.20 20.20.10.10 20.20.11.11 20.20.20.20 20.20.60.20
20.30.10.10 20.30.11.11 20.30.11.90 20.30.20.20 20.40.10.10 20.40.11.11 20.40.11.90 20.40.20.20
20.50.10.10 20.50.11.11
30.10.01.10 30.10.01.11 30.10.01.20 30.10.01.90 30.20.10.01 30.20.11.01 30.20.20.01
30.30.01.10 30.30.01.11 30.30.01.20 30.30.01.90 30.40.01.10 30.40.01.11 30.40.01.20 30.40.01.90
30.50.01.10 30.50.01.11 30.50.01.90";

/// More pairs of ends for the same bodies, with our own numbers. `40` is a cup: a cut-off pyramid that
/// is wider at its open top. `70` has twelve sides, `80` ten. A glued lid and a tuck lid have the same outline
/// here, so each pair is listed once.
#[rustfmt::skip]
const MORE: &[(u16, &str)] = &[
    (301, "10.10.20.01"), (304, "10.10.11.20"), (306, "10.10.90.90"), (307, "10.10.90.01"),
    (501, "10.30.01.01"), (502, "10.30.90.01"), (503, "10.30.20.01"), (506, "10.30.90.20"),
    (601, "10.40.01.01"), (602, "10.40.60.01"), (603, "10.40.90.01"), (604, "10.40.20.01"), (606, "10.40.11.20"),
    (608, "10.40.60.11"), (609, "10.40.60.90"), (610, "10.40.90.20"), (611, "10.40.20.21"),
    (801, "10.50.01.01"), (802, "10.50.60.01"), (803, "10.50.90.01"), (805, "10.50.60.11"), (806, "10.50.60.90"), (807, "10.50.60.20"),
    (120, "10.70.90.90"), (121, "10.70.90.01"), (122, "10.70.11.11"),
    (420, "20.20.90.20"), (421, "20.20.60.01"), (422, "20.20.60.90"), (423, "20.30.90.20"), (424, "20.40.60.20"), (425, "20.40.90.20"), (426, "20.40.60.90"), (427, "20.50.60.11"),
    (428, "20.50.60.90"), (429, "20.40.01.01"),
    (440, "30.20.60.01"), (441, "30.40.60.01"), (442, "30.50.60.01"), (443, "30.20.90.01"),
    (460, "40.20.01.60"), (461, "40.20.01.90"), (462, "40.20.01.10"), (463, "40.30.01.90"), (464, "40.30.01.10"), (465, "40.40.01.60"), (466, "40.40.01.90"),
    (467, "40.40.01.10"), (468, "40.50.01.60"), (469, "40.50.01.90"), (470, "40.70.01.90"), (471, "40.10.01.10"),
    (312, "10.10.11.01"),
    (513, "10.30.11.01"), (515, "10.30.90.21"), (622, "10.40.11.01"),
    (624, "10.40.90.21"), (811, "10.50.20.01"), (812, "10.50.90.20"), (813, "10.50.60.21"),
    (814, "10.50.11.20"), (123, "10.70.01.01"), (124, "10.70.10.10"), (125, "10.70.60.01"),
    (126, "10.70.60.11"), (127, "10.70.60.90"), (130, "10.80.01.01"), (131, "10.80.90.90"), (132, "10.80.60.01"),
    (133, "10.80.60.90"), (134, "10.80.11.11"), (135, "10.80.90.01"), (136, "10.80.60.20"), (137, "10.80.20.20"), (400, "20.10.01.01"),
    (401, "20.10.90.90"), (402, "20.10.90.01"), (403, "20.20.01.01"), (404, "20.20.90.90"), (405, "20.20.60.11"), (406, "20.30.01.01"),
    (407, "20.30.90.90"), (408, "20.30.90.01"), (409, "20.40.60.01"), (410, "20.40.90.90"), (411, "20.40.60.11"), (412, "20.40.90.01"),
    (431, "20.50.60.20"), (432, "20.50.60.01"), (433, "20.50.90.90"), (434, "20.50.90.20"), (435, "20.70.90.90"),
    (436, "20.70.90.01"), (437, "20.70.60.90"), (438, "20.80.90.90"), (439, "20.80.60.90"), (444, "30.70.90.01"), (445, "30.70.11.01"),
    (446, "30.80.90.01"), (447, "30.80.60.01"), (473, "40.20.01.11"),
    (475, "40.30.01.11"), (477, "40.40.01.11"), (478, "40.50.01.20"), (480, "40.50.01.11"),
    (481, "40.70.01.60"), (482, "40.70.01.11"), (483, "40.80.01.90"), (484, "40.80.01.60"), (485, "40.10.01.90"),
];

fn closure_name(no: u8) -> &'static str {
    match no {
        10 => "full overlap seal end",
        11 => "seal end with short flaps",
        15 => "seal end with header",
        20 => "tuck end",
        21 => "tuck end with hang tab",
        60 => "crash-lock",
        90 => "rosette",
        _ => "open",
    }
}

struct End {
    /// Points on that end of the body, one more than there are sides.
    points: Vec<String>,
    sides: usize,
    bottom: bool,
    /// Side length and fold angle there.
    side: &'static str,
    angle: String,
}

fn close(mut d: Design, no: u8, e: &End) -> Design {
    let n = e.sides;
    let to_centre = format!("{}/2/tan({})", e.side, 180.0 / n as f64);
    // The lid goes on the second side, so that it has a neighbour on both sides.
    let on = |i: usize| [e.points[i].clone(), e.points[i + 1].clone()];
    let put = |d: Design, component: &'static str, i: usize| {
        let d = d.on(component, 0, &on(i));
        if e.bottom {
            d.mirrored()
        } else {
            d
        }
    };
    let home = 1.min(n - 1);
    // A wide lid leaves no room for flaps right beside it.
    let beside = |i: usize| (i + 1) % n == home || (home + 1) % n == i;
    match no {
        10 | 15 | 20 | 21 => {
            for i in (0..n).filter(|i| *i != home && !(beside(*i) && n != 4) || (n == 3 && *i != home)) {
                if matches!(no, 15 | 21) && i == (home + n / 2) % n {
                    d = put(d, "hang_panel", i);
                    continue;
                }
                let slant = if n == 3 { if e.side == "S2" { "FH*tan(55)" } else { "FH*tan(32)" }.to_string() } else { format!("FH*tan({})", 180.0 / n as f64) };
                d = put(d, "flap", i).with("FA", &e.angle).with("FH", format!("({to_centre})*0.6")).with("FS", slant);
            }
            d = put(d, "poly_lid", home).with("N", n).with("FA", &e.angle);
            let lid = d.last();
            // Tucks, or glued flaps, on the sides across from the hinge.
            let across: Vec<usize> = match n {
                // Right beside the header there is no room for a flap.
                3 if matches!(no, 15 | 21) => vec![1],
                3 => vec![1, 2],
                4 => vec![2],
                5 => vec![2, 3],
                6 => vec![2, 3, 4],
                _ => vec![n / 2 - 1, n / 2, n / 2 + 1],
            };
            for i in across {
                let ends = [format!("p{i}"), if i + 1 == n { "pe".into() } else { format!("p{}", i + 1) }];
                let far = n % 2 == 0 && i == n / 2;
                d = d
                    .on("lid_flap", lid, &ends)
                    .with("FA2", if matches!(no, 15 | 21) && far { "90" } else { e.angle.as_str() })
                    .with("FT", format!("min(14,{}*0.25)", e.side))
                    .with("FQ", 90.0 - 360.0 / n as f64 * 0.45);
                if e.bottom {
                    d = d.mirrored();
                }
            }
            d
        }
        11 => {
            for i in 0..n {
                let slant = format!("FH*tan({})*0.96", 90.0 - 180.0 / n as f64 - 0.01);
                let _ = &slant;
                d = put(d, "flap", i).with("FA", &e.angle).with("FH", format!("({to_centre})*0.62")).with("FS", format!("{}*0.2", e.side)).with("FR", 3);
            }
            d
        }
        60 => {
            for i in 0..n {
                d = if i % 2 == 1 {
                    put(d, "crash_petal", i).with("NA", 360.0 / n as f64).with("FA", &e.angle).with("PC", &to_centre)
                } else {
                    put(d, "flap", i).with("FA", &e.angle).with("FH", format!("({to_centre})*1.15")).with("FS", format!("{}*0.24", e.side))
                };
            }
            d
        }
        90 => {
            for i in 0..n {
                d = put(d, "petal", i).with("PC", &to_centre).with("FA", &e.angle);
            }
            d
        }
        _ => d,
    }
}

fn shape(code: &str) -> Design {
    let c: Vec<u8> = code.split('.').map(|p| p.parse().expect("codes in this file")).collect();
    let (n, word) = match c[1] {
        10 => (3, "Three"),
        20 => (4, "Four"),
        30 => (5, "Five"),
        40 => (6, "Six"),
        70 => (12, "Twelve"),
        80 => (10, "Ten"),
        _ => (8, "Eight"),
    };
    let (kind, body) = match c[0] {
        10 => ("prism", "strip"),
        20 => ("cut-off pyramid", "pyramid"),
        40 => ("cup", "pyramid"),
        _ => ("pyramid", "pyramid"),
    };
    // A pyramid has one end only, whichever way its code is written.
    let (bottom, top) = if c[0] == 30 { (c[2].max(c[3]), 1) } else { (c[2], c[3]) };
    let ends = match (bottom, top) {
        (b, 1) if c[0] == 30 => format!("{} base", closure_name(b)),
        (1, 1) => "open ends".into(),
        (1, t) if c[0] == 40 => format!("{} bottom", closure_name(t)),
        (b, t) if b == t => format!("{}, top and bottom", closure_name(t)),
        (b, t) => format!("{}, {} bottom", closure_name(t), closure_name(b)),
    };
    let folder = format!("Folding carton/ECMA C, prisms, pyramids/{word} sides");
    let mut d = Design::new(&format!("C{code}"), &format!("{word}-sided {kind}, {ends}"), &folder, Board::Carton).base(body).with("N", n);
    let round = 360.0 / n as f64;
    let names = |p: &str| -> Vec<String> {
        // The strip calls its last point `e`; the pyramid just goes on counting.
        (1..=n).map(|i| format!("{p}{i}")).chain([if body == "strip" { format!("{p}e") } else { format!("{p}{}", n + 1) }]).collect()
    };
    if body == "strip" {
        d = d.with("PW", "S").with("FA", round).on("glue_flap", 0, &["b1", "t1"]).with("FA", round);
        for (no, p, is_bottom) in [(bottom, "b", true), (top, "t", false)] {
            d = close(d, no, &End { points: names(p), sides: n, bottom: is_bottom, side: "S", angle: "90".into() });
        }
        let s = match n {
            3 => 80,
            5 => 55,
            6 => 48,
            10 => 32,
            12 => 26,
            _ => 38,
        };
        return d.set("S", s).set("H", 120);
    }
    // Sides that lean in: the angle between two of them, and the angles at both ends.
    let tilt = format!("(S1-S2)/2/tan({})/H", 180.0 / n as f64);
    let between = format!("acos((cos({round})+({tilt})^2)/(1+({tilt})^2))");
    if c[0] == 40 {
        d = d.with("PYU", "Yes");
    }
    if matches!(c[0], 20 | 40) {
        d = d.on("glue_flap", 0, &["b1", "t1"]).with("FA", &between);
        d = close(d, top, &End { points: names("t"), sides: n, bottom: false, side: "S2", angle: format!("90-atan({tilt})") });
    } else {
        d = d.on("glue_flap", 0, &["b1", "t1"]).with("FA", &between).with("GLB", format!("90-1.7*atan(S1/2/(H*sqrt(1+({tilt})^2)))"));
    }
    d = close(d, bottom, &End { points: names("b"), sides: n, bottom: true, side: "S1", angle: format!("90+atan({tilt})") });
    let (a, b) = match n {
        3 => (90, 50),
        4 => (80, 45),
        5 => (60, 36),
        6 => (52, 32),
        10 => (34, 22),
        12 => (28, 20),
        _ => (42, 26),
    };
    if c[0] == 40 {
        return d.set("S1", a * 17 / 20).set("S2", format!("S1*{:.2}", f64::from(b * 20) / f64::from(a * 17))).set("H", 130);
    }
    // The upper sides follow the lower ones until somebody types a number.
    let top = if c[0] == 30 { "0".to_string() } else { format!("S1*{:.2}", f64::from(b) / f64::from(a)) };
    d.set("S1", a).set("S2", top).set("H", 100)
}

/// The shape under one of our own numbers.
fn own(no: u16, code: &str) -> Design {
    let mut d = shape(code);
    d.code = format!("PR {no}");
    d.folder = d.folder.replace("ECMA C, prisms, pyramids", "More prisms and pyramids");
    d
}

fn window(no: u16, title: &str, code: &str) -> Design {
    let mut d = own(no, code);
    d.title = title.into();
    d.on("window", 0, &["t1", "t2"]).with("WW", "W*0.65").with("WH", "H*0.6").with("WY", "H*0.2")
}

pub fn all() -> Vec<Design> {
    let mut v: Vec<Design> = CODES.split_whitespace().map(shape).collect();
    v.extend(MORE.iter().map(|(no, code)| own(*no, code)));
    v.push(window(308, "Three-sided prism with a window, tuck ends", "10.10.20.20"));
    v.push(window(612, "Six-sided prism with a window, crash-lock bottom", "10.40.60.20"));
    v.push(window(530, "Five-sided prism with a window, tuck ends", "10.30.20.20"));
    v.push(window(820, "Eight-sided prism with a window, crash-lock bottom", "10.50.60.20"));
    v.push(window(490, "Four-sided cut-off pyramid with a window, tuck ends", "20.20.20.20"));
    v.push(window(491, "Six-sided cut-off pyramid with a window, crash-lock bottom", "20.40.60.20"));
    v
}
