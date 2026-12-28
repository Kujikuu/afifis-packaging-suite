//! Works out the cost table. Its rows are formulas, so a print shop can change everything.

use std::cell::RefCell;
use std::collections::HashMap;
use tayya_model::expr::{Expr, Scope, Values};
use tayya_model::CostRow;

/// What the job itself says, for the functions that a formula can call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CostInput {
    /// Boxes to make.
    pub run: f64,
    /// Boxes on one sheet.
    pub ups: f64,
    /// Square metres of one sheet.
    pub sheet_area: f64,
    /// Grams per square metre.
    pub gsm: f64,
    /// Board price for one kilogram.
    pub price: f64,
    /// Millimetres for one box.
    pub cut_len: f64,
    pub crease_len: f64,
    /// Square metres of board in one box.
    pub blank_area: f64,
}

/// The functions with a line on each, for the help window.
pub const COST_FUNCTIONS: &[(&str, &str)] = &[
    ("RUN()", "Boxes to make"),
    ("UPS()", "Boxes on one sheet"),
    ("SHEETAREA()", "Area of one sheet in m²"),
    ("GSM()", "Board weight in g/m²"),
    ("PRICE()", "Board price for one kilogram"),
    ("CUTLEN()", "Cutting rule in one box, in mm"),
    ("CREASELEN()", "Creasing rule in one box, in mm"),
    ("BLANKAREA()", "Board in one box, in m²"),
];

impl CostInput {
    fn value(&self, name: &str) -> Option<f64> {
        Some(match name {
            "RUN" => self.run,
            "UPS" => self.ups,
            "SHEETAREA" => self.sheet_area,
            "GSM" => self.gsm,
            "PRICE" => self.price,
            "CUTLEN" => self.cut_len,
            "CREASELEN" => self.crease_len,
            "BLANKAREA" => self.blank_area,
            _ => return None,
        })
    }
}

/// Values of all rows. Rows may use each other in any order, the project's parameters and
/// the functions above. A row's own name wins over a parameter with the same name.
pub fn cost(rows: &[CostRow], input: &CostInput, params: &Values) -> Vec<Result<f64, String>> {
    let solver = Solver { rows, input, params, done: RefCell::default(), busy: RefCell::default() };
    (0..rows.len()).map(|i| solver.row(i)).collect()
}

struct Solver<'a> {
    rows: &'a [CostRow],
    input: &'a CostInput,
    params: &'a Values,
    done: RefCell<HashMap<usize, Result<f64, String>>>,
    /// Rows being worked out right now. Meeting one of them again means a loop.
    busy: RefCell<Vec<usize>>,
}

impl Solver<'_> {
    fn row(&self, i: usize) -> Result<f64, String> {
        if let Some(r) = self.done.borrow().get(&i) {
            return r.clone();
        }
        if self.busy.borrow().contains(&i) {
            return Err(format!("{} depends on itself", self.rows[i].name));
        }
        self.busy.borrow_mut().push(i);
        let r = Expr::parse(&self.rows[i].expr).and_then(|e| e.eval(self));
        let r = r.and_then(|v| if v.is_finite() { Ok(v) } else { Err("the result is not a number".into()) });
        self.busy.borrow_mut().pop();
        self.done.borrow_mut().insert(i, r.clone());
        r
    }
}

impl Scope for Solver<'_> {
    fn var(&self, name: &str) -> Result<f64, String> {
        match self.rows.iter().position(|r| r.name == name) {
            Some(i) => self.row(i),
            None => self.params.var(name),
        }
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        let own = if args.is_empty() { self.input.value(name) } else { None };
        own.or_else(|| self.params.call(name, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, expr: &str) -> CostRow {
        CostRow { name: name.into(), expr: expr.into(), note: String::new(), unit: String::new(), input: false }
    }

    #[test]
    fn the_starting_model_gives_the_numbers_worked_out_by_hand() {
        let rows = tayya_library::cost_model();
        let input = CostInput { run: 10_000.0, ups: 15.0, sheet_area: 0.7, gsm: 300.0, price: 1.25, cut_len: 1800.0, crease_len: 1200.0, blank_area: 0.035 };
        let values = cost(&rows, &input, &Values::default());
        let get = |n: &str| values[rows.iter().position(|r| r.name == n).unwrap()].clone().unwrap();
        let near = |n: &str, want: f64| assert!((get(n) - want).abs() < 1e-6, "{n} is {} and not {want}", get(n));
        // 10000 / 15 = 666.7, so 667 sheets and 150 for setting up.
        near("Sheets", 817.0);
        // 0.7 m² of 300 g board weighs 210 g and costs 0.2625.
        near("SheetWeight", 0.21);
        near("BoardCost", 214.4625);
        // 4 x 18 + 60 + 0.817 x 35
        near("PrintCost", 160.595);
        near("VarnishCost", 0.0);
        // 3 m of rule in a box, 15 boxes, 9 for each metre
        near("DieCost", 405.0);
        near("CutCost", 45.0 + 0.817 * 28.0);
        near("GlueCost", 120.0);
        near("Total", 214.4625 + 160.595 + 405.0 + 67.876 + 120.0);
        near("CostPerBox", 0.09679335);
        near("PricePerBox", 0.09679335 * 1.25);
    }

    #[test]
    fn rows_come_in_any_order_and_read_parameters() {
        let mut p = Values { thickness: 0.5, ..Default::default() };
        p.vars.insert("L".into(), 120.0);
        p.vars.insert("Rate".into(), 1.0);
        let v = cost(&[row("Sum", "Glue+BLANKAREA()"), row("Glue", "L*Rate*d()"), row("Rate", "3")], &CostInput { blank_area: 0.5, ..Default::default() }, &p);
        assert_eq!(v, vec![Ok(180.5), Ok(180.0), Ok(3.0)]);
    }

    #[test]
    fn mistakes_stay_in_the_rows_they_touch() {
        let v = cost(&[row("A", "B+1"), row("B", "A"), row("C", "1/UPS()"), row("D", "Nothing*2"), row("E", "7")], &CostInput::default(), &Values::default());
        assert!(v[0].as_ref().unwrap_err().contains("itself"));
        assert!(v[1].is_err());
        assert_eq!(v[2], Err("division by zero".into()));
        assert_eq!(v[3], Err("Nothing is not defined".into()));
        assert_eq!(v[4], Ok(7.0));
    }
}
