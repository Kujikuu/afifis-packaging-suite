use crate::expr::{thickness_functions, Expr, Scope, Values};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

/// One row of the Parameters table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub group: String,
    pub expr: String,
    #[serde(default)]
    pub min: String,
    #[serde(default)]
    pub max: String,
    #[serde(default)]
    pub note: String,
    /// Shown as a drop-down with Yes and No.
    #[serde(default)]
    pub yes_no: bool,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParamTable {
    pub rows: Vec<Param>,
}

/// Stands in front of a name of the main box in the formulas of another part: `main_L`.
pub const MAIN: &str = "main_";
/// The same for the numbers that somebody gave the board: `board_ECT`.
pub const BOARD: &str = "board_";

/// Result for one row: its value, or why there isn't one.
pub type RowResult = Result<f64, String>;

impl ParamTable {
    pub fn get(&self, name: &str) -> Option<&Param> {
        self.rows.iter().find(|p| p.name == name)
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Param> {
        self.rows.iter_mut().find(|p| p.name == name)
    }
    pub fn set(&mut self, name: &str, expr: &str) {
        if let Some(p) = self.get_mut(name) {
            p.expr = expr.into();
        }
    }
    /// Adds the row unless the name is taken. Says whether it was added.
    pub fn add(&mut self, p: Param) -> bool {
        let new = self.get(&p.name).is_none();
        if new {
            self.rows.push(p);
        }
        new
    }

    /// Works out every row. Rows may refer to each other in any order.
    pub fn evaluate(&self, thickness: f64) -> (Values, Vec<RowResult>) {
        self.evaluate_with(thickness, &Values::default())
    }

    /// The same with values from outside that the formulas can use: those of the main box behind
    /// [`MAIN`], and those of the board behind [`BOARD`].
    pub fn evaluate_with(&self, thickness: f64, outside: &Values) -> (Values, Vec<RowResult>) {
        let solver = Solver { table: self, thickness, outside, done: RefCell::default(), busy: RefCell::default() };
        let results: Vec<RowResult> = self.rows.iter().map(|p| solver.row(p)).collect();
        let mut values = Values { thickness, vars: outside.vars.clone(), ..Default::default() };
        for (p, r) in self.rows.iter().zip(&results) {
            if let Ok(v) = r {
                values.vars.insert(p.name.clone(), *v);
            }
        }
        (values, results)
    }
}

struct Solver<'a> {
    table: &'a ParamTable,
    thickness: f64,
    outside: &'a Values,
    done: RefCell<HashMap<String, RowResult>>,
    busy: RefCell<Vec<String>>,
}

impl Solver<'_> {
    fn row(&self, p: &Param) -> RowResult {
        if let Some(r) = self.done.borrow().get(&p.name) {
            return r.clone();
        }
        if self.busy.borrow().contains(&p.name) {
            return Err(format!("{} depends on itself", p.name));
        }
        self.busy.borrow_mut().push(p.name.clone());
        let r = self.work_out(p);
        self.busy.borrow_mut().pop();
        self.done.borrow_mut().insert(p.name.clone(), r.clone());
        r
    }
    fn work_out(&self, p: &Param) -> RowResult {
        let v = Expr::parse(&p.expr)?.eval(self)?;
        for (text, over) in [(&p.min, false), (&p.max, true)] {
            if text.trim().is_empty() {
                continue;
            }
            let limit = Expr::parse(text)?.eval(self)?;
            if over && v > limit + 1e-9 {
                return Err(format!("{} can be at most {}", p.name, crate::expr::show(limit, 2)));
            }
            if !over && v < limit - 1e-9 {
                return Err(format!("{} must be at least {}", p.name, crate::expr::show(limit, 2)));
            }
        }
        Ok(v)
    }
}

impl Scope for Solver<'_> {
    fn var(&self, name: &str) -> Result<f64, String> {
        if let Some(p) = self.table.get(name) {
            return self.row(p);
        }
        self.outside.vars.get(name).copied().ok_or_else(|| format!("{name} is not defined"))
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        thickness_functions(name, args, self.thickness)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(&str, &str)]) -> ParamTable {
        ParamTable { rows: rows.iter().map(|(n, e)| Param { name: n.to_string(), expr: e.to_string(), ..Default::default() }).collect() }
    }

    #[test]
    fn rows_can_come_in_any_order() {
        let (v, r) = table(&[("C", "A+B"), ("A", "B*2"), ("B", "10+d()")]).evaluate(0.5);
        assert!(r.iter().all(Result::is_ok));
        assert_eq!(v.vars["C"], 31.5);
    }

    #[test]
    fn a_part_can_follow_the_main_box() {
        let main = Values { vars: [("main_L".to_string(), 200.0)].into(), ..Default::default() };
        let (v, r) = table(&[("L", "main_L-2*d()"), ("B", "main_X")]).evaluate_with(3.0, &main);
        assert_eq!(v.vars["L"], 194.0);
        assert!(r[1].as_ref().unwrap_err().contains("not defined"));
    }

    #[test]
    fn loops_and_limits_are_reported() {
        let (_, r) = table(&[("A", "B"), ("B", "A")]).evaluate(0.5);
        assert!(r[0].as_ref().unwrap_err().contains("itself"));
        let mut t = table(&[("A", "50")]);
        t.rows[0].max = "40".into();
        assert!(t.evaluate(0.5).1[0].as_ref().unwrap_err().contains("at most 40"));
    }
}
