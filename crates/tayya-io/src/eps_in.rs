//! EPS import and old Illustrator files. These are small programs in the PostScript language, so
//! this is a small PostScript machine that only remembers the lines that get drawn.

use crate::guess::Look;
use crate::pdf_file::{find, Lexer};
use crate::pdf_in::cmyk;
use crate::sink::Sink;
use crate::Imported;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tayya_geom::{pt, Curve, Xf, P2};

const MAX_STEPS: usize = 40_000_000;
const MAX_DEPTH: usize = 200;
const PT: f64 = 25.4 / 72.0;

type List = Rc<RefCell<Vec<Val>>>;
type Table = Rc<RefCell<HashMap<String, Val>>>;

#[derive(Clone, Debug)]
enum Val {
    Num(f64),
    Bool(bool),
    /// `/name`: just a name.
    Name(Rc<str>),
    /// `name`: something to do.
    Do(Rc<str>),
    Text(Rc<RefCell<Vec<u8>>>),
    List(List),
    /// `{ ... }`: steps for later.
    Proc(List),
    Dict(Table),
    /// The file that is being read, with the name of the unpacking laid over it.
    File(Rc<str>),
    Mark,
    Null,
}

/// Why a program stops where it is.
#[derive(Debug, PartialEq)]
enum Halt {
    /// Leaves a loop.
    Exit,
    /// An error or `stop`: goes on after the nearest `stopped`.
    Stop,
    /// The end.
    Quit,
}
type Done = Result<(), Halt>;

#[derive(Clone)]
struct State {
    m: Xf,
    look: Look,
    /// Name of the ink that `setcolor` will use.
    ink: Option<String>,
    path: Vec<Curve>,
    at: Option<P2>,
    start: P2,
}

struct Machine<'a> {
    x: Lexer<'a>,
    stack: Vec<Val>,
    dicts: Vec<Table>,
    g: State,
    saved: Vec<State>,
    sink: Sink,
    steps: usize,
    depth: usize,
    base: Xf,
    /// Layers of old Illustrator files.
    layers: Vec<String>,
    illustrator: bool,
    /// The packed data that was opened last has been read to its end.
    drained: bool,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let data = program(data);
    if !data[..data.len().min(1024)].windows(2).any(|w| w == b"%!") {
        return Err("This isn't a readable EPS or Illustrator file".into());
    }
    let k = scale.unwrap_or(PT);
    let head = &data[..data.len().min(20_000)];
    if find(head, b"Adobe Illustrator").is_some() {
        // The first part of these files teaches the printer Illustrator's own words. They are known here.
        let words = [b"%%EndPageSetup".as_slice(), b"%%EndSetup", b"%%EndProlog"];
        let start = words.iter().find_map(|w| find(data, w).map(|i| i + w.len())).unwrap_or(0);
        if let Ok(r) = run(&data[start..], k, true) {
            return Ok(r);
        }
    }
    if find(head, b"(eps2write)").is_some() {
        return Err("This EPS was made by Ghostscript in a form that can't be read here. Save the drawing as PDF or SVG and import that.".into());
    }
    run(data, k, false).map_err(|e| format!("{e}. If the drawing does show in other programs, save it as PDF or SVG there and import that."))
}

/// Some EPS files have a preview picture for screens around the program.
fn program(data: &[u8]) -> &[u8] {
    if data.starts_with(&[0xC5, 0xD0, 0xD3, 0xC6]) && data.len() > 12 {
        let four = |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let start = four(4).min(data.len());
        return &data[start..start.saturating_add(four(8)).min(data.len())];
    }
    data
}

fn run(data: &[u8], k: f64, illustrator: bool) -> Result<Imported, String> {
    let base = Xf::scale(k, k);
    let look = Look { color: Some([0; 3]), ..Default::default() };
    let mut p = Machine {
        x: Lexer::new(data, 0),
        stack: vec![],
        dicts: vec![Table::default(), Table::default()],
        g: State { m: base, look, ink: None, path: vec![], at: None, start: pt(0.0, 0.0) },
        saved: vec![],
        sink: Sink::default(),
        steps: 0,
        depth: 0,
        base,
        layers: vec![],
        illustrator,
        drained: false,
    };
    let mut errors = 0;
    while let Some(v) = p.token() {
        match p.step(v) {
            Err(Halt::Quit) => break,
            // A printer would give up here. Going on finds more of the drawing.
            Err(_) => {
                errors += 1;
                p.stack.clear();
            }
            Ok(()) => {}
        }
        if p.sink.full {
            break;
        }
    }
    if errors > 0 && !illustrator {
        p.sink.note("Some commands in the file weren't understood, so check that nothing is missing");
    }
    p.sink.finish(&Xf::ID)
}

fn text(s: &str) -> Val {
    Val::Text(Rc::new(RefCell::new(s.as_bytes().to_vec())))
}
fn list(v: Vec<Val>) -> Val {
    Val::List(Rc::new(RefCell::new(v)))
}
fn matrix(m: &Xf) -> Val {
    list([m.a, m.b, m.c, m.d, m.e, m.f].map(Val::Num).to_vec())
}

