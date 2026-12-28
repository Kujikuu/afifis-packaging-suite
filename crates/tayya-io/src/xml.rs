//! A small XML reader, just enough for SVG files. It forgives most mistakes.

#[derive(Clone, Debug, Default)]
pub struct Node {
    /// Without the part before the colon. Empty for a piece of text.
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    /// An attribute, with or without a prefix such as `xlink:`.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name || a.0.rsplit(':').next() == Some(name)).map(|a| a.1.as_str())
    }
    /// All text inside, in order.
    pub fn all_text(&self) -> String {
        self.children.iter().fold(self.text.clone(), |s, c| s + &c.all_text())
    }
}

const TOO_DEEP: usize = 400;

pub fn parse(src: &str) -> Result<Node, String> {
    let mut stack = vec![Node::default()];
    let mut rest = src;
    while let Some(i) = rest.find('<') {
        add_text(&mut stack, &rest[..i], true);
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |n| &r[n + 3..]);
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let n = r.find("]]>").unwrap_or(r.len());
            add_text(&mut stack, &r[..n], false);
            rest = r.get(n + 3..).unwrap_or("");
        } else if rest.starts_with("<!") {
            rest = &rest[declaration_end(rest)..];
        } else if rest.starts_with("<?") {
            rest = rest.find("?>").map_or("", |n| &rest[n + 2..]);
        } else {
            let end = tag_end(rest).ok_or("The file ends in the middle of a tag")?;
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some(name) = tag.strip_prefix('/') {
                close(&mut stack, local(name.trim()));
            } else {
                let empty = tag.ends_with('/');
                stack.push(open(tag.trim_end_matches('/')));
                if stack.len() > TOO_DEEP {
                    return Err("The file has too many groups inside each other".into());
                }
                if empty {
                    pop(&mut stack);
                }
            }
        }
    }
    while stack.len() > 1 {
        pop(&mut stack);
    }
    Ok(stack.remove(0))
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn pop(stack: &mut Vec<Node>) {
    if stack.len() > 1 {
        if let Some(n) = stack.pop() {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(n);
            }
        }
    }
}

/// Closes the named element and everything left open inside it.
fn close(stack: &mut Vec<Node>, name: &str) {
    if let Some(i) = stack.iter().rposition(|n| n.name == name) {
        while stack.len() > i.max(1) {
            pop(stack);
        }
    }
}

fn add_text(stack: &mut [Node], text: &str, escaped: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(n) = stack.last_mut() {
        n.children.push(Node { text: if escaped { unescape(text) } else { text.into() }, ..Default::default() });
    }
}

/// End of `<!DOCTYPE ...>`, which can hold a list in square brackets.
fn declaration_end(s: &str) -> usize {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            '>' if depth <= 0 => return i + 1,
            _ => {}
        }
    }
    s.len()
}

/// The `>` that ends a tag, not one inside quotes.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    None
}

fn open(tag: &str) -> Node {
    let tag = tag.trim();
    let end = tag.find(char::is_whitespace).unwrap_or(tag.len());
    let mut n = Node { name: local(&tag[..end]).into(), ..Default::default() };
    let mut rest = tag[end..].trim_start();
    while let Some(i) = rest.find('=') {
        let key = rest[..i].trim();
        let value = rest[i + 1..].trim_start();
        let Some(q) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        let Some(end) = value[1..].find(q) else { break };
        n.attrs.push((key.into(), unescape(&value[1..end + 1])));
        rest = value[end + 2..].trim_start();
    }
    n
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let known = rest.find(';').filter(|n| *n < 12).and_then(|n| {
            let c = match &rest[1..n] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                e => {
                    let code = e.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or(e.strip_prefix('#').map(str::parse))?.ok()?;
                    char::from_u32(code)?
                }
            };
            Some((c, n + 1))
        });
        let (c, n) = known.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[n..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_tags_text_and_entities() {
        let n = parse("<?xml?><!DOCTYPE svg [<!ENTITY a \"b>\">]><s:svg a='1>2'><g x:label=\"A&amp;B\"><!-- <no> --><t>a&#233;<b/>c</t></g></s:svg>").unwrap();
        let svg = &n.children[0];
        assert_eq!((svg.name.as_str(), svg.attr("a")), ("svg", Some("1>2")));
        assert_eq!(svg.children[0].attr("label"), Some("A&B"));
        assert_eq!(svg.children[0].children[0].all_text(), "aéc");
    }

    #[test]
    fn broken_files_do_not_panic() {
        for s in ["<", "<a", "<a b=", "<a b=\"", "</a>", "<a><b></a>", "&&&;<é='", "<![CDATA[", "<!--", "<a b='&#xffffffff;'/>"] {
            let _ = parse(s);
        }
    }
}
