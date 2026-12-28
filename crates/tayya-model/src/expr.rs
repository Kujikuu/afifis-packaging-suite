//! Expressions such as `B - d()` or `if(UL, 0.5, 0)`, as typed in the Parameters table.

use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

/// What an expression can look up while it is being worked out.
pub trait Scope {
    fn var(&self, name: &str) -> Result<f64, String>;
    /// Functions beyond the built-in maths ones, for example `d()`.
    fn call(&self, name: &str, args: &[f64]) -> Option<f64>;
}

/// Plain table of values plus the board thickness. Enough for most uses.
#[derive(Clone, Debug, Default)]
pub struct Values {
    pub vars: HashMap<String, f64>,
    pub thickness: f64,
}

impl Scope for Values {
    fn var(&self, name: &str) -> Result<f64, String> {
        self.vars.get(name).copied().ok_or_else(|| format!("{name} is not defined"))
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        thickness_functions(name, args, self.thickness)
    }
}

/// `d()` is the board thickness.
pub fn thickness_functions(name: &str, args: &[f64], d: f64) -> Option<f64> {
    (name == "d" && args.is_empty()).then_some(d)
}

impl Expr {
    pub fn parse(text: &str) -> Result<Expr, String> {
        let tokens = tokenize(text)?;
        let mut p = Parser { tokens, at: 0 };
        let e = p.or()?;
        match p.peek() {
            Tok::End => Ok(e),
            t => Err(format!("unexpected {t}")),
        }
    }
    pub fn eval(&self, s: &dyn Scope) -> Result<f64, String> {
        Ok(match self {
            Expr::Num(v) => *v,
            Expr::Var(n) => match n.as_str() {
                "pi" => std::f64::consts::PI,
                "Yes" | "True" => 1.0,
                "No" | "False" => 0.0,
                _ => s.var(n)?,
            },
            Expr::Neg(e) => -e.eval(s)?,
            Expr::Not(e) => truth(e.eval(s)? == 0.0),
            Expr::Bin(op, a, b) => {
                let x = a.eval(s)?;
                // Short circuit, so `n > 0 && a / n > 2` is safe.
                match op {
                    '&' if x == 0.0 => return Ok(0.0),
                    '|' if x != 0.0 => return Ok(1.0),
                    _ => {}
                }
                let y = b.eval(s)?;
                match op {
                    '+' => x + y,
                    '-' => x - y,
                    '*' => x * y,
                    '/' if y == 0.0 => return Err("division by zero".into()),
                    '/' => x / y,
                    '%' => x.rem_euclid(y),
                    '^' => x.powf(y),
                    '<' => truth(x < y),
                    '>' => truth(x > y),
                    'l' => truth(x <= y + 1e-9),
                    'g' => truth(x >= y - 1e-9),
                    '=' => truth((x - y).abs() < 1e-9),
                    '!' => truth((x - y).abs() >= 1e-9),
                    '&' | '|' => truth(y != 0.0),
                    _ => unreachable!("operator {op}"),
                }
            }
            Expr::Call(name, args) => return call(name, args, s),
        })
    }
    /// Names of everything the expression reads.
    pub fn vars(&self, out: &mut Vec<String>) {
        match self {
            Expr::Num(_) => {}
            Expr::Var(n) => out.push(n.clone()),
            Expr::Neg(e) | Expr::Not(e) => e.vars(out),
            Expr::Bin(_, a, b) => {
                a.vars(out);
                b.vars(out);
            }
            Expr::Call(_, a) => a.iter().for_each(|e| e.vars(out)),
        }
    }
}

/// Parses and works out an expression in one go.
pub fn eval(text: &str, s: &dyn Scope) -> Result<f64, String> {
    Expr::parse(text)?.eval(s)
}

fn truth(b: bool) -> f64 {
    f64::from(u8::from(b))
}