impl Machine<'_> {
    // ----- reading the program

    fn token(&mut self) -> Option<Val> {
        self.x.skip_space();
        let c = *self.x.d.get(self.x.i)?;
        let next = self.x.d.get(self.x.i + 1).copied().unwrap_or(0);
        match c {
            b'{' => {
                self.x.i += 1;
                Some(self.procedure(0))
            }
            b'(' => Some(Val::Text(Rc::new(RefCell::new(self.x.string())))),
            b'<' if next == b'~' => {
                self.skip_to(b"~>");
                Some(text(""))
            }
            b'<' if next != b'<' => Some(Val::Text(Rc::new(RefCell::new(self.x.hex())))),
            b'<' | b'>' if next == c => {
                self.x.i += 2;
                Some(Val::Do(if c == b'<' { "<<" } else { ">>" }.into()))
            }
            b'[' | b']' | b'}' | b')' | b'>' => {
                self.x.i += 1;
                Some(Val::Do((c as char).to_string().into()))
            }
            b'/' => {
                // `//name` looks it up at once; a plain name does here.
                self.x.i += if next == b'/' { 2 } else { 1 };
                let w = self.word();
                Some(if next == b'/' { self.find(&w).unwrap_or(Val::Do(w.into())) } else { Val::Name(w.into()) })
            }
            _ => {
                let w = self.word();
                Some(number(&w).map_or_else(|| Val::Do(w.into()), Val::Num))
            }
        }
    }
    fn word(&mut self) -> String {
        let start = self.x.i;
        while self.x.d.get(self.x.i).is_some_and(|c| !c.is_ascii_whitespace() && *c != 0 && !b"()<>[]{}/%".contains(c)) {
            self.x.i += 1;
        }
        String::from_utf8_lossy(&self.x.d[start..self.x.i]).into_owned()
    }
    fn procedure(&mut self, depth: usize) -> Val {
        let mut v = Vec::new();
        loop {
            self.x.skip_space();
            match self.x.d.get(self.x.i) {
                None => break,
                Some(b'}') => {
                    self.x.i += 1;
                    break;
                }
                Some(b'{') if depth < MAX_DEPTH => {
                    self.x.i += 1;
                    let inner = self.procedure(depth + 1);
                    v.push(inner);
                }
                _ => match self.token() {
                    Some(t) => v.push(t),
                    None => break,
                },
            }
        }
        Val::Proc(Rc::new(RefCell::new(v)))
    }
    fn skip_to(&mut self, what: &[u8]) {
        self.x.i = find(&self.x.d[self.x.i..], what).map_or(self.x.d.len(), |n| self.x.i + n + what.len());
    }

    // ----- the stack

    fn pop(&mut self) -> Result<Val, Halt> {
        self.stack.pop().ok_or(Halt::Stop)
    }
    fn num(&mut self) -> Result<f64, Halt> {
        match self.pop()? {
            Val::Num(v) => Ok(v),
            _ => Err(Halt::Stop),
        }
    }
    /// The last `N` numbers, in the order they were written.
    fn nums<const N: usize>(&mut self) -> Result<[f64; N], Halt> {
        let mut v = [0.0; N];
        for i in (0..N).rev() {
            v[i] = self.num()?;
        }
        Ok(v)
    }
    fn count(&mut self) -> Result<usize, Halt> {
        let n = self.num()?;
        if (0.0..=1e7).contains(&n) {
            Ok(n as usize)
        } else {
            Err(Halt::Stop)
        }
    }
    fn name(&mut self) -> Result<String, Halt> {
        match self.pop()? {
            Val::Name(n) | Val::Do(n) => Ok(n.to_string()),
            Val::Text(t) => Ok(String::from_utf8_lossy(&t.borrow()).into_owned()),
            Val::Num(n) => Ok(n.to_string()),
            _ => Err(Halt::Stop),
        }
    }
    fn block(&mut self) -> Result<Val, Halt> {
        match self.pop()? {
            v @ (Val::Proc(_) | Val::Do(_) | Val::List(_)) => Ok(v),
            _ => Err(Halt::Stop),
        }
    }
    fn dict(&mut self) -> Result<Table, Halt> {
        if let Val::Dict(d) = self.pop()? {
            Ok(d)
        } else {
            Err(Halt::Stop)
        }
    }
    fn xf(&mut self) -> Result<Xf, Halt> {
        let (Val::List(l) | Val::Proc(l)) = self.pop()? else { return Err(Halt::Stop) };
        let v: Vec<f64> = l.borrow().iter().filter_map(|v| if let Val::Num(n) = v { Some(*n) } else { None }).collect();
        if let [a, b, c, d, e, f] = v[..] {
            Ok(Xf { a, b, c, d, e, f })
        } else {
            Err(Halt::Stop)
        }
    }
    fn top_is_list(&self) -> bool {
        matches!(self.stack.last(), Some(Val::List(_) | Val::Proc(_)))
    }
    fn push(&mut self, v: Val) {
        self.stack.push(v);
    }
    fn find(&self, name: &str) -> Option<Val> {
        self.dicts.iter().rev().find_map(|d| d.borrow().get(name).cloned())
    }
    /// Everything above the last mark.
    fn since_mark(&mut self) -> Result<Vec<Val>, Halt> {
        let i = self.stack.iter().rposition(|v| matches!(v, Val::Mark)).ok_or(Halt::Stop)?;
        let v = self.stack.split_off(i + 1);
        self.stack.pop();
        Ok(v)
    }

    // ----- running

    /// One word of the program: values go on the stack, names are carried out.
    fn step(&mut self, v: Val) -> Done {
        self.steps += 1;
        if self.steps > MAX_STEPS || self.stack.len() > 1_000_000 {
            self.sink.full = true;
            return Err(Halt::Quit);
        }
        let Val::Do(name) = v else {
            self.push(v);
            return Ok(());
        };
        match self.find(&name) {
            Some(p @ (Val::Proc(_) | Val::Do(_))) => self.exec(&p),
            Some(v) => {
                self.push(v);
                Ok(())
            }
            None => self.builtin(&name),
        }
    }
    fn exec(&mut self, v: &Val) -> Done {
        let Val::Proc(steps) = v else { return self.step(v.clone()) };
        if self.depth > MAX_DEPTH {
            return Err(Halt::Stop);
        }
        self.depth += 1;
        let mut result = Ok(());
        let mut i = 0;
        loop {
            let Some(s) = steps.borrow().get(i).cloned() else { break };
            i += 1;
            result = self.step(s);
            if result.is_err() {
                break;
            }
        }
        self.depth -= 1;
        result
    }
    /// One round of a loop. False when the loop is over.
    fn round(&mut self, body: &Val) -> Result<bool, Halt> {
        match self.exec(body) {
            Ok(()) => Ok(true),
            Err(Halt::Exit) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn builtin(&mut self, name: &str) -> Done {
        if self.illustrator {
            if let Some(r) = self.illustrator_word(name) {
                // These words take a fixed number of values, so nothing is ever left over.
                self.stack.clear();
                return r;
            }
        }
        if let Some(r) = self.values(name) {
            return r;
        }
        if let Some(r) = self.control(name) {
            return r;
        }
        if let Some(r) = self.painting(name) {
            return r;
        }
        if self.illustrator {
            self.stack.clear();
            return Ok(());
        }
        Err(Halt::Stop)
    }

    /// Words that work on numbers, lists, texts and tables. `None` when the word isn't one of them.
    fn values(&mut self, name: &str) -> Option<Done> {
        let mut go = || -> Result<bool, Halt> {
            match name {
                "pop" => {
                    self.pop()?;
                }
                "dup" => {
                    let v = self.pop()?;
                    self.push(v.clone());
                    self.push(v);
                }
                "exch" => {
                    let (b, a) = (self.pop()?, self.pop()?);
                    self.push(b);
                    self.push(a);
                }
                "copy" => match self.pop()? {
                    Val::Num(n) => {
                        let from = self.stack.len().checked_sub(n.max(0.0) as usize).ok_or(Halt::Stop)?;
                        self.stack.extend_from_within(from..);
                    }
                    Val::List(to) => {
                        if let Val::List(from) = self.pop()? {
                            let from = from.borrow().clone();
                            let n = from.len().min(to.borrow().len());
                            to.borrow_mut()[..n].clone_from_slice(&from[..n]);
                        }
                        self.push(Val::List(to));
                    }
                    Val::Dict(to) => {
                        let from = self.dict()?.borrow().clone();
                        to.borrow_mut().extend(from);
                        self.push(Val::Dict(to));
                    }
                    v => {
                        self.pop()?;
                        self.push(v);
                    }
                },
                "index" => {
                    let n = self.count()?;
                    let v = self.stack.iter().rev().nth(n).cloned().ok_or(Halt::Stop)?;
                    self.push(v);
                }
                "roll" => {
                    let [n, j] = self.nums()?;
                    let n = n.max(0.0) as usize;
                    let from = self.stack.len().checked_sub(n).ok_or(Halt::Stop)?;
                    if n > 0 {
                        self.stack[from..].rotate_right((j as i64).rem_euclid(n as i64) as usize);
                    }
                }
                "clear" => self.stack.clear(),
                "count" => self.push(Val::Num(self.stack.len() as f64)),
                "mark" | "[" | "<<" => self.push(Val::Mark),
                "cleartomark" | "pdfmark" => {
                    self.since_mark()?;
                }
                "counttomark" => {
                    let n = self.stack.iter().rev().position(|v| matches!(v, Val::Mark)).ok_or(Halt::Stop)?;
                    self.push(Val::Num(n as f64));
                }
                "]" => {
                    let v = self.since_mark()?;
                    self.push(list(v));
                }
                ">>" => {
                    let v = self.since_mark()?;
                    let map = v.as_chunks::<2>().0.iter().filter_map(|c| Some((key(&c[0])?, c[1].clone()))).collect();
                    self.push(Val::Dict(Rc::new(RefCell::new(map))));
                }
                "null" => self.push(Val::Null),
                "StandardEncoding" | "ISOLatin1Encoding" => self.push(list(vec![Val::Name(".notdef".into()); 256])),
                "packedarray" => {
                    let n = self.count()?;
                    let from = self.stack.len().checked_sub(n).ok_or(Halt::Stop)?;
                    let v = self.stack.split_off(from);
                    self.push(list(v));
                }
                "true" | "false" => self.push(Val::Bool(name == "true")),
                "add" | "sub" | "mul" | "div" | "idiv" | "mod" | "exp" | "atan" | "bitshift" => {
                    let [a, b] = self.nums()?;
                    let v = match name {
                        "add" => a + b,
                        "sub" => a - b,
                        "mul" => a * b,
                        "div" => a / b,
                        "idiv" => (a.trunc() / b.trunc()).trunc(),
                        "mod" => a.trunc() % b.trunc(),
                        "exp" => a.powf(b),
                        "bitshift" => (a * 2f64.powf(b)).trunc(),
                        _ => a.atan2(b).to_degrees().rem_euclid(360.0),
                    };
                    if !v.is_finite() {
                        return Err(Halt::Stop);
                    }
                    self.push(Val::Num(v));
                }
                "neg" | "abs" | "sqrt" | "sin" | "cos" | "ln" | "log" | "round" | "floor" | "ceiling" | "truncate" => {
                    let a = self.num()?;
                    self.push(Val::Num(match name {
                        "neg" => -a,
                        "abs" => a.abs(),
                        "sqrt" => a.max(0.0).sqrt(),
                        "sin" => a.to_radians().sin(),
                        "cos" => a.to_radians().cos(),
                        "ln" => a.max(1e-300).ln(),
                        "log" => a.max(1e-300).log10(),
                        "round" => (a + 0.5).floor(),
                        "floor" => a.floor(),
                        "ceiling" => a.ceil(),
                        _ => a.trunc(),
                    }));
                }
                "cvi" | "cvr" => {
                    let v = match self.pop()? {
                        Val::Num(v) => v,
                        Val::Text(t) => number(String::from_utf8_lossy(&t.borrow()).trim()).ok_or(Halt::Stop)?,
                        _ => return Err(Halt::Stop),
                    };
                    self.push(Val::Num(if name == "cvi" { v.trunc() } else { v }));
                }
                "eq" | "ne" => {
                    let (b, a) = (self.pop()?, self.pop()?);
                    self.push(Val::Bool(same(&a, &b) == (name == "eq")));
                }
                "lt" | "le" | "gt" | "ge" => {
                    let [a, b] = self.nums()?;
                    self.push(Val::Bool(match name {
                        "lt" => a < b,
                        "le" => a <= b,
                        "gt" => a > b,
                        _ => a >= b,
                    }));
                }
                "and" | "or" | "xor" => match (self.pop()?, self.pop()?) {
                    (Val::Bool(a), Val::Bool(b)) => self.push(Val::Bool(match name {
                        "and" => a && b,
                        "or" => a || b,
                        _ => a != b,
                    })),
                    (Val::Num(a), Val::Num(b)) => {
                        let (a, b) = (a as i64, b as i64);
                        self.push(Val::Num(match name {
                            "and" => a & b,
                            "or" => a | b,
                            _ => a ^ b,
                        } as f64));
                    }
                    _ => return Err(Halt::Stop),
                },
                "not" => {
                    let v = match self.pop()? {
                        Val::Bool(b) => Val::Bool(!b),
                        Val::Num(n) => Val::Num(!(n as i64) as f64),
                        _ => return Err(Halt::Stop),
                    };
                    self.push(v);
                }
                "array" => {
                    let n = self.count()?;
                    self.push(list(vec![Val::Null; n]));
                }
                "string" => {
                    let n = self.count()?;
                    self.push(Val::Text(Rc::new(RefCell::new(vec![0; n]))));
                }
                "dict" => {
                    self.count()?;
                    self.push(Val::Dict(Table::default()));
                }
                "matrix" => self.push(matrix(&Xf::ID)),
                "astore" => {
                    let Val::List(l) = self.pop()? else { return Err(Halt::Stop) };
                    let from = self.stack.len().checked_sub(l.borrow().len()).ok_or(Halt::Stop)?;
                    *l.borrow_mut() = self.stack.split_off(from);
                    self.push(Val::List(l));
                }
                "aload" => {
                    let v = self.pop()?;
                    let (Val::List(l) | Val::Proc(l)) = &v else { return Err(Halt::Stop) };
                    self.stack.extend(l.borrow().iter().cloned());
                    self.push(v);
                }
                "length" | "maxlength" => {
                    let n = match self.pop()? {
                        Val::Text(t) => t.borrow().len(),
                        Val::List(l) | Val::Proc(l) => l.borrow().len(),
                        Val::Dict(d) => d.borrow().len() + if name == "maxlength" { 100 } else { 0 },
                        Val::Name(n) | Val::Do(n) => n.len(),
                        _ => return Err(Halt::Stop),
                    };
                    self.push(Val::Num(n as f64));
                }
                "get" => {
                    let (k, from) = (self.pop()?, self.pop()?);
                    let i = if let Val::Num(n) = k { n as usize } else { usize::MAX };
                    let v = match from {
                        Val::List(l) | Val::Proc(l) => l.borrow().get(i).cloned(),
                        Val::Text(t) => t.borrow().get(i).map(|c| Val::Num(f64::from(*c))),
                        Val::Dict(d) => key(&k).and_then(|k| d.borrow().get(&k).cloned()),
                        _ => None,
                    };
                    self.push(v.ok_or(Halt::Stop)?);
                }
                "put" => {
                    let (v, k, to) = (self.pop()?, self.pop()?, self.pop()?);
                    let i = if let Val::Num(n) = k { n as usize } else { usize::MAX };
                    match to {
                        Val::List(l) | Val::Proc(l) => *l.borrow_mut().get_mut(i).ok_or(Halt::Stop)? = v,
                        Val::Text(t) => {
                            if let Val::Num(c) = v {
                                *t.borrow_mut().get_mut(i).ok_or(Halt::Stop)? = c as u8
                            }
                        }
                        Val::Dict(d) => {
                            d.borrow_mut().insert(key(&k).ok_or(Halt::Stop)?, v);
                        }
                        _ => return Err(Halt::Stop),
                    }
                }
                "getinterval" => {
                    let (n, i) = (self.count()?, self.count()?);
                    let v = match self.pop()? {
                        Val::List(l) => list(l.borrow().get(i..i + n).ok_or(Halt::Stop)?.to_vec()),
                        Val::Text(t) => Val::Text(Rc::new(RefCell::new(t.borrow().get(i..i + n).ok_or(Halt::Stop)?.to_vec()))),
                        _ => return Err(Halt::Stop),
                    };
                    self.push(v);
                }
                "putinterval" => match (self.pop()?, self.count()?, self.pop()?) {
                    (Val::List(from), i, Val::List(to)) => {
                        let from = from.borrow().clone();
                        to.borrow_mut().get_mut(i..i + from.len()).ok_or(Halt::Stop)?.clone_from_slice(&from);
                    }
                    (Val::Text(from), i, Val::Text(to)) => {
                        let from = from.borrow().clone();
                        to.borrow_mut().get_mut(i..i + from.len()).ok_or(Halt::Stop)?.copy_from_slice(&from);
                    }
                    _ => return Err(Halt::Stop),
                },
                "cvs" => {
                    self.pop()?;
                    let v = match self.pop()? {
                        Val::Num(n) => n.to_string(),
                        Val::Name(n) | Val::Do(n) => n.to_string(),
                        Val::Bool(b) => b.to_string(),
                        Val::Text(t) => String::from_utf8_lossy(&t.borrow()).into_owned(),
                        _ => "--nostringval--".into(),
                    };
                    self.push(text(&v));
                }
                "cvn" => {
                    let n = self.name()?;
                    self.push(Val::Name(n.into()));
                }
                "cvx" => {
                    let v = match self.pop()? {
                        Val::List(l) => Val::Proc(l),
                        Val::Name(n) => Val::Do(n),
                        Val::Text(t) => {
                            // A program inside a text.
                            let bytes = t.borrow().clone();
                            let mut m = Vec::new();
                            let mut x = Lexer::new(&bytes, 0);
                            while let Some(o) = x.next() {
                                match o {
                                    crate::pdf_file::Obj::Num(n) => m.push(Val::Num(n)),
                                    crate::pdf_file::Obj::Word(w) => m.push(Val::Do(w.into())),
                                    crate::pdf_file::Obj::Name(w) => m.push(Val::Name(w.into())),
                                    _ => {}
                                }
                            }
                            Val::Proc(Rc::new(RefCell::new(m)))
                        }
                        v => v,
                    };
                    self.push(v);
                }
                "cvlit" => {
                    let v = match self.pop()? {
                        Val::Proc(l) => Val::List(l),
                        Val::Do(n) => Val::Name(n),
                        v => v,
                    };
                    self.push(v);
                }
                "xcheck" => {
                    let v = self.pop()?;
                    self.push(Val::Bool(matches!(v, Val::Proc(_) | Val::Do(_))));
                }
                "type" => {
                    let v = self.pop()?;
                    let t = match v {
                        Val::Num(n) => {
                            if n.fract() == 0.0 {
                                "integertype"
                            } else {
                                "realtype"
                            }
                        }
                        Val::Bool(_) => "booleantype",
                        Val::Name(_) | Val::Do(_) => "nametype",
                        Val::Text(_) => "stringtype",
                        Val::List(_) | Val::Proc(_) => "arraytype",
                        Val::Dict(_) => "dicttype",
                        Val::File(_) => "filetype",
                        Val::Mark => "marktype",
                        Val::Null => "nulltype",
                    };
                    self.push(Val::Name(t.into()));
                }
                "bind" | "readonly" | "executeonly" | "noaccess" => {}
                "rcheck" | "wcheck" => {
                    self.pop()?;
                    self.push(Val::Bool(true));
                }
                _ => return Ok(false),
            }
            Ok(true)
        };
        match go() {
            Ok(true) => Some(Ok(())),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        }
    }

    /// Names, choices, loops and everything about the file.
    fn control(&mut self, name: &str) -> Option<Done> {
        let mut go = || -> Result<bool, Halt> {
            match name {
                "def" | "store" => {
                    let (v, k) = (self.pop()?, self.pop()?);
                    let k = key(&k).ok_or(Halt::Stop)?;
                    let old = if name == "store" { self.dicts.iter().rev().find(|d| d.borrow().contains_key(&k)).cloned() } else { None };
                    if let Some(d) = old.or(self.dicts.last().cloned()) {
                        d.borrow_mut().insert(k, v);
                    }
                }
                "load" => {
                    let n = self.name()?;
                    let v = self.find(&n).unwrap_or(Val::Do(n.into()));
                    self.push(v);
                }
                "begin" => {
                    let d = self.dict()?;
                    if self.dicts.len() > 5000 {
                        return Err(Halt::Stop);
                    }
                    self.dicts.push(d);
                }
                "end" => {
                    if self.dicts.len() > 2 {
                        self.dicts.pop();
                    }
                }
                "currentdict" => {
                    if let Some(d) = self.dicts.last().cloned() {
                        self.push(Val::Dict(d))
                    }
                }
                "systemdict" | "statusdict" | "errordict" | "globaldict" | "$error" | "internaldict" => self.push(Val::Dict(self.dicts[0].clone())),
                "userdict" => self.push(Val::Dict(self.dicts[1].clone())),
                "countdictstack" => self.push(Val::Num(self.dicts.len() as f64)),
                "known" => {
                    let k = self.pop()?;
                    let d = self.dict()?;
                    let k = key(&k).ok_or(Halt::Stop)?;
                    // Asking the system for a word it has built in.
                    let builtin = Rc::ptr_eq(&d, &self.dicts[0])
                        && matches!(
                            k.as_str(),
                            "setcmykcolor"
                                | "setcolorspace"
                                | "setcolor"
                                | "rectfill"
                                | "rectstroke"
                                | "rectclip"
                                | "selectfont"
                                | "languagelevel"
                                | "currentcmykcolor"
                        );
                    let known = builtin || d.borrow().contains_key(&k);
                    self.push(Val::Bool(known));
                }
                "where" => {
                    let k = self.name()?;
                    let found = self.dicts.iter().rev().find(|d| d.borrow().contains_key(&k)).cloned();
                    let builtin =
                        matches!(k.as_str(), "setcmykcolor" | "setcolorspace" | "findcmykcustomcolor" | "setcustomcolor" | "rectstroke" | "languagelevel");
                    match found.or(builtin.then(|| self.dicts[0].clone())) {
                        Some(d) => {
                            self.push(Val::Dict(d));
                            self.push(Val::Bool(true));
                        }
                        None => self.push(Val::Bool(false)),
                    }
                }
                "undef" => {
                    let k = self.name()?;
                    self.dict()?.borrow_mut().remove(&k);
                }
                "exec" => {
                    let v = self.pop()?;
                    self.exec(&v)?;
                }
                "if" => {
                    let p = self.block()?;
                    if let Val::Bool(b) = self.pop()? {
                        if b {
                            self.exec(&p)?
                        }
                    } else {
                        return Err(Halt::Stop);
                    }
                }
                "ifelse" => {
                    let (no, yes) = (self.block()?, self.block()?);
                    let Val::Bool(b) = self.pop()? else { return Err(Halt::Stop) };
                    self.exec(if b { &yes } else { &no })?;
                }
                "for" => {
                    let body = self.block()?;
                    let [from, step, to] = self.nums()?;
                    let mut v = from;
                    while if step > 0.0 { v <= to } else { v >= to } {
                        self.steps += 1;
                        self.push(Val::Num(v));
                        if !self.round(&body)? || self.steps > MAX_STEPS {
                            break;
                        }
                        v += step;
                    }
                }
                "repeat" => {
                    let body = self.block()?;
                    let n = self.num()?;
                    let mut i = 0.0;
                    while i < n && self.steps < MAX_STEPS && self.round(&body)? {
                        self.steps += 1;
                        i += 1.0;
                    }
                }
                "loop" => {
                    let body = self.block()?;
                    while self.steps < MAX_STEPS && self.round(&body)? {
                        self.steps += 1;
                    }
                }
                "forall" => {
                    let body = self.block()?;
                    let all: Vec<Vec<Val>> = match self.pop()? {
                        Val::List(l) | Val::Proc(l) => l.borrow().iter().map(|v| vec![v.clone()]).collect(),
                        Val::Text(t) => t.borrow().iter().map(|c| vec![Val::Num(f64::from(*c))]).collect(),
                        Val::Dict(d) => d.borrow().iter().map(|(k, v)| vec![Val::Name(k.as_str().into()), v.clone()]).collect(),
                        _ => return Err(Halt::Stop),
                    };
                    for v in all {
                        self.stack.extend(v);
                        if !self.round(&body)? {
                            break;
                        }
                    }
                }
                "exit" => return Err(Halt::Exit),
                "stop" => return Err(Halt::Stop),
                "quit" => return Err(Halt::Quit),
                "stopped" => {
                    let p = self.pop()?;
                    let stopped = match self.exec(&p) {
                        Err(Halt::Stop) => true,
                        Err(e) => return Err(e),
                        Ok(()) => false,
                    };
                    self.push(Val::Bool(stopped));
                }
                "currentfile" => self.push(Val::File("".into())),
                "filter" => {
                    let kind = self.name()?;
                    // Settings may stand between the file and the name.
                    while !matches!(self.stack.last(), Some(Val::File(_) | Val::Text(_) | Val::Proc(_)) | None) {
                        self.pop()?;
                    }
                    self.drained = false;
                    let under = match self.pop()? {
                        Val::File(k) => k,
                        _ => "".into(),
                    };
                    self.push(Val::File(if under.is_empty() { kind.into() } else { under }));
                }
                "flushfile" | "closefile" => {
                    if let Val::File(kind) = self.pop()? {
                        if kind.is_empty() || !self.drained {
                            self.skip_data(&kind)
                        }
                    }
                }
                "readline" => {
                    self.pop()?;
                    self.pop()?;
                    let start = self.x.i;
                    while self.x.d.get(self.x.i).is_some_and(|c| !matches!(c, 10 | 13)) {
                        self.x.i += 1;
                    }
                    let line = self.x.d[start..self.x.i].to_vec();
                    self.x.i += if self.x.d[self.x.i.min(self.x.d.len())..].starts_with(b"\r\n") { 2 } else { 1 };
                    self.push(Val::Text(Rc::new(RefCell::new(line))));
                    self.push(Val::Bool(self.x.i < self.x.d.len()));
                }
                "readstring" | "readhexstring" => {
                    let Val::Text(t) = self.pop()? else { return Err(Halt::Stop) };
                    self.pop()?;
                    let whole = self.read_data(&t, name == "readhexstring");
                    self.push(Val::Text(t));
                    self.push(Val::Bool(whole));
                }
                "token" => {
                    self.pop()?;
                    let t = self.token();
                    let some = t.is_some();
                    self.stack.extend(t);
                    self.push(Val::Bool(some));
                }
                "eexec" => {
                    // A font, scrambled. Nothing in it is drawn.
                    self.pop()?;
                    self.skip_to(b"cleartomark");
                }
                "languagelevel" => self.push(Val::Num(3.0)),
                "save" => {
                    self.saved.push(self.g.clone());
                    self.push(Val::Null);
                }
                "restore" => {
                    self.pop()?;
                    self.g = self.saved.pop().unwrap_or(self.g.clone());
                }
                "vmstatus" => self.stack.extend([0.0, 1e6, 1e8].map(Val::Num)),
                "usertime" | "realtime" | "rand" | "vmreclaim_level" => self.push(Val::Num(0.0)),
                "product" | "version" => self.push(text("Afifi's Packaging Suite")),
                "setpacking" | "setglobal" | "setoverprint" | "setstrokeadjust" | "setflat" | "print" | "=" | "==" | "srand" | "vmreclaim"
                | "setpagedevice" | "setuserparams" | "setsystemparams" | "setcachelimit" => {
                    self.pop()?;
                }
                "currentpacking" | "currentglobal" | "currentoverprint" | "currentstrokeadjust" => self.push(Val::Bool(false)),
                "status" => {
                    let f = self.pop()?;
                    self.push(Val::Bool(!(self.drained && matches!(&f, Val::File(k) if !k.is_empty()))));
                }
                "setcachedevice" => {
                    let _: [f64; 6] = self.nums()?;
                }
                "flush" | "showpage" | "erasepage" | "copypage" | "pstack" => {}
                _ => return Ok(false),
            }
            Ok(true)
        };
        match go() {
            Ok(true) => Some(Ok(())),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        }
    }

    // ----- drawing

    fn painting(&mut self, name: &str) -> Option<Done> {
        let mut go = || -> Result<bool, Halt> {
            match name {
                "gsave" => {
                    if self.saved.len() < 10_000 {
                        self.saved.push(self.g.clone())
                    }
                }
                "grestore" | "grestoreall" => {
                    if let Some(g) = self.saved.pop() {
                        self.g = g
                    }
                }
                "initgraphics" => self.g.m = self.base,
                "translate" | "scale" | "rotate" | "concat" => {
                    let out = name != "concat" && self.top_is_list();
                    if out {
                        self.pop()?;
                    }
                    let m = match name {
                        "translate" => {
                            let [x, y] = self.nums()?;
                            Xf::translate(pt(x, y))
                        }
                        "scale" => {
                            let [x, y] = self.nums()?;
                            Xf::scale(x, y)
                        }
                        "rotate" => Xf::rotate(self.num()?.to_radians()),
                        _ => self.xf()?,
                    };
                    if out {
                        self.push(matrix(&m))
                    } else {
                        self.g.m = m.then(self.g.m)
                    }
                }
                "currentmatrix" | "defaultmatrix" | "identmatrix" | "initmatrix" => match name {
                    "initmatrix" => self.g.m = self.base,
                    _ => {
                        self.pop()?;
                        let m = match name {
                            "currentmatrix" => self.g.m,
                            "defaultmatrix" => self.base,
                            _ => Xf::ID,
                        };
                        self.push(matrix(&m));
                    }
                },
                "setmatrix" => self.g.m = self.xf()?,
                "concatmatrix" => {
                    self.pop()?;
                    let (b, a) = (self.xf()?, self.xf()?);
                    self.push(matrix(&a.then(b)));
                }
                "invertmatrix" => {
                    self.pop()?;
                    let m = self.xf()?;
                    if m.det() == 0.0 {
                        return Err(Halt::Stop);
                    }
                    self.push(matrix(&m.inverse()));
                }
                "transform" | "itransform" | "dtransform" | "idtransform" => {
                    let mut m = if self.top_is_list() { self.xf()? } else { self.g.m };
                    let [x, y] = self.nums()?;
                    if name.contains("it") || name.starts_with("id") {
                        if m.det() == 0.0 {
                            return Err(Halt::Stop);
                        }
                        m = m.inverse();
                    }
                    let p = if name.contains('d') { m.apply_vec(pt(x, y)) } else { m.apply(pt(x, y)) };
                    self.stack.extend([Val::Num(p.x), Val::Num(p.y)]);
                }
                "newpath" => {
                    self.g.path.clear();
                    self.g.at = None;
                }
                "moveto" | "rmoveto" | "lineto" | "rlineto" => {
                    let [x, y] = self.nums()?;
                    let p = self.place(x, y, name.starts_with('r'))?;
                    if name.ends_with("moveto") {
                        self.move_to(p)
                    } else {
                        self.line_to(p)?
                    }
                }
                "curveto" | "rcurveto" => {
                    let v: [f64; 6] = self.nums()?;
                    let r = name == "rcurveto";
                    let p = [self.place(v[0], v[1], r)?, self.place(v[2], v[3], r)?, self.place(v[4], v[5], r)?];
                    self.curve_to(p)?;
                }
                "arc" | "arcn" => {
                    let [x, y, r, a, b] = self.nums()?;
                    let turn = if name == "arc" {
                        let mut s = b - a;
                        while s < 0.0 {
                            s += 360.0
                        }
                        s
                    } else {
                        let mut s = b - a;
                        while s > 0.0 {
                            s -= 360.0
                        }
                        s
                    };
                    let c = Curve::Arc { c: pt(x, y), r: r.abs(), start: a.to_radians(), sweep: turn.clamp(-360.0, 360.0).to_radians() };
                    self.join(c)?;
                }
                "arcto" | "arct" => {
                    let [x1, y1, x2, y2, r] = self.nums()?;
                    let from = self.g.m.inverse().apply(self.g.at.ok_or(Halt::Stop)?);
                    let (a, b) = ((from - pt(x1, y1)).unit(), (pt(x2, y2) - pt(x1, y1)).unit());
                    let half = (a.dot(b).clamp(-1.0, 1.0)).acos() / 2.0;
                    let (t1, t2, c) = if half.sin() < 1e-9 || half.cos() < 1e-9 {
                        (pt(x1, y1), pt(x1, y1), None)
                    } else {
                        let d = r / half.tan();
                        (pt(x1, y1) + a * d, pt(x1, y1) + b * d, Some(pt(x1, y1) + (a + b).unit() * (r / half.sin())))
                    };
                    match c {
                        Some(c) => self.join(Curve::arc_center(c, t1, t2, (t1 - from).cross(t2 - t1) > 0.0))?,
                        None => self.line_to(self.g.m.apply(t1))?,
                    }
                    if name == "arcto" {
                        self.stack.extend([t1.x, t1.y, t2.x, t2.y].map(Val::Num));
                    }
                }
                "closepath" => self.close(),
                "currentpoint" => {
                    let p = self.g.m.inverse().apply(self.g.at.ok_or(Halt::Stop)?);
                    self.stack.extend([Val::Num(p.x), Val::Num(p.y)]);
                }
                "rectstroke" | "rectfill" | "rectclip" => {
                    let [x, y, w, h] = self.nums()?;
                    let kept = self.g.clone();
                    self.g.path.clear();
                    self.move_to(self.g.m.apply(pt(x, y)));
                    for p in [pt(x + w, y), pt(x + w, y + h), pt(x, y + h)] {
                        self.line_to(self.g.m.apply(p))?;
                    }
                    self.close();
                    match name {
                        "rectstroke" => self.paint(true),
                        "rectfill" => self.paint(false),
                        _ => {}
                    }
                    self.g = kept;
                }
                "stroke" => self.paint(true),
                "fill" | "eofill" => self.paint(false),
                "clip" | "eoclip" | "initclip" | "strokepath" | "flattenpath" | "reversepath" => {}
                "pathbbox" => {
                    let inv = self.g.m.inverse();
                    let b = self.g.path.iter().fold(tayya_geom::BBox::EMPTY, |b, c| b.union(c.transform(&inv).bbox()));
                    if b.is_empty() {
                        return Err(Halt::Stop);
                    }
                    self.stack.extend([b.min.x, b.min.y, b.max.x, b.max.y].map(Val::Num));
                }
                "clippath" => {
                    self.move_to(self.base.apply(pt(0.0, 0.0)));
                    for p in [pt(1e4, 0.0), pt(1e4, 1e4), pt(0.0, 1e4)] {
                        self.line_to(self.base.apply(p))?;
                    }
                }
                "setdash" => {
                    self.num()?;
                    if let Val::List(l) = self.pop()? {
                        self.g.look.dashed = l.borrow().iter().any(|v| matches!(v, Val::Num(n) if *n > 0.0));
                    }
                }
                "currentdash" => self.stack.extend([list(vec![]), Val::Num(0.0)]),
                "currentlinewidth" | "currentflat" | "currentgray" => self.push(Val::Num(1.0)),
                "currentlinecap" | "currentlinejoin" => self.push(Val::Num(0.0)),
                "currentmiterlimit" => self.push(Val::Num(10.0)),
                "currentrgbcolor" => self.stack.extend([0.0; 3].map(Val::Num)),
                "currentcmykcolor" => self.stack.extend([0.0, 0.0, 0.0, 1.0].map(Val::Num)),
                "setlinewidth"
                | "setlinecap"
                | "setlinejoin"
                | "setmiterlimit"
                | "setscreen"
                | "settransfer"
                | "setblackgeneration"
                | "setundercolorremoval"
                | "sethalftone" => {
                    self.pop()?;
                }
                "setgray" => {
                    let g = self.num()?;
                    self.color(None, Some([byte(g); 3]));
                }
                "setrgbcolor" => {
                    let c: [f64; 3] = self.nums()?;
                    self.color(None, Some(c.map(byte)));
                }
                "sethsbcolor" => {
                    let [h, s, b] = self.nums()?;
                    self.color(None, Some(hsb(h, s, b)));
                }
                "setcmykcolor" => {
                    let [c, m, y, k] = self.nums()?;
                    self.color(None, Some(cmyk(c, m, y, k)));
                }
                "setcolorspace" => {
                    let v = self.pop()?;
                    self.g.ink = None;
                    if let Val::List(l) = &v {
                        let l = l.borrow();
                        if matches!(l.first(), Some(Val::Name(n)) if &**n == "Separation") {
                            self.g.ink = l.get(1).and_then(key);
                        }
                    }
                }
                "setcolor" => {
                    let mut v = Vec::new();
                    while let Some(Val::Num(n)) = self.stack.last() {
                        v.insert(0, *n);
                        self.stack.pop();
                        if v.len() == 4 || self.g.ink.is_some() {
                            break;
                        }
                    }
                    let rgb = match v[..] {
                        _ if self.g.ink.is_some() => None,
                        [g] => Some([byte(g); 3]),
                        [r, g, b] => Some([r, g, b].map(byte)),
                        [c, m, y, k] => Some(cmyk(c, m, y, k)),
                        _ => None,
                    };
                    let ink = self.g.ink.clone();
                    self.color(ink, rgb);
                }
                "findcmykcustomcolor" => {
                    let from = self.stack.len().checked_sub(5).ok_or(Halt::Stop)?;
                    let v = self.stack.split_off(from);
                    self.push(list(v));
                }
                "setcustomcolor" => {
                    self.num()?;
                    if let Val::List(l) = self.pop()? {
                        let l = l.borrow().clone();
                        let v: Vec<f64> = l.iter().filter_map(|v| if let Val::Num(n) = v { Some(*n) } else { None }).collect();
                        let rgb = if let [c, m, y, k] = v[..] { Some(cmyk(c, m, y, k)) } else { None };
                        self.color(l.last().and_then(key), rgb);
                    }
                }
                "image" | "imagemask" | "colorimage" => self.image(name)?,
                "findfont" | "makefont" | "scalefont" | "setfont" | "selectfont" | "definefont" | "currentfont" | "undefinefont" | "findresource"
                | "defineresource" => {
                    // Fonts are only stand-ins, because letters aren't drawn.
                    let n = match name {
                        "currentfont" => 0,
                        "findfont" | "setfont" | "undefinefont" => 1,
                        "defineresource" => 3,
                        _ => 2,
                    };
                    for _ in 0..n {
                        self.pop()?;
                    }
                    if !matches!(name, "setfont" | "selectfont" | "undefinefont") {
                        self.push(font());
                    }
                }
                "show" | "ashow" | "widthshow" | "awidthshow" | "xshow" | "yshow" | "xyshow" | "kshow" | "glyphshow" => {
                    for _ in 0..match name {
                        "show" | "glyphshow" => 1,
                        "ashow" => 3,
                        "widthshow" => 4,
                        "awidthshow" => 6,
                        _ => 2,
                    } {
                        self.pop()?;
                    }
                    self.sink.skip("text");
                }
                "stringwidth" => {
                    self.pop()?;
                    self.stack.extend([Val::Num(0.0), Val::Num(0.0)]);
                }
                "charpath" => {
                    self.pop()?;
                    self.pop()?;
                    self.sink.skip("text");
                }
                "shfill" => {
                    self.pop()?;
                    self.sink.skip("shaded area");
                }
                _ => return Ok(false),
            }
            Ok(true)
        };
        match go() {
            Ok(true) => Some(Ok(())),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        }
    }

    fn place(&self, x: f64, y: f64, relative: bool) -> Result<P2, Halt> {
        if relative {
            Ok(self.g.at.ok_or(Halt::Stop)? + self.g.m.apply_vec(pt(x, y)))
        } else {
            Ok(self.g.m.apply(pt(x, y)))
        }
    }
    fn move_to(&mut self, p: P2) {
        self.g.at = Some(p);
        self.g.start = p;
    }
    fn line_to(&mut self, p: P2) -> Done {
        let a = self.g.at.ok_or(Halt::Stop)?;
        self.g.path.push(Curve::line(a, p));
        self.g.at = Some(p);
        Ok(())
    }
    fn curve_to(&mut self, p: [P2; 3]) -> Done {
        let a = self.g.at.ok_or(Halt::Stop)?;
        self.g.path.push(Curve::Bezier { p: [a, p[0], p[1], p[2]] });
        self.g.at = Some(p[2]);
        Ok(())
    }
    /// Adds an arc, with a line to its start when the path has begun already.
    fn join(&mut self, c: Curve) -> Done {
        let parts = c.transform_any(&self.g.m);
        let (Some(first), Some(last)) = (parts.first(), parts.last()) else { return Ok(()) };
        match self.g.at {
            Some(p) if !p.near(first.start(), 1e-6) => self.line_to(first.start())?,
            None => self.move_to(first.start()),
            _ => {}
        }
        self.g.at = Some(last.end());
        self.g.path.extend(parts);
        Ok(())
    }
    fn close(&mut self) {
        if let Some(a) = self.g.at {
            if !a.near(self.g.start, 1e-6) {
                self.g.path.push(Curve::line(a, self.g.start));
            }
            self.g.at = Some(self.g.start);
        }
    }
    fn paint(&mut self, stroked: bool) {
        let curves: Vec<Curve> = std::mem::take(&mut self.g.path).into_iter().filter(|c| !c.is_empty()).collect();
        self.g.at = None;
        let mut look = self.g.look.clone();
        look.names.extend(self.layers.iter().rev().cloned());
        if stroked {
            curves.iter().for_each(|c| self.sink.curve(&look, *c));
        } else if !curves.is_empty() {
            self.sink.fill(&look, &curves);
        }
    }
    fn color(&mut self, ink: Option<String>, rgb: Option<[u8; 3]>) {
        self.g.look.names = ink.into_iter().collect();
        self.g.look.color = rgb;
    }

    // ----- pictures: read past them

    fn image(&mut self, name: &str) -> Done {
        self.sink.skip("picture");
        let (source, bytes) = if let Some(Val::Dict(_)) = self.stack.last() {
            let d = self.dict()?;
            let d = d.borrow();
            let n = |k: &str| if let Some(Val::Num(v)) = d.get(k) { *v } else { 1.0 };
            let colors = if let Some(Val::List(l)) = d.get("Decode") { (l.borrow().len() / 2).max(1) as f64 } else { 1.0 };
            (d.get("DataSource").cloned().unwrap_or(Val::Null), (n("Width") * n("BitsPerComponent") * colors / 8.0).ceil() * n("Height"))
        } else {
            let mut colors = 1.0;
            let mut many = false;
            if name == "colorimage" {
                colors = self.num()?;
                many = matches!(self.pop()?, Val::Bool(true));
            }
            let mut source = self.pop()?;
            if many {
                for _ in 1..colors as usize {
                    source = self.pop()?;
                }
            }
            self.pop()?;
            let bits = match self.pop()? {
                Val::Num(b) => b,
                _ => 1.0,
            };
            let [w, h] = self.nums()?;
            (source, (w * bits * colors / 8.0).ceil() * h)
        };
        match source {
            Val::File(kind) => {
                if kind.is_empty() {
                    self.x.i = (self.x.i + 1 + bytes.clamp(0.0, 1e10) as usize).min(self.x.d.len());
                } else {
                    self.skip_data(&kind);
                }
                Ok(())
            }
            p @ Val::Proc(_) => {
                // Ask for data until the picture is full, as a printer does.
                let mut got = 0.0;
                while got < bytes {
                    self.exec(&p)?;
                    let n = if let Val::Text(t) = self.pop()? { t.borrow().len() } else { 0 };
                    if n == 0 || self.x.i >= self.x.d.len() {
                        break;
                    }
                    got += n as f64;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    /// Jumps to the end of packed data.
    fn skip_data(&mut self, kind: &str) {
        self.drained = true;
        match kind {
            "ASCII85Decode" => self.skip_to(b"~>"),
            "ASCIIHexDecode" => self.skip_to(b">"),
            "" => self.x.i = self.x.d.len(),
            // Raw data has no end mark, but well-made files have a comment behind it.
            _ => self.skip_to(b"%%EndData"),
        }
    }
    /// Fills a text with data from the file. False when the file ends too early.
    fn read_data(&mut self, t: &Rc<RefCell<Vec<u8>>>, hex: bool) -> bool {
        let mut t = t.borrow_mut();
        if !hex {
            let from = (self.x.i + 1).min(self.x.d.len());
            let to = (from + t.len()).min(self.x.d.len());
            t[..to - from].copy_from_slice(&self.x.d[from..to]);
            // The next read goes on right here, without a gap.
            self.x.i = to.saturating_sub(1).max(self.x.i);
            return to - from == t.len();
        }
        for byte in t.iter_mut() {
            let mut v = 0;
            for _ in 0..2 {
                let digit = loop {
                    let Some(c) = self.x.d.get(self.x.i) else { return false };
                    self.x.i += 1;
                    if let Some(d) = (*c as char).to_digit(16) {
                        break d;
                    }
                };
                v = v * 16 + digit;
            }
            *byte = v as u8;
        }
        true
    }

    // ----- Illustrator

    /// The short words of Illustrator files. Small letters close the path first, but not for
    /// lines and curves, where they only mean a smooth point.
    fn illustrator_word(&mut self, name: &str) -> Option<Done> {
        let mut go = || -> Result<bool, Halt> {
            match name {
                "m" | "mo" => {
                    let [x, y] = self.nums()?;
                    self.g.path.clear();
                    self.move_to(self.g.m.apply(pt(x, y)));
                }
                "l" | "L" | "li" => {
                    let [x, y] = self.nums()?;
                    self.line_to(self.g.m.apply(pt(x, y)))?;
                }
                "c" | "C" | "cv" => {
                    let v: [f64; 6] = self.nums()?;
                    self.curve_to([pt(v[0], v[1]), pt(v[2], v[3]), pt(v[4], v[5])].map(|p| self.g.m.apply(p)))?;
                }
                "v" | "V" => {
                    let v: [f64; 4] = self.nums()?;
                    let a = self.g.at.ok_or(Halt::Stop)?;
                    self.curve_to([a, self.g.m.apply(pt(v[0], v[1])), self.g.m.apply(pt(v[2], v[3]))])?;
                }
                "y" | "Y" => {
                    let v: [f64; 4] = self.nums()?;
                    let q = self.g.m.apply(pt(v[2], v[3]));
                    self.curve_to([self.g.m.apply(pt(v[0], v[1])), q, q])?;
                }
                "cp" | "h" => self.close(),
                "s" | "b" => {
                    self.close();
                    self.paint(true);
                }
                "S" | "B" | "@" => self.paint(true),
                "f" => {
                    self.close();
                    self.paint(false);
                }
                "F" | "ef" => self.paint(false),
                "n" | "N" | "h*" | "clp" => {
                    self.g.path.clear();
                }
                "d" => {
                    self.num()?;
                    if let Val::List(l) = self.pop()? {
                        self.g.look.dashed = !l.borrow().is_empty();
                    }
                }
                // Capital letters set the colour of lines, small ones that of areas.
                "G" => {
                    let g = self.num()?;
                    self.color(None, Some([byte(g); 3]));
                }
                "K" => {
                    let [c, m, y, k] = self.nums()?;
                    self.color(None, Some(cmyk(c, m, y, k)));
                }
                "XA" => {
                    let c: [f64; 3] = self.nums()?;
                    self.color(None, Some(c.map(byte)));
                }
                "X" => {
                    self.num()?;
                    let ink = self.name()?;
                    let [c, m, y, k] = self.nums()?;
                    self.color(Some(ink), Some(cmyk(c, m, y, k)));
                }
                "Lb" => self.layers.push(String::new()),
                "Ln" => {
                    let n = self.name()?;
                    if let Some(l) = self.layers.last_mut() {
                        *l = n
                    }
                }
                "LB" => {
                    self.layers.pop();
                }
                "Tx" | "Tj" | "TX" => self.sink.skip("text"),
                "XI" => self.sink.skip("picture"),
                _ => return Ok(false),
            }
            Ok(true)
        };
        match go() {
            Ok(true) => Some(Ok(())),
            Ok(false) => None,
            // A word with too few values in front of it: leave it out.
            Err(_) => Some(Ok(())),
        }
    }
}

fn font() -> Val {
    let box_ = list([0.0, 0.0, 1.0, 1.0].map(Val::Num).to_vec());
    let entries = [("FontType", Val::Num(1.0)), ("FontMatrix", matrix(&Xf::scale(0.001, 0.001))), ("FontBBox", box_)];
    Val::Dict(Rc::new(RefCell::new(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())))
}

fn key(v: &Val) -> Option<String> {
    Some(match v {
        Val::Name(n) | Val::Do(n) => n.to_string(),
        Val::Text(t) => String::from_utf8_lossy(&t.borrow()).into_owned(),
        Val::Num(n) => n.to_string(),
        Val::Bool(b) => b.to_string(),
        _ => return None,
    })
}

fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Num(a), Val::Num(b)) => a == b,
        (Val::Bool(a), Val::Bool(b)) => a == b,
        (Val::Null, Val::Null) | (Val::Mark, Val::Mark) => true,
        (Val::Name(_) | Val::Do(_) | Val::Text(_), Val::Name(_) | Val::Do(_) | Val::Text(_)) => key(a) == key(b),
        (Val::List(a) | Val::Proc(a), Val::List(b) | Val::Proc(b)) => Rc::ptr_eq(a, b),
        (Val::Dict(a), Val::Dict(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

/// `12`, `-.5`, `1e3` and numbers in another base such as `16#FF`.
fn number(s: &str) -> Option<f64> {
    if let Some((base, digits)) = s.split_once('#') {
        let base = base.parse().ok().filter(|b| (2..=36).contains(b))?;
        return i64::from_str_radix(digits, base).ok().map(|v| v as f64);
    }
    if s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.')) {
        s.parse().ok().filter(|v: &f64| v.is_finite())
    } else {
        None
    }
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn hsb(h: f64, s: f64, b: f64) -> [u8; 3] {
    let part = |n: f64| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        byte(b - b * s * k.min(4.0 - k).clamp(0.0, 1.0))
    };
    [part(5.0), part(3.0), part(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_model::style::*;

    fn lines(ps: &str) -> Vec<(u16, Curve)> {
        let all = read(format!("%!PS\n{ps}").as_bytes(), Some(1.0)).unwrap();
        all.objects.iter().map(|o| (o.style, *o.as_curve().unwrap())).collect()
    }

    #[test]
    fn small_programs_run() {
        let v = lines(
            "/box { 4 dict begin /h exch def /w exch def newpath 0 0 moveto w 0 rlineto 0 h rlineto w neg 0 rlineto closepath end } bind def \
                       1 0 0 setrgbcolor 10 20 translate 2 dup scale 5 6 box stroke 0 0 1 setrgbcolor 3 { 0 0 moveto 1 1 lineto stroke 5 0 translate } repeat",
        );
        assert_eq!(v.len(), 7);
        assert_eq!(v[0].0, CUTTING);
        assert!(v[1].1.end().near(pt(20.0, 32.0), 1e-9), "{v:?}");
        assert_eq!(v[6].0, CREASING);
        assert!(v[6].1.start().near(pt(30.0, 20.0), 1e-9));
    }

    #[test]
    fn choices_loops_and_errors() {
        let v = lines("1 0 0 setrgbcolor 0 2 6 { dup 4 eq { pop exit } if 0 moveto 0 10 rlineto stroke } for \
                       (9 9 moveto 20 9 lineto) cvx exec stroke { undefinedword } stopped { 50 0 moveto 60 0 lineto stroke } if nonsense 70 0 moveto 80 0 lineto stroke");
        assert_eq!(v.len(), 5);
    }

    #[test]
    fn arcs_and_named_inks() {
        let v = lines("[/Separation (Crease) /DeviceCMYK {pop 0 0 0 1}] setcolorspace 1 setcolor newpath 10 10 5 0 90 arc stroke 0 0 moveto 10 0 10 10 3 arcto 4 {pop} repeat stroke");
        assert!(v.iter().all(|c| c.0 == CREASING));
        assert!(matches!(v[0].1, Curve::Arc { r, sweep, .. } if (r - 5.0).abs() < 1e-9 && sweep > 1.5));
        assert!(v[2].1.end().near(pt(10.0, 3.0), 1e-9), "{v:?}");
    }

    #[test]
    fn pictures_are_read_past() {
        let v = lines("/s 2 string def gsave 4 4 8 [4 0 0 4 0 0] { currentfile s readhexstring pop } image\n00112233445566778899aabbccddeeff\ngrestore 0 0 moveto 9 0 lineto stroke");
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn old_illustrator_files() {
        let ai = "%!PS-Adobe-3.0\n%%Creator: Adobe Illustrator(R) 8.0\n%%EndProlog\n%%BeginSetup\nAdobe_level2_AI5 /initialize get exec\n%%EndSetup\n\
                  1 1 1 1 0 0 0 79 128 255 Lb\n(Crease lines) Ln\n0 A\n0 0 0 1 K\n1 w\n0 0 m\n72 0 L\nS\nLB\n\
                  1 1 1 1 0 0 1 255 0 0 Lb\n(Layer 2) Ln\n0 1 1 0 K\n0 0 m\n0 72 l\n72 72 L\ns\nLB\n%%Trailer\n";
        let r = read(ai.as_bytes(), None).unwrap();
        let styles: Vec<u16> = r.objects.iter().map(|o| o.style).collect();
        assert_eq!(styles, [CREASING, CUTTING, CUTTING, CUTTING]);
        assert!(r.objects[0].as_curve().unwrap().end().near(pt(25.4, 0.0), 1e-9));
    }

    #[test]
    fn endless_programs_end() {
        assert!(read(b"%! { 1 pop } loop", None).is_err());
        assert!(read(b"%! /a { a } def a a [", None).is_err());
    }
}
