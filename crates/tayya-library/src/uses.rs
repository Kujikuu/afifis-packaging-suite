//! The library by what people pack, for designers who don't know the codes of the trade.

use crate::{designs, Design};

/// A group of designs that are used for the same thing.
pub struct Use {
    pub name: &'static str,
    /// Words that people would search for.
    pub words: &'static str,
    /// Starts of codes, the best known boxes first. A code can be in more than one group.
    codes: &'static [&'static str],
}

#[rustfmt::skip]
pub const USES: &[Use] = &[
    Use { name: "Products on a shelf", words: "medicine pharmacy cosmetics perfume cream soap tea electronics phone toy", codes: &[
        "A20.20.03.03", "A20.20.03.01", "A55.20.01.03", "A60.20.00.03", "A20.21", "A55.21", "A10.10.03.03", "A60.10", "A20.80", "F10.82", "F20.41", "F10.11", "A", "FC"] },
    Use { name: "Food and drinks", words: "burger pizza fries popcorn chips cereal rice sugar cake sweets chocolate restaurant takeaway juice milk cans bottles", codes: &[
        "F40", "FEFCO 0426", "CV 103", "CV 105", "CV 104", "A10.75", "A10.10.03.03", "D10.21.04.00", "CV 101", "BG 108", "FB", "BC", "E1", "E2", "E3", "E4", "A55.75", "A60.75", "A10.10", "D10", "D20"] },
    Use { name: "Shipping", words: "online shop delivery post moving storage courier", codes: &[
        "FEFCO 0427", "FEFCO 0201", "FEFCO 0711", "FEFCO 0215", "FEFCO 0713", "FEFCO 0429", "FEFCO 0421", "FEFCO 0409", "FEFCO 0300", "EN 107", "ST 101", "ST 106", "ST 105",
        "FEFCO 02", "FEFCO 07", "FEFCO 03", "FEFCO 04", "FEFCO 05", "FEFCO 06", "CR"] },
    Use { name: "Gifts and luxury", words: "wedding favor party jewellery watch perfume chocolate ribbon luxury", codes: &[
        "RB", "ST 104", "B20.02.00.55", "F70.01", "CV 102", "CV 106", "CV 107", "CV 108", "CV 109", "CV 11", "BG 105", "BG 104", "C10.40", "A82.82", "A82.40", "C30", "C20", "C10", "PR", "D20.40", "D20.50", "A82", "A20.40"] },
    Use { name: "Trays and flat boxes", words: "shoes shirt clothes sweets pastry fruit vegetables crate drawer", codes: &[
        "B20.02.00.55", "B15.06.00.55", "B20.02.00.00", "B10.02.00.00", "B40.20.00.00", "F20.60", "TR", "B", "D10", "D20", "FEFCO 042", "FEFCO 043", "FEFCO 045", "FEFCO 077", "FEFCO 0759"] },
    Use { name: "Display stands", words: "shop counter shelf floor pallet exhibition leaflet poster", codes: &["DS 101", "DS 110", "ST 103", "DS 203", "ST 102", "DS 180", "DS 1", "DS 2", "DS", "F50.01"] },
    Use { name: "Bags", words: "shopping carrier paper bag", codes: &["BG 101", "BG 104", "BG 105", "BG 108", "BG"] },
    Use { name: "Envelopes, folders and cards", words: "letter post office paper invitation greeting leaflet brochure disc", codes: &["EN 102", "FD 101", "EN", "FD", "F60"] },
    Use { name: "Cards, tags and bands", words: "header blister label tag hang hook band sleeve cup jewellery socks", codes: &["CT", "SL", "DS 32", "DS 33", "F80.5"] },
    Use { name: "Dividers and inserts", words: "bottles glass cups protection inside partition padding", codes: &["IN", "F80", "FEFCO 09"] },
];