/// Built-in functions, with a line on each for the help window.
pub const FUNCTIONS: &[(&str, &str)] = &[
    ("d()", "Material thickness"),
    ("if(test, a, b)", "a when the test is true, otherwise b"),
    ("switch(x, v1, r1, ..., other)", "The result that goes with the first matching value"),
    ("min(a, b, ...)", "Smallest value"),
    ("max(a, b, ...)", "Largest value"),
    ("abs(x)", "Value without its sign"),
    ("sqrt(x)", "Square root"),
    ("round(x, step)", "Nearest whole number, or nearest step"),
    ("floor(x)", "Whole number below"),
    ("ceil(x)", "Whole number above"),
    ("sin(a), cos(a), tan(a)", "Angle in degrees"),
    ("asin(x), acos(x), atan(x)", "Result in degrees"),
    ("atan2(y, x)", "Direction in degrees"),
    ("ln(x), log(x), exp(x)", "Logarithms and exponent"),
    ("inch(x)", "x inches as millimetres"),
];

fn call(name: &str, args: &[Expr], s: &dyn Scope) -> Result<f64, String> {
    let n = args.len();
    // These only work out the branch that is needed.
    if name == "if" {
        if n != 3 {
            return Err("if needs a test and two results".into());
        }
        return if args[0].eval(s)? != 0.0 { args[1].eval(s) } else { args[2].eval(s) };
    }
    if name == "switch" {
        if n < 2 || n % 2 != 0 {
            return Err("switch needs a value, pairs, and a final result".into());
        }
        let x = args[0].eval(s)?;
        for k in (1..n - 1).step_by(2) {
            if (args[k].eval(s)? - x).abs() < 1e-9 {
                return args[k + 1].eval(s);
            }
        }
        return args[n - 1].eval(s);
    }
    let v = args.iter().map(|a| a.eval(s)).collect::<Result<Vec<_>, _>>()?;
    if let Some(r) = s.call(name, &v) {
        return Ok(r);
    }
    let r = match (name, n) {
        ("min", 1..) => v.iter().copied().fold(f64::INFINITY, f64::min),
        ("max", 1..) => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ("abs", 1) => v[0].abs(),
        ("sqrt", 1) if v[0] >= 0.0 => v[0].sqrt(),
        ("round", 1) => v[0].round(),
        ("round", 2) if v[1] != 0.0 => (v[0] / v[1]).round() * v[1],
        ("floor", 1) => (v[0] + 1e-9).floor(),
        ("ceil", 1) => (v[0] - 1e-9).ceil(),
        ("sin", 1) => v[0].to_radians().sin(),
        ("cos", 1) => v[0].to_radians().cos(),
        ("tan", 1) => v[0].to_radians().tan(),
        ("asin", 1) if v[0].abs() <= 1.0 => v[0].asin().to_degrees(),
        ("acos", 1) if v[0].abs() <= 1.0 => v[0].acos().to_degrees(),
        ("atan", 1) => v[0].atan().to_degrees(),
        ("atan2", 2) => v[0].atan2(v[1]).to_degrees(),
        ("ln", 1) if v[0] > 0.0 => v[0].ln(),
        ("log", 1) if v[0] > 0.0 => v[0].log10(),
        ("exp", 1) => v[0].exp(),
        ("inch", 1) => v[0] * 25.4,
        ("mm", 1) => v[0],
        _ => return Err(format!("{name}() can't be worked out here")),
    };
    Ok(r)
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
    End,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Num(v) => write!(f, "{v}"),
            Tok::Name(n) => write!(f, "{n}"),
            Tok::Op(c) => write!(f, "{c}"),
            Tok::End => write!(f, "end of expression"),
        }
    }
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied().unwrap_or(' ');
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && next.is_ascii_digit()) {
            let s = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            let t: String = c[s..i].iter().collect();
            out.push(Tok::Num(t.parse().map_err(|_| format!("{t} is not a number"))?));
        } else if ch.is_alphabetic() || ch == '_' || ch == '#' {
            let s = i;
            i += 1;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.') {
                i += 1;
            }
            out.push(Tok::Name(c[s..i].iter().collect()));
        } else {
            let two = match (ch, next) {
                ('<', '=') => Some('l'),
                ('>', '=') => Some('g'),
                ('=', '=') => Some('='),
                ('!', '=') | ('<', '>') => Some('!'),
                ('&', '&') => Some('&'),
                ('|', '|') => Some('|'),
                _ => None,
            };
            if let Some(op) = two {
                out.push(Tok::Op(op));
                i += 2;
            } else {
                // A lone `!` means "not", which is written as `~` inside this parser.
                let op = match ch {
                    '!' => '~',
                    '=' => '=',
                    c if "+-*/%^<>(),".contains(c) => c,
                    _ => return Err(format!("unexpected {ch}")),
                };
                out.push(Tok::Op(op));
                i += 1;
            }
        }
    }
    out.push(Tok::End);
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.at]
    }
    fn take(&mut self, ops: &str) -> Option<char> {
        if let Tok::Op(c) = *self.peek() {
            if ops.contains(c) {
                self.at += 1;
                return Some(c);
            }
        }
        None
    }
    fn left(&mut self, ops: &str, next: fn(&mut Self) -> Result<Expr, String>) -> Result<Expr, String> {
        let mut e = next(self)?;
        while let Some(op) = self.take(ops) {
            e = Expr::Bin(op, Box::new(e), Box::new(next(self)?));
        }
        Ok(e)
    }
    fn or(&mut self) -> Result<Expr, String> {
        self.left("|", Self::and)
    }
    fn and(&mut self) -> Result<Expr, String> {
        self.left("&", Self::compare)
    }
    fn compare(&mut self) -> Result<Expr, String> {
        self.left("<>lg=!", Self::sum)
    }
    fn sum(&mut self) -> Result<Expr, String> {
        self.left("+-", Self::product)
    }
    fn product(&mut self) -> Result<Expr, String> {
        self.left("*/%", Self::unary)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        match self.take("-+~") {
            Some('-') => Ok(Expr::Neg(Box::new(self.unary()?))),
            Some('~') => Ok(Expr::Not(Box::new(self.unary()?))),
            Some(_) => self.unary(),
            None => self.power(),
        }
    }
    fn power(&mut self) -> Result<Expr, String> {
        let base = self.atom()?;
        if self.take("^").is_some() {
            return Ok(Expr::Bin('^', Box::new(base), Box::new(self.unary()?)));
        }
        Ok(base)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let t = self.peek().clone();
        self.at += 1;
        match t {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Name(n) => {
                if self.take("(").is_none() {
                    return Ok(Expr::Var(n));
                }
                let mut args = Vec::new();
                if self.take(")").is_none() {
                    loop {
                        args.push(self.or()?);
                        match self.take(",)") {
                            Some(')') => break,
                            Some(_) => {}
                            None => return Err("a ) is missing".into()),
                        }
                    }
                }
                Ok(Expr::Call(n, args))
            }
            Tok::Op('(') => {
                let e = self.or()?;
                self.take(")").ok_or("a ) is missing")?;
                Ok(e)
            }
            t => {
                self.at -= 1;
                Err(format!("unexpected {t}"))
            }
        }
    }
}

