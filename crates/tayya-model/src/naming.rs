//! Names for things that come in twos and fours, so that people can tell them apart:
//! two "Dust flap" become "Dust flap, left" and "Dust flap, right".

use tayya_geom::P2;

/// Adds the place in the drawing to names that are used more than once.
pub fn tell_apart(items: &[(String, P2)]) -> Vec<String> {
    let mut out: Vec<String> = items.iter().map(|i| i.0.clone()).collect();
    for i in 0..items.len() {
        let same: Vec<usize> = (0..items.len()).filter(|&j| items[j].0 == items[i].0).collect();
        if same.len() < 2 || same[0] != i {
            continue;
        }
        let at: Vec<P2> = same.iter().map(|&j| items[j].1).collect();
        for (&j, place) in same.iter().zip(places(&at)) {
            out[j] = format!("{}, {place}", items[j].0);
        }
    }
    out
}

/// A word for each point that no other point has: left, top right, or a number from the left.
fn places(at: &[P2]) -> Vec<String> {
    let span = |f: fn(&P2) -> f64| {
        let (lo, hi) = at.iter().map(f).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        (hi - lo, (hi + lo) / 2.0)
    };
    let ((w, cx), (h, cy)) = (span(|p| p.x), span(|p| p.y));
    let side = |p: &P2| if p.x < cx { "left" } else { "right" };
    let level = |p: &P2| if p.y > cy { "top" } else { "bottom" };
    let tries: [Vec<String>; 2] =
        [at.iter().map(|p| if w >= h { side(p) } else { level(p) }.to_string()).collect(), at.iter().map(|p| format!("{} {}", level(p), side(p))).collect()];
    for t in tries {
        let mut u = t.clone();
        u.sort();
        u.dedup();
        if u.len() == at.len() {
            return t;
        }
    }
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by(|&a, &b| at[a].x.total_cmp(&at[b].x).then(at[b].y.total_cmp(&at[a].y)));
    let mut out = vec![String::new(); at.len()];
    for (n, i) in order.into_iter().enumerate() {
        out[i] = (n + 1).to_string();
    }
    out
}

/// "Dust flap, left" and "Main panel 1" without the part that tells them apart.
pub fn family(name: &str) -> &str {
    name.split(',').next().unwrap_or(name).trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ')
}

/// A few words for a list of names: "Dust flaps", "Lid and glue flap".
pub fn summary(names: &[String]) -> String {
    let mut kinds: Vec<(&str, usize)> = vec![];
    for n in names {
        match kinds.iter_mut().find(|k| k.0 == family(n)) {
            Some(k) => k.1 += 1,
            None => kinds.push((family(n), 1)),
        }
    }
    if let ([_], [one]) = (kinds.as_slice(), names) {
        return one.clone();
    }
    if kinds.len() > 3 {
        return format!("{} panels", names.len());
    }
    let words: Vec<String> = kinds
        .iter()
        .enumerate()
        .map(|(i, (k, n))| {
            let mut w = if *n > 1 { format!("{k}s") } else { k.to_string() };
            if i > 0 {
                w[..1].make_ascii_lowercase();
            }
            w
        })
        .collect();
    match words.as_slice() {
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        _ => words.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::pt;

    fn names(list: &[(&str, f64, f64)]) -> Vec<String> {
        tell_apart(&list.iter().map(|(n, x, y)| (n.to_string(), pt(*x, *y))).collect::<Vec<_>>())
    }

    #[test]
    fn repeated_names_get_their_place() {
        assert_eq!(names(&[("Lid", 0.0, 0.0), ("Flap", 0.0, 0.0), ("Flap", 9.0, 1.0)]), ["Lid", "Flap, left", "Flap, right"]);
        assert_eq!(names(&[("Tab", 0.0, 0.0), ("Tab", 0.0, 9.0), ("Tab", 9.0, 0.0), ("Tab", 9.0, 9.0)])[1], "Tab, top left");
        assert_eq!(names(&[("Row", 5.0, 0.0), ("Row", 0.0, 0.0), ("Row", 9.0, 0.0)]), ["Row, 2", "Row, 1", "Row, 3"]);
    }

    #[test]
    fn lists_become_a_few_words() {
        let s = |v: &[&str]| summary(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(s(&["Dust flap, left", "Dust flap, right"]), "Dust flaps");
        assert_eq!(s(&["Lid", "Dust flap, left", "Dust flap, right"]), "Lid and dust flaps");
        assert_eq!(s(&["Main panel 1"]), "Main panel 1");
        assert_eq!(s(&["Main panel 1", "Main panel 3"]), "Main panels");
    }
}
