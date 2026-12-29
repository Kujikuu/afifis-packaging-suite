use tayya_model::{BridgeRule, CostRow, Dieboard, Machine, Material, Roll, Sheet};

pub fn materials() -> Vec<Material> {
    let m = |base: &str, name: &str, kind: &str, t: f64, gsm: f64, front: [u8; 3], back: [u8; 3], price: f64| Material {
        base: base.into(),
        name: name.into(),
        kind: kind.into(),
        thickness: t,
        real_thickness: t,
        grammage: gsm,
        grain_deg: if base.starts_with("Corr") { 90.0 } else { 0.0 },
        front,
        back,
        price_per_kg: price,
        extra: vec![],
    };
    let (fc, co, gb, ot) = ("Folding Carton Cardboard", "Corrugated Board", "Grey Board", "Other");
    let (white, cream, grey, kraft) = ([250, 250, 248], [238, 234, 226], [205, 203, 198], [198, 158, 112]);
    let kraft_in = [206, 170, 126];
    vec![
        m(fc, "GC1 250", "Folding boxboard, white back", 0.40, 250.0, white, [244, 242, 236], 1.25),
        m(fc, "GC1 300", "Folding boxboard, white back", 0.50, 300.0, white, [244, 242, 236], 1.25),
        m(fc, "GC1 350", "Folding boxboard, white back", 0.58, 350.0, white, [244, 242, 236], 1.25),
        m(fc, "GC2 300", "Folding boxboard, cream back", 0.52, 300.0, white, cream, 1.15),
        m(fc, "GC2 350", "Folding boxboard, cream back", 0.60, 350.0, white, cream, 1.15),
        m(fc, "GD2 300", "Duplex, grey back", 0.40, 300.0, white, grey, 0.85),
        m(fc, "GD2 350", "Duplex, grey back", 0.47, 350.0, white, grey, 0.85),
        m(fc, "GD2 450", "Duplex, grey back", 0.62, 450.0, white, grey, 0.85),
        m(fc, "SBS 300", "Solid bleached board", 0.40, 300.0, white, white, 1.55),
        m(fc, "Kraft 300", "Unbleached kraft board", 0.45, 300.0, kraft, kraft_in, 1.20),
        m(co, "F flute", "Microflute, 0.8 mm", 0.8, 380.0, kraft, kraft_in, 0.80),
        m(co, "E flute", "1.6 mm single wall", 1.6, 420.0, kraft, kraft_in, 0.75),
        m(co, "E flute white", "1.6 mm single wall, white top", 1.6, 430.0, white, kraft_in, 0.85),
        m(co, "B flute", "3 mm single wall", 3.0, 470.0, kraft, kraft_in, 0.72),
        m(co, "C flute", "4 mm single wall", 4.0, 500.0, kraft, kraft_in, 0.72),
        m(co, "EB flute", "4.5 mm double wall", 4.5, 740.0, kraft, kraft_in, 0.74),
        m(co, "BC flute", "7 mm double wall", 7.0, 850.0, kraft, kraft_in, 0.74),
        m(gb, "Grey board 1.5", "Rigid box board", 1.5, 930.0, grey, grey, 0.65),
        m(gb, "Grey board 2.0", "Rigid box board", 2.0, 1240.0, grey, grey, 0.65),
        m(ot, "PP 0.5", "Clear polypropylene", 0.5, 455.0, [228, 238, 244], [228, 238, 244], 2.40),
        m(ot, "Foam board 5", "Display foam board", 5.0, 650.0, white, white, 4.10),
    ]
}

pub fn sheets() -> Vec<Sheet> {
    let s = |name: &str, w: f64, h: f64, m: [f64; 4]| Sheet { name: name.into(), w, h, margins: m, roll: None };
    // Bottom margin is the gripper edge.
    let g = [12.0, 8.0, 8.0, 8.0];
    let c = [15.0, 10.0, 10.0, 10.0];
    vec![
        s("350 x 500", 500.0, 350.0, g),
        s("500 x 700", 700.0, 500.0, g),
        s("520 x 740", 740.0, 520.0, g),
        s("640 x 900", 900.0, 640.0, g),
        s("700 x 1000", 1000.0, 700.0, g),
        s("720 x 1020", 1020.0, 720.0, g),
        s("750 x 1050", 1050.0, 750.0, g),
        s("1000 x 1400", 1400.0, 1000.0, c),
        s("1200 x 1600", 1600.0, 1200.0, c),
        s("1400 x 2000", 2000.0, 1400.0, c),
        s("A3", 420.0, 297.0, [5.0; 4]),
        s("A2", 594.0, 420.0, [5.0; 4]),
        s("A1", 841.0, 594.0, g),
        s("B2", 707.0, 500.0, g),
        s("B1", 1000.0, 707.0, g),
        s("B0", 1414.0, 1000.0, c),
    ]
}

/// Boards for flatbed printers and cutting tables. They are only offered for boxes that fit on no other sheet.
pub fn big_sheets() -> Vec<Sheet> {
    let s = |name: &str, w: f64, h: f64| Sheet { name: name.into(), w, h, margins: [10.0; 4], roll: None };
    vec![s("1600 x 3200", 3200.0, 1600.0), s("2050 x 3050", 3050.0, 2050.0)]
}

