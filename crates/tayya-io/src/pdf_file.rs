//! The inside of a PDF file: its objects, where they are, and how they are packed.

use flate2::read::{DeflateDecoder, ZlibDecoder};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

/// No unpacked piece may be larger than this, or a tiny file could fill the memory.
const MAX_STREAM: u64 = 400 << 20;
const TOO_DEEP: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub enum Obj {
    Null,
    Bool(bool),
    Num(f64),
    Text(Vec<u8>),
    Name(String),
    List(Vec<Obj>),
    Dict(Rc<Dict>),
    /// The dictionary and where its bytes are in the file.
    Stream(Rc<Dict>, usize, usize),
    Ref(u32),
    /// Anything else: an operator in a page.
    Word(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict(HashMap<String, Obj>);

impl Dict {
    /// The entry as it stands, or `Null`.
    pub fn raw(&self, key: &str) -> &Obj {
        self.0.get(key).unwrap_or(&Obj::Null)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Obj)> {
        self.0.iter()
    }
}

impl Obj {
    pub fn num(&self) -> Option<f64> {
        if let Obj::Num(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    pub fn name(&self) -> &str {
        if let Obj::Name(n) = self {
            n
        } else {
            ""
        }
    }
    pub fn list(&self) -> &[Obj] {
        if let Obj::List(l) = self {
            l
        } else {
            &[]
        }
    }
    /// The dictionary of a dictionary or a stream; empty for everything else.
    pub fn dict(&self) -> Rc<Dict> {
        match self {
            Obj::Dict(d) | Obj::Stream(d, ..) => d.clone(),
            _ => Rc::default(),
        }
    }
    /// Text as people read it.
    pub fn text(&self) -> String {
        let Obj::Text(b) = self else { return self.name().to_string() };
        if let Some(b) = b.strip_prefix(&[0xFE, 0xFF]) {
            let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            return String::from_utf16_lossy(&units);
        }
        match std::str::from_utf8(b) {
            Ok(s) => s.trim_start_matches('\u{feff}').into(),
            Err(_) => b.iter().map(|c| *c as char).collect(),
        }
    }
}

/// Reads objects one after the other. Works for whole files and for page contents.
pub struct Lexer<'a> {
    pub d: &'a [u8],
    pub i: usize,
}

fn is_space(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}
fn is_mark(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl<'a> Lexer<'a> {
    pub fn new(d: &'a [u8], i: usize) -> Lexer<'a> {
        Lexer { d, i }
    }
    fn at(&self, k: usize) -> u8 {
        self.d.get(self.i + k).copied().unwrap_or(0)
    }
    pub fn skip_space(&mut self) {
        while self.i < self.d.len() {
            if is_space(self.d[self.i]) {
                self.i += 1;
            } else if self.d[self.i] == b'%' {
                while self.i < self.d.len() && !matches!(self.d[self.i], 10 | 13) {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }
    /// The next object, or `None` at the end.
    pub fn next(&mut self) -> Option<Obj> {
        self.item(0)
    }

    fn item(&mut self, depth: usize) -> Option<Obj> {
        self.skip_space();
        if self.i >= self.d.len() || depth > TOO_DEEP {
            return None;
        }
        match self.at(0) {
            b'/' => {
                self.i += 1;
                Some(Obj::Name(self.name()))
            }
            b'(' => Some(Obj::Text(self.string())),
            b'<' if self.at(1) == b'<' => {
                self.i += 2;
                Some(self.dict(depth))
            }
            b'<' => Some(Obj::Text(self.hex())),
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.skip_space();
                    if self.at(0) == b']' {
                        self.i += 1;
                        break;
                    }
                    match self.item(depth + 1) {
                        Some(o) => self.push(&mut v, o),
                        None => break,
                    }
                }
                Some(Obj::List(v))
            }
            c if is_mark(c) => {
                self.i += 1;
                Some(Obj::Word((c as char).to_string()))
            }
            _ => {
                let start = self.i;
                while self.i < self.d.len() && !is_space(self.d[self.i]) && !is_mark(self.d[self.i]) {
                    self.i += 1;
                }
                Some(word(&self.d[start..self.i]))
            }
        }
    }

    /// Adds an object to a list. `12 0 R` arrives in three parts and becomes one.
    fn push(&self, v: &mut Vec<Obj>, o: Obj) {
        if o == Obj::Word("R".into()) {
            if let [.., Obj::Num(n), Obj::Num(_)] = v[..] {
                v.truncate(v.len() - 2);
                v.push(Obj::Ref(n as u32));
                return;
            }
        }
        v.push(o);
    }

    fn dict(&mut self, depth: usize) -> Obj {
        let mut v = Vec::new();
        loop {
            self.skip_space();
            if self.at(0) == b'>' {
                self.i += if self.at(1) == b'>' { 2 } else { 1 };
                break;
            }
            match self.item(depth + 1) {
                Some(o) => self.push(&mut v, o),
                None => break,
            }
        }
        let mut map = HashMap::new();
        let mut it = v.into_iter();
        while let (Some(k), Some(o)) = (it.next(), it.next()) {
            if let Obj::Name(k) = k {
                map.insert(k, o);
            }
        }
        Obj::Dict(Rc::new(Dict(map)))
    }

    fn name(&mut self) -> String {
        let mut b = Vec::new();
        while self.i < self.d.len() && !is_space(self.d[self.i]) && !is_mark(self.d[self.i]) {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (b'#', Some(h), Some(l)) = (self.at(0), hex(self.at(1)), hex(self.at(2))) {
                b.push((h * 16 + l) as u8);
                self.i += 3;
            } else {
                b.push(self.at(0));
                self.i += 1;
            }
        }
        String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|c| *c as char).collect())
    }

    pub fn string(&mut self) -> Vec<u8> {
        self.i += 1;
        let (mut out, mut depth) = (Vec::new(), 1);
        while self.i < self.d.len() {
            let c = self.d[self.i];
            self.i += 1;
            match c {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let e = self.at(0);
                    self.i += 1;
                    match e {
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'0'..=b'7' => {
                            let mut v = u32::from(e - b'0');
                            for _ in 0..2 {
                                if matches!(self.at(0), b'0'..=b'7') {
                                    v = v * 8 + u32::from(self.at(0) - b'0');
                                    self.i += 1;
                                }
                            }
                            out.push(v as u8);
                        }
                        13 => self.i += usize::from(self.at(0) == 10),
                        10 => {}
                        _ => out.push(e),
                    }
                    continue;
                }
                _ => {}
            }
            out.push(c);
        }
        out
    }

    pub fn hex(&mut self) -> Vec<u8> {
        self.i += 1;
        let mut digits = Vec::new();
        while self.i < self.d.len() && self.d[self.i] != b'>' {
            digits.extend((self.d[self.i] as char).to_digit(16).map(|v| v as u8));
            self.i += 1;
        }
        self.i += 1;
        digits.chunks(2).map(|c| c[0] * 16 + c.get(1).copied().unwrap_or(0)).collect()
    }
}

fn word(b: &[u8]) -> Obj {
    let s = String::from_utf8_lossy(b);
    if matches!(b.first(), Some(b'0'..=b'9' | b'+' | b'-' | b'.')) {
        if let Ok(v) = s.parse::<f64>() {
            return Obj::Num(v);
        }
        // Some programs write "--5" or "1.2-3". Take what can be read.
        let t = s.trim_start_matches('-');
        let end = t.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(t.len());
        if let Ok(v) = t[..end].parse::<f64>() {
            return Obj::Num(if s.starts_with('-') { -v } else { v });
        }
    }
    match s.as_ref() {
        "null" => Obj::Null,
        "true" => Obj::Bool(true),
        "false" => Obj::Bool(false),
        _ => Obj::Word(s.into_owned()),
    }
}

#[derive(Clone, Copy)]
enum Place {
    At(usize),
    /// Inside a packed stream: which one, and the how-many-eth object in it.
    In(u32, usize),
}

/// A stream that holds many small objects.
struct Pack {
    data: Vec<u8>,
    /// Number of each object and where it starts in `data`.
    index: Vec<(u32, usize)>,
}

pub struct File<'a> {
    d: &'a [u8],
    places: HashMap<u32, Place>,
    cache: HashMap<u32, Obj>,
    packs: HashMap<u32, Rc<Pack>>,
    busy: HashSet<u32>,
    trailer: HashMap<String, Obj>,
    /// Found while looking through a damaged file, for when the list of pages is gone.
    loose_page: Option<u32>,
}

impl<'a> File<'a> {
    pub fn open(d: &'a [u8]) -> Result<File<'a>, String> {
        let mut f =
            File { d, places: HashMap::new(), cache: HashMap::new(), packs: HashMap::new(), busy: HashSet::new(), trailer: HashMap::new(), loose_page: None };
        f.read_tables();
        if !f.has_pages() {
            f.rebuild();
        }
        // Say it clearly before anything else goes wrong because of it.
        if f.trailer.get("Encrypt").is_some_and(|e| *e != Obj::Null) {
            return Err("This file is protected with a password or permissions. Save it without protection and import that.".into());
        }
        if !f.has_pages() && f.loose_page.is_none() {
            return Err("This PDF is damaged and has no pages that can be read".into());
        }
        Ok(f)
    }

    fn has_pages(&mut self) -> bool {
        let root = self.root();
        !self.get(root.raw("Pages")).dict().0.is_empty()
    }
    pub fn loose_page(&self) -> Option<u32> {
        self.loose_page
    }
    pub fn root(&mut self) -> Rc<Dict> {
        let r = self.trailer.get("Root").cloned().unwrap_or(Obj::Null);
        self.get(&r).dict()
    }

    /// Follows the tables from the end of the file back to its beginning.
    fn read_tables(&mut self) {
        let tail = self.d.len().saturating_sub(2048);
        let Some(i) = find_last(&self.d[tail..], b"startxref") else { return };
        let mut next = Lexer::new(self.d, tail + i + 9).next().and_then(|o| o.num());
        // Some files have other bytes in front of the header, and count from the header.
        let shift = find(&self.d[..self.d.len().min(1024)], b"%PDF-").unwrap_or(0);
        let mut seen = HashSet::new();
        while let Some(at) = next.take() {
            let at = at.max(0.0) as usize;
            if !seen.insert(at) {
                return;
            }
            let Some(table) = self.table(at).or_else(|| if shift > 0 { self.table(at + shift) } else { None }) else { return };
            if let Some(also) = table.raw("XRefStm").num() {
                self.table(also.max(0.0) as usize);
            }
            next = table.raw("Prev").num();
            for (k, v) in table.iter() {
                self.trailer.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }

    /// Reads one table, old style or packed. Entries that are known already are newer and stay.
    fn table(&mut self, at: usize) -> Option<Rc<Dict>> {
        let mut x = Lexer::new(self.d, at);
        x.skip_space();
        if !self.d.get(x.i..)?.starts_with(b"xref") {
            return self.packed_table(at);
        }
        x.i += 4;
        loop {
            match x.next()? {
                Obj::Num(first) => {
                    let count = x.next()?.num()?;
                    for n in 0..count.max(0.0) as u32 {
                        let (Obj::Num(offset), Obj::Num(_), Obj::Word(kind)) = (x.next()?, x.next()?, x.next()?) else { return None };
                        if kind == "n" {
                            self.places.entry(first as u32 + n).or_insert(Place::At(offset as usize));
                        }
                    }
                }
                Obj::Word(w) if w == "trailer" => return Some(x.next()?.dict()),
                _ => return None,
            }
        }
    }

    fn packed_table(&mut self, at: usize) -> Option<Rc<Dict>> {
        let s = self.object_at(at, None)?;
        let d = s.dict();
        let data = self.unpack(&s);
        let w: Vec<usize> = d.raw("W").list().iter().map(|v| v.num().unwrap_or(0.0).clamp(0.0, 8.0) as usize).collect();
        let [w0, w1, w2] = w[..] else { return None };
        let size = d.raw("Size").num().unwrap_or(0.0);
        let ranges: Vec<f64> = match d.raw("Index").list() {
            [] => vec![0.0, size],
            l => l.iter().filter_map(Obj::num).collect(),
        };
        let numbers = ranges.as_chunks::<2>().0.iter().flat_map(|r| (0..r[1].max(0.0) as u32).map(move |k| r[0] as u32 + k));
        let value = |b: &[u8]| b.iter().fold(0usize, |v, c| v.wrapping_shl(8) | usize::from(*c));
        for (n, row) in numbers.zip(data.chunks_exact((w0 + w1 + w2).max(1))) {
            let kind = if w0 == 0 { 1 } else { value(&row[..w0]) };
            let (a, b) = (value(&row[w0..w0 + w1]), value(&row[w0 + w1..]));
            let place = match kind {
                1 => Place::At(a),
                2 => Place::In(a as u32, b),
                _ => continue,
            };
            self.places.entry(n).or_insert(place);
        }
        Some(d)
    }

    /// For damaged files: looks for every "12 0 obj" and works without the tables.
    fn rebuild(&mut self) {
        self.places.clear();
        self.cache.clear();
        self.packs.clear();
        let mut packs = Vec::new();
        let mut i = 0;
        while let Some(n) = find(&self.d[i..], b"obj") {
            let at = i + n;
            i = at + 3;
            let Some((number, start)) = number_before(self.d, at) else { continue };
            self.places.insert(number, Place::At(start));
            if let Some(o) = self.object_at(start, None) {
                let d = o.dict();
                match d.raw("Type").name() {
                    "ObjStm" => packs.push(number),
                    "Page" => {
                        self.loose_page.get_or_insert(number);
                    }
                    "Catalog" => {
                        self.trailer.insert("Root".into(), Obj::Ref(number));
                    }
                    "XRef" if *d.raw("Encrypt") != Obj::Null => {
                        self.trailer.insert("Encrypt".into(), d.raw("Encrypt").clone());
                    }
                    _ => {}
                }
                if let Obj::Stream(_, _, end) = o {
                    i = i.max(end);
                }
            }
        }
        let mut i = 0;
        while let Some(n) = find(&self.d[i..], b"trailer") {
            i += n + 7;
            if let Some(o) = Lexer::new(self.d, i).next() {
                for (k, v) in o.dict().iter() {
                    self.trailer.insert(k.clone(), v.clone());
                }
            }
        }
        for p in packs {
            let Some(pack) = self.pack(p) else { continue };
            for (k, (number, at)) in pack.index.iter().enumerate() {
                self.places.entry(*number).or_insert(Place::In(p, k));
                let o = Lexer::new(&pack.data, *at).next().unwrap_or(Obj::Null);
                match o.dict().raw("Type").name() {
                    "Page" => {
                        self.loose_page.get_or_insert(*number);
                    }
                    "Catalog" => {
                        self.trailer.insert("Root".into(), Obj::Ref(*number));
                    }
                    _ => {}
                }
            }
        }
    }

    /// The object behind a reference. Everything else is returned as it is.
    pub fn get(&mut self, o: &Obj) -> Obj {
        let Obj::Ref(n) = *o else { return o.clone() };
        if let Some(o) = self.cache.get(&n) {
            return o.clone();
        }
        // An object that needs itself to be read is broken.
        if !self.busy.insert(n) {
            return Obj::Null;
        }
        let found = match self.places.get(&n).copied() {
            Some(Place::At(at)) => self.object_at(at, Some(n)),
            Some(Place::In(pack, k)) => self.pack(pack).and_then(|p| Lexer::new(&p.data, p.index.get(k)?.1).next()),
            None => None,
        };
        let found = match found {
            Some(r @ Obj::Ref(_)) => self.get(&r),
            Some(o) => o,
            None => Obj::Null,
        };
        self.busy.remove(&n);
        self.cache.insert(n, found.clone());
        found
    }
    pub fn entry(&mut self, d: &Dict, key: &str) -> Obj {
        self.get(d.raw(key))
    }

    /// Reads "12 0 obj ..." at a place in the file. The number is checked when it is given.
    fn object_at(&mut self, at: usize, number: Option<u32>) -> Option<Obj> {
        if at >= self.d.len() {
            return None;
        }
        let mut x = Lexer::new(self.d, at);
        let n = x.next()?.num()?;
        x.next()?.num()?;
        if x.next()? != Obj::Word("obj".into()) || number.is_some_and(|k| f64::from(k) != n) {
            return None;
        }
        let mut parts = Vec::new();
        while parts.len() < 4 {
            match x.next() {
                Some(Obj::Word(w)) if w == "stream" => break,
                Some(Obj::Word(w)) if w == "endobj" => return parts.into_iter().next(),
                Some(o) => x.push(&mut parts, o),
                None => return parts.into_iter().next(),
            }
        }
        let d = match parts.into_iter().next()? {
            Obj::Dict(d) => d,
            o => return Some(o),
        };
        if self.d[x.i - 6..x.i] != *b"stream" {
            return Some(Obj::Dict(d));
        }
        let start = match self.d.get(x.i..)? {
            [13, 10, ..] => x.i + 2,
            [13 | 10, ..] => x.i + 1,
            _ => x.i,
        };
        // Trust the length only when the stream really ends there.
        let length = self.get(d.raw("Length")).num().map(|v| start + v.max(0.0) as usize);
        let good = length.filter(|e| {
            *e <= self.d.len() && {
                let mut y = Lexer::new(self.d, *e);
                y.skip_space();
                self.d[y.i..].starts_with(b"endstream")
            }
        });
        let end = good.or_else(|| find(&self.d[start..], b"endstream").map(|n| start + n)).unwrap_or(self.d.len());
        Some(Obj::Stream(d, start, end))
    }

    fn pack(&mut self, n: u32) -> Option<Rc<Pack>> {
        if let Some(p) = self.packs.get(&n) {
            return Some(p.clone());
        }
        let s = self.get(&Obj::Ref(n));
        let d = s.dict();
        let first = self.entry(&d, "First").num()? as usize;
        let count = self.entry(&d, "N").num()?.clamp(0.0, 1e7) as usize;
        let data = self.unpack(&s);
        let mut x = Lexer::new(&data, 0);
        let mut index = Vec::new();
        for _ in 0..count {
            let (Some(Obj::Num(number)), Some(Obj::Num(at))) = (x.next(), x.next()) else { break };
            index.push((number as u32, first + at as usize));
        }
        let p = Rc::new(Pack { data, index });
        self.packs.insert(n, p.clone());
        Some(p)
    }

    /// The bytes of a stream as they stand in the file.
    pub fn packed(&self, s: &Obj) -> &'a [u8] {
        if let Obj::Stream(_, start, end) = s {
            &self.d[*start..*end]
        } else {
            &[]
        }
    }

    /// The bytes of a stream after undoing its packing. Damaged ones give what could be read.
    pub fn unpack(&mut self, s: &Obj) -> Vec<u8> {
        let Obj::Stream(d, start, end) = s else { return vec![] };
        let mut data = self.d[*start..*end].to_vec();
        let as_list = |o: Obj| match o {
            Obj::List(l) => l,
            Obj::Null => vec![],
            o => vec![o],
        };
        let filters = as_list(self.first_entry(d, &["Filter", "F"]));
        let params = as_list(self.first_entry(d, &["DecodeParms", "DP"]));
        for (i, f) in filters.iter().enumerate() {
            let f = self.get(f);
            let p = params.get(i).map(|p| self.get(p)).unwrap_or(Obj::Null).dict();
            data = match f.name() {
                "FlateDecode" | "Fl" => self.predict(inflate(&data), &p),
                "LZWDecode" | "LZW" => {
                    let early = self.entry(&p, "EarlyChange").num() != Some(0.0);
                    self.predict(lzw(&data, early), &p)
                }
                "ASCIIHexDecode" | "AHx" => {
                    let mut b = vec![b'<'];
                    b.extend(&data);
                    Lexer::new(&b, 0).hex()
                }
                "ASCII85Decode" | "A85" => ascii85(&data),
                "RunLengthDecode" | "RL" => run_length(&data),
                // Pictures, which are never looked at.
                _ => return vec![],
            };
        }
        data
    }
    fn first_entry(&mut self, d: &Dict, keys: &[&str]) -> Obj {
        keys.iter().map(|k| self.entry(d, k)).find(|o| *o != Obj::Null).unwrap_or(Obj::Null)
    }

    /// Undoes the step that made rows of numbers easier to pack.
    fn predict(&mut self, data: Vec<u8>, p: &Dict) -> Vec<u8> {
        let mut get = |k: &str, d: usize| self.entry(p, k).num().map_or(d, |v| v.clamp(1.0, 1e6) as usize);
        let (kind, colors, bits, columns) = (get("Predictor", 1), get("Colors", 1).min(64), get("BitsPerComponent", 8).min(32), get("Columns", 1));
        let step = (colors * bits).div_ceil(8);
        let row = (colors * bits * columns).div_ceil(8);
        if kind < 2 {
            return data;
        }
        if kind == 2 {
            let mut data = data;
            if bits == 8 {
                data.chunks_mut(row).for_each(|r| (step..r.len()).for_each(|i| r[i] = r[i].wrapping_add(r[i - step])));
            }
            return data;
        }
        let mut out: Vec<u8> = Vec::with_capacity(data.len());
        let mut above = vec![0u8; row];
        for r in data.chunks(row + 1) {
            let mut now = r[1..].to_vec();
            now.resize(row, 0);
            for i in 0..row {
                let a = if i >= step { now[i - step] } else { 0 };
                let (b, c) = (above[i], if i >= step { above[i - step] } else { 0 });
                now[i] = now[i].wrapping_add(match r[0] {
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => paeth(a, b, c),
                    _ => 0,
                });
            }
            out.extend(&now);
            above = now;
        }
        out
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let far = |v: u8| (p - i32::from(v)).abs();
    if far(a) <= far(b) && far(a) <= far(c) {
        a
    } else if far(b) <= far(c) {
        b
    } else {
        c
    }
}

fn inflate(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = ZlibDecoder::new(d).take(MAX_STREAM).read_to_end(&mut out);
    if out.is_empty() && d.len() > 2 {
        // The first two bytes are sometimes damaged. The rest can still be good.
        let _ = DeflateDecoder::new(&d[2..]).take(MAX_STREAM).read_to_end(&mut out);
    }
    out
}

fn lzw(d: &[u8], early: bool) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // Each entry is a piece of what was written already.
    let mut table: Vec<(usize, usize)> = Vec::new();
    let (mut bits, mut have, mut width) = (0u32, 0, 9);
    let mut last: Option<(usize, usize)> = None;
    for b in d {
        bits = bits << 8 | u32::from(*b);
        have += 8;
        if have < width {
            continue;
        }
        have -= width;
        let code = (bits >> have) as usize & ((1 << width) - 1);
        let start = out.len();
        match code {
            256 => {
                table.clear();
                (width, last) = (9, None);
                continue;
            }
            257 => break,
            0..=255 => out.push(code as u8),
            _ => match (table.get(code - 258).copied(), last) {
                (Some((s, n)), _) => out.extend_from_within(s..s + n),
                (None, Some((s, n))) if code - 258 == table.len() => {
                    out.extend_from_within(s..s + n);
                    out.push(out[s]);
                }
                _ => break,
            },
        }
        // A new entry is the last piece and one letter more, which now follows it in `out`.
        if let Some((s, n)) = last {
            if table.len() < 4096 - 258 {
                table.push((s, n + 1));
            }
        }
        last = Some((start, out.len() - start));
        let next = table.len() + 258 + 1 + usize::from(early);
        width = match next {
            n if n > 2048 => 12,
            n if n > 1024 => 11,
            n if n > 512 => 10,
            _ => 9,
        };
        if out.len() as u64 > MAX_STREAM {
            break;
        }
    }
    out
}

fn ascii85(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut part: Vec<u8> = Vec::new();
    for c in d {
        match c {
            b'z' if part.is_empty() => out.extend([0; 4]),
            b'!'..=b'u' => part.push(c - b'!'),
            b'~' => break,
            _ => {}
        }
        if part.len() == 5 {
            out.extend(part.iter().fold(0u32, |v, c| v.wrapping_mul(85).wrapping_add(u32::from(*c))).to_be_bytes());
            part.clear();
        }
    }
    if part.len() > 1 {
        let n = part.len() - 1;
        part.resize(5, 84);
        out.extend(&part.iter().fold(0u32, |v, c| v.wrapping_mul(85).wrapping_add(u32::from(*c))).to_be_bytes()[..n]);
    }
    out
}

fn run_length(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < d.len() && d[i] != 128 {
        let n = usize::from(d[i]);
        i += 1;
        if n < 128 {
            out.extend(&d[i..(i + n + 1).min(d.len())]);
            i += n + 1;
        } else if let Some(c) = d.get(i) {
            out.extend(std::iter::repeat_n(*c, 257 - n));
            i += 1;
        }
    }
    out
}

pub fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).position(|w| w == what)
}
fn find_last(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).rposition(|w| w == what)
}

/// The "12" of "12 0 obj" and where it starts, when `at` is the place of "obj".
fn number_before(d: &[u8], at: usize) -> Option<(u32, usize)> {
    let mut i = at;
    let mut back = |test: fn(&u8) -> bool| {
        let end = i;
        while i > 0 && test(&d[i - 1]) {
            i -= 1;
        }
        (i, end)
    };
    back(|c| is_space(*c));
    let generation = back(u8::is_ascii_digit);
    let gap = back(|c| is_space(*c));
    let number = back(u8::is_ascii_digit);
    if generation.0 == generation.1 || gap.0 == gap.1 {
        return None;
    }
    Some((std::str::from_utf8(&d[number.0..number.1]).ok()?.parse().ok()?, number.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_object() {
        let o = Lexer::new(b"<< /A#20B [1 -2.5 (a\\(b\\051\\n) <414> 12 0 R true] /C << /D null >> >>", 0).next().unwrap().dict();
        let l = o.raw("A B").list();
        assert_eq!(l.len(), 6);
        assert_eq!(l[2], Obj::Text(b"a(b)\n".to_vec()));
        assert_eq!(l[3], Obj::Text(b"A@".to_vec()));
        assert_eq!(l[4], Obj::Ref(12));
    }

    #[test]
    fn unpacks() {
        assert_eq!(ascii85(b"87cURD]j7BEbo80~>"), b"Hello world!");
        assert_eq!(run_length(&[2, b'a', b'b', b'c', 254, b'x', 128]), b"abcxxx");
        // The example from the PDF description.
        assert_eq!(lzw(&[0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01], true), [45, 45, 45, 45, 45, 65, 45, 45, 45, 66]);
    }
}
