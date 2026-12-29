//! Boxes that belong together: a carton with the boxes that it holds, a gift box with its insert, a
//! loaded pallet. Every part is a drawing of its own, and follows the sizes of the first one.

use super::Design;
use crate::{board_for, open_design};
use tayya_model::goods::{Goods, Shape, Spot, Value};
use tayya_model::{DrawingId, DrawingKind, Model3D, Param, Project};

/// Group of the sizes that follow from the others.
const REST: &str = "Box";

#[derive(Debug)]
pub struct Set {
    code: &'static str,
    title: &'static str,
    note: &'static str,
    /// The box that everything stands in.
    design: &'static str,
    /// Sizes that the person types: name, what it is, and how much at first.
    sizes: &'static [(&'static str, &'static str, f64)],
    /// Sizes of the main box, worked out from those.
    rest: &'static [(&'static str, &'static str)],
    parts: &'static [Part],
}

#[derive(Debug)]
struct Part {
    name: &'static str,
    what: What,
    spot: Spot,
    /// Formulas for its place, how many there are, and how big a simple shape is.
    rules: &'static [(Value, &'static str)],
    gap: f64,
    turn: [f64; 3],
}

#[derive(Debug)]
enum What {
    /// Another design, and its sizes. `main_` stands in front of the sizes of the first box.
    Design(&'static str, &'static [(&'static str, &'static str)]),
    Block([u8; 3]),
    Can([u8; 3]),
}

use Value::{CountX, CountY, CountZ, Height, Length, Width, Z};