/// Usual limits of presses and die cutters, by the sheet they are made for. Everyone changes them to
/// those of their own machine.
pub fn machines() -> Vec<Machine> {
    let m = |name: &str, most: [f64; 2], least: [f64; 2]| Machine { name: name.into(), most, least };
    vec![
        m("Press 370 x 520", [520.0, 370.0], [148.0, 105.0]),
        m("Press 530 x 740", [740.0, 530.0], [297.0, 210.0]),
        m("Press 720 x 1020", [1020.0, 720.0], [480.0, 340.0]),
        m("Press 1060 x 1450", [1450.0, 1060.0], [650.0, 500.0]),
        m("Die cutter 750 x 1050", [1050.0, 750.0], [400.0, 350.0]),
        m("Die cutter 1060 x 1450", [1450.0, 1060.0], [650.0, 500.0]),
    ]
}

/// A roll to start from.
pub fn roll() -> Sheet {
    Sheet::from_roll("Roll 1000", Roll { width: 1000.0, shortest: 400.0, longest: 1050.0, lanes: 1 }, [12.0, 8.0, 8.0, 8.0])
}

pub fn dieboard_defaults(source: u32) -> Dieboard {
    let r = |up_to, count| BridgeRule { up_to, count };
    Dieboard {
        source,
        board: Sheet { name: "Flat die 1050 x 750".into(), w: 1100.0, h: 780.0, margins: [40.0, 40.0, 40.0, 40.0], roll: None },
        bridge_width: 6.0,
        bridge_rules: vec![r(25.0, 0), r(80.0, 1), r(180.0, 2), r(320.0, 3), r(500.0, 4), r(1e9, 5)],
        extra_bridges: vec![],
        no_bridges: vec![],
        nicks: vec![],
        stripping_knives: true,
        rubber: true,
        rubber_width: 7.0,
        chase_holes: true,
        center_line: true,
        rotary: None,
        auto_nicks: None,
        no_nicks: vec![],
    }
}

/// Starting cost model. Every number that depends on a print shop is an input to change.
pub fn cost_model() -> Vec<CostRow> {
    let r = |name: &str, expr: &str, unit: &str, note: &str, input: bool| CostRow {
        name: name.into(),
        expr: expr.into(),
        unit: unit.into(),
        note: note.into(),
        input,
    };
    let i = |n, e, u, t| r(n, e, u, t, true);
    let f = |n, e, u, t| r(n, e, u, t, false);
    vec![
        i("Quantity", "RUN()", "boxes", "Number of boxes"),
        f("UpsPerSheet", "max(1,UPS())", "", "Boxes on one sheet"),
        i("SetupSheets", "150", "sheets", "Extra sheets for setting up"),
        f("Sheets", "ceil(Quantity/UpsPerSheet)+SetupSheets", "sheets", "Sheets to buy"),
        f("SheetWeight", "SHEETAREA()*GSM()/1000", "kg", "Weight of one sheet"),
        i("BoardPrice", "PRICE()", "per kg", "Board price for one kilogram"),
        f("BoardCost", "Sheets*SheetWeight*BoardPrice", "", "Board cost"),
        i("Colors", "4", "", "Number of colours"),
        i("PlatePrice", "18", "", "Price of one printing plate"),
        i("PrintSetup", "60", "", "Setting up the press"),
        i("PrintRate", "35", "per 1000", "Printing 1000 sheets"),
        f("PrintCost", "Colors*PlatePrice+PrintSetup+Sheets/1000*PrintRate", "", "Printing cost"),
        i("Varnish", "No", "", "Varnish the whole sheet"),
        i("VarnishRate", "25", "per 1000", "Varnishing 1000 sheets"),
        f("VarnishCost", "if(Varnish,Sheets/1000*VarnishRate,0)", "", "Varnishing cost"),
        i("RulePrice", "9", "per m", "One metre of rule, bent and fitted"),
        f("DieCost", "(CUTLEN()+CREASELEN())/1000*UpsPerSheet*RulePrice", "", "Cutting die cost"),
        i("CutSetup", "45", "", "Setting up the die cutter"),
        i("CutRate", "28", "per 1000", "Cutting 1000 sheets"),
        f("CutCost", "CutSetup+Sheets/1000*CutRate", "", "Die cutting cost"),
        i("GlueRate", "12", "per 1000", "Folding and gluing 1000 boxes"),
        f("GlueCost", "Quantity/1000*GlueRate", "", "Folding and gluing cost"),
        f("Total", "BoardCost+PrintCost+VarnishCost+DieCost+CutCost+GlueCost", "", "Total production cost"),
        f("CostPerBox", "Total/max(1,Quantity)", "", "Cost of one box"),
        i("Margin", "25", "%", "Profit margin"),
        f("PricePerBox", "CostPerBox*(1+Margin/100)", "", "Selling price of one box"),
    ]
}