impl Use {
    /// Its designs, the best known first.
    pub fn designs(&self) -> Vec<&'static Design> {
        let mut out: Vec<&'static Design> = Vec::new();
        for c in self.codes {
            let mut more: Vec<_> = designs().iter().filter(|d| d.code.starts_with(c) && !out.iter().any(|o| std::ptr::eq(*o, *d))).collect();
            // The plain boxes have the low numbers, and special ones follow.
            more.sort_by_key(|d| &d.code);
            out.extend(more);
        }
        out
    }
    /// Whether the design is one of those that the group is really for.
    pub fn is_for(&self, d: &Design) -> bool {
        self.codes.iter().any(|c| d.code.starts_with(c))
    }
}

/// What people call the best known boxes. The rest go by how they are built.
#[rustfmt::skip]
const EVERYDAY: &[(&str, &str)] = &[
    ("A20.20.03.03", "Box with two tuck lids"),
    ("A20.20.03.01", "Box with two tuck lids, opposite ways"),
    ("A55.20.01.03", "Box with a stronger bottom"),
    ("A60.20.00.03", "Box with a quick bottom"),
    ("A10.10.03.03", "Glued box, for machine filling"),
    ("A10.75.03.03", "Box with a carry handle"),
    ("A20.80.03.03", "Box with sunken ends"),
    ("A20.21.03.03", "Box that hangs on a hook"),
    ("A55.21.01.03", "Hanging box with a stronger bottom"),
    ("B20.02.00.55", "Flat box with a lid"),
    ("B15.06.00.55", "Light flat box with a lid"),
    ("B20.02.00.00", "Tray without glue"),
    ("B10.02.00.00", "Strong tray without glue"),
    ("B40.20.00.00", "Glued tray"),
    ("C10.40.60.20", "Six-sided box"),
    ("D10.21.04.00", "Food tray, folded corners"),
    ("F20.41.00.00", "Pack with a hinged lid"),
    ("F10.82.00.00", "Box with a separate lid"),
    ("F70.01.00.00", "Pillow box"),
    ("FEFCO 0201", "Shipping carton"),
    ("FEFCO 0427", "Mailer box for online shops"),
    ("FEFCO 0426", "Pizza box"),
    ("FEFCO 0711", "Shipping carton with a quick bottom"),
    ("FEFCO 0300", "Carton with a separate lid"),
    ("FEFCO 0215", "Carton with a tuck lid"),
    ("FEFCO 0759", "Carton with a deep lid"),
    ("RB 101", "Rigid box with a low lid"),
    ("RB 102", "Rigid box with a full lid"),
    ("FB 101", "Popcorn box"),
    ("FB 103", "Fries box"),
    ("FB 105", "Noodle box"),
    ("FB 202", "Box for a slice of pizza or cake"),
    ("FB 210", "Sandwich box"),
    ("FB 220", "Taco holder"),
    ("FB 302", "Cupcake box"),
    ("BC 111", "Bottle basket"),
    ("BC 131", "Cup carrier for four"),
    ("BC 140", "Gift box for one bottle"),
    ("FC 170", "Milk carton"),
    ("TR 151", "Mailer box with a window"),
    ("TR 300", "Matchbox, drawer box"),
    ("CR 101", "Online shop box with a tear strip"),
    ("CR 300", "Moving box"),
    ("CR 310", "Wardrobe box"),
    ("CR 330", "Archive box"),
    ("CR 340", "Magazine file"),
    ("CT 101", "Card on top of a bag"),
    ("CT 102", "Blister card"),
    ("EN 119", "Seed packet"),
    ("FD 101", "A4 presentation folder"),
    ("FD 150", "Desk calendar"),
    ("PR 460", "Popcorn cup"),
    ("IN 102", "Insert for vials"),
    ("IN 201", "Bottle neck holder"),
];

impl Design {
    /// The name that a person who is new to the trade would understand.
    pub fn everyday(&self) -> &str {
        EVERYDAY.iter().find(|e| e.0 == self.code).map_or(&self.title, |e| e.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_has_a_use() {
        for d in designs() {
            assert!(USES.iter().any(|u| u.is_for(d)), "{} {}", d.code, d.title);
        }
        for u in USES {
            for c in u.codes {
                assert!(designs().iter().any(|d| d.code.starts_with(c)), "{c}");
            }
        }
        for (c, _) in EVERYDAY {
            assert!(designs().iter().any(|d| d.code == *c), "{c}");
        }
    }
}