const fn part(name: &'static str, what: What, rules: &'static [(Value, &'static str)]) -> Part {
    Part { name, what, spot: Spot::Inside, rules, gap: 1.0, turn: [0.0; 3] }
}

/// Sizes of a small box in rows.
const ROWS: [(&str, &str, f64); 3] = [("PL", "Length of one box", 70.0), ("PW", "Width of one box", 45.0), ("PH", "Height of one box", 120.0)];
const COUNT: [(Value, &str); 3] = [(CountX, "NX"), (CountY, "NY"), (CountZ, "NZ")];
/// A tuck end carton in those sizes.
const SMALL: What = What::Design("A20.20.03.03", &[("A", "main_PL"), ("B", "main_PW"), ("H", "main_PH")]);

#[rustfmt::skip]
static SETS: &[Set] = &[
    Set {
        code: "ST 101", title: "Shipping carton with 12 boxes", design: "FEFCO 0201",
        note: "Type the size of one box and how many there are. The carton follows.",
        sizes: &[ROWS[0], ROWS[1], ROWS[2], ("NX", "Number in length", 3.0), ("NY", "Number in width", 2.0), ("NZ", "Number of layers", 2.0)],
        rest: &[("L", "NX*(PL+1)+3"), ("B", "NY*(PW+1)+3"), ("H", "NZ*(PH+1)+3")],
        parts: &[part("Box", SMALL, &COUNT)],
    },
    Set {
        code: "ST 102", title: "Shelf tray with 10 boxes", design: "FEFCO 0422",
        note: "Type the size of one box and how many there are. The tray follows.",
        sizes: &[ROWS[0], ROWS[1], ROWS[2], ("NX", "Number in length", 5.0), ("NY", "Number in width", 2.0)],
        rest: &[("L", "NX*(PL+1)+3"), ("B", "NY*(PW+1)+3"), ("H", "PH*0.4")],
        parts: &[part("Box", SMALL, &[COUNT[0], COUNT[1]])],
    },
    Set {
        code: "ST 103", title: "Counter display with 12 boxes", design: "DS 101",
        note: "Type the size of one box and how many there are. The display follows.",
        sizes: &[("PL", "Length of one box", 55.0), ("PW", "Width of one box", 40.0), ("PH", "Height of one box", 95.0), ("NX", "Number in length", 4.0), ("NY", "Number in width", 3.0)],
        rest: &[("L", "NX*(PL+1)+4"), ("B", "NY*(PW+1)+4"), ("BH", "PH*2.3"), ("H1", "PH*0.45"), ("H2", "PH*1.25")],
        parts: &[part("Box", SMALL, &[COUNT[0], COUNT[1]])],
    },
    Set {
        code: "ST 104", title: "Gift box with a jar in a platform", design: "RB 101",
        note: "The platform holds the jar in the middle. Both follow the size of the box.",
        sizes: &[("L", "Length", 120.0), ("B", "Width", 120.0), ("H", "Height", 90.0), ("JD", "Diameter of the jar", 62.0), ("JH", "Height of the jar", 72.0)],
        rest: &[],
        parts: &[
            part("Platform", What::Design("IN 101", &[("L", "main_L-1"), ("B", "main_B-1"), ("H", "main_H*0.45"), ("DM", "main_JD+1.5")]), &[]),
            part("Jar", What::Can([190, 150, 110]), &[(Length, "JD"), (Height, "JH")]),
        ],
    },
    Set {
        code: "ST 105", title: "Mailer with two boxes on a raised floor", design: "FEFCO 0427",
        note: "The raised floor keeps the boxes away from the bottom of the mailer.",
        sizes: &[("PL", "Length of one box", 100.0), ("PW", "Width of one box", 130.0), ("PH", "Height of one box", 40.0), ("NX", "Number in length", 2.0), ("FH", "Height of the raised floor", 20.0)],
        rest: &[("L", "NX*(PL+1)+4"), ("B", "PW+4"), ("H", "PH+FH+4")],
        parts: &[
            part("Raised floor", What::Design("IN 113", &[("L", "main_L-2"), ("B", "main_B-2"), ("H", "main_FH")]), &[]),
            Part {
                turn: [0.0, 0.0, 90.0],
                ..part("Box", What::Design("B20.02.00.55", &[("A", "main_PW"), ("B", "main_PL"), ("H", "main_PH")]), &[(CountX, "NX"), (Z, "FH+1")])
            },
        ],
    },
    Set {
        code: "ST 106", title: "Pallet with cartons", design: "FEFCO 0900",
        note: "The cartons share the pallet evenly. The sheet between them and the pallet is the first drawing.",
        sizes: &[("L", "Length of the pallet", 1200.0), ("B", "Width of the pallet", 800.0), ("NX", "Number in length", 3.0), ("NY", "Number in width", 2.0), ("NZ", "Number of layers", 4.0), ("CH", "Height of a carton", 280.0)],
        rest: &[],
        parts: &[
            part("Pallet", What::Block([205, 170, 125]), &[(Length, "L"), (Width, "B"), (Height, "144"), (Z, "-150")]),
            Part { gap: 2.0, ..part("Carton", What::Design("FEFCO 0201", &[("L", "main_L/main_NX-2-4*d()"), ("B", "main_B/main_NY-2-4*d()"), ("H", "main_CH")]), &COUNT) },
        ],
    },
];

/// The sets as designs, to stand in the library with all others.
pub fn all(designs: &[Design]) -> Vec<Design> {
    SETS.iter()
        .filter_map(|s| {
            let main = designs.iter().find(|d| d.code == s.design)?;
            Some(Design { code: s.code.into(), title: s.title.into(), folder: "Sets".into(), note: s.note.into(), set: Some(s), ..main.clone() })
        })
        .collect()
}

impl Set {
    /// Gives the main box its sizes and puts everything else in.
    pub fn fill(&self, p: &mut Project, id: DrawingId) {
        for r in &mut p.params.rows {
            if r.group == "Main" {
                r.group = REST.into();
            }
        }
        let rows = &mut p.params.rows;
        for (i, (name, note, v)) in self.sizes.iter().enumerate() {
            rows.retain(|r| r.name != *name);
            rows.insert(i, Param { name: name.to_string(), group: "Main".into(), expr: v.to_string(), note: note.to_string(), ..Default::default() });
        }
        for (name, formula) in self.rest {
            p.params.set(name, formula);
        }
        let mut goods = Vec::new();
        for x in self.parts {
            let shape = match &x.what {
                What::Block(_) => Shape::Block { l: 100.0, b: 100.0, h: 100.0 },
                What::Can(_) => Shape::Can { d: 60.0, h: 80.0 },
                What::Design(code, sizes) => {
                    let Some(d) = crate::designs().iter().find(|d| d.code == *code) else { continue };
                    let (q, one) = open_design(d, board_for(d.board));
                    let Some((flat, model)) = p.take_in(q, one, x.name) else { continue };
                    for (name, formula) in *sizes {
                        p.table_mut(flat).set(name, formula);
                    }
                    Shape::Part(model)
                }
            };
            let mut g = Goods::new(x.name, shape);
            if let What::Block(c) | What::Can(c) = x.what {
                g.color = c;
            }
            (g.spot, g.gap, g.turn) = (x.spot, x.gap, x.turn);
            g.rules = x.rules.iter().map(|(v, f)| (*v, f.to_string())).collect();
            goods.push(g);
        }
        p.add_drawing(&format!("{}_3D", self.code), DrawingKind::Model3D(Model3D { goods, ..Model3D::new(id) }));
    }
}