/// A number the way the program shows it: no trailing zeros, always Western digits.
pub fn show(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        let t = s.trim_end_matches('0').trim_end_matches('.');
        if t == "-0" {
            "0".into()
        } else {
            t.into()
        }
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: &str) -> Result<f64, String> {
        let mut v = Values { thickness: 0.5, ..Default::default() };
        v.vars.insert("A".into(), 80.0);
        v.vars.insert("B".into(), 40.0);
        eval(t, &v)
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(ev("2+3*4").unwrap(), 14.0);
        assert_eq!(ev("-2^2").unwrap(), -4.0);
        assert_eq!(ev("(A-B)/2 - d()").unwrap(), 19.5);
        assert_eq!(ev("10-3-2").unwrap(), 5.0);
        assert_eq!(ev("7%4").unwrap(), 3.0);
    }

    #[test]
    fn logic_and_choices() {
        assert_eq!(ev("if(A > B && B >= 40, 1, 2)").unwrap(), 1.0);
        assert_eq!(ev("switch(B, 10, 1, 40, 7, 9)").unwrap(), 7.0);
        assert_eq!(ev("!(A = B)").unwrap(), 1.0);
        assert_eq!(ev("if(Yes, 3, 1/0)").unwrap(), 3.0);
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(ev("A+").unwrap_err().contains("end of expression"));
        assert!(ev("QQ+1").unwrap_err().contains("QQ"));
        assert!(ev("1/0").unwrap_err().contains("zero"));
        assert!(ev("(1+2").is_err());
        assert!(ev("max()").is_err());
    }

    #[test]
    fn numbers_are_shown_short() {
        assert_eq!(show(12.5000, 3), "12.5");
        assert_eq!(show(100.0, 2), "100");
        assert_eq!(show(-0.0001, 2), "0");
    }
}
