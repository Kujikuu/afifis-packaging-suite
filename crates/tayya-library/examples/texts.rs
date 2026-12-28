//! Prints every text of the library that a person can read, one on a line, to check translations.
use std::collections::BTreeSet;
fn main() {
    let mut out: BTreeSet<&str> = BTreeSet::new();
    for d in tayya_library::designs() {
        out.extend([d.title.as_str(), &d.note, d.everyday()]);
        out.extend(d.folder.split('/'));
    }
    for c in tayya_library::components() {
        out.extend([c.title.as_str(), &c.note]);
        out.extend(c.folder.split('/'));
        out.extend(c.params.iter().flat_map(|p| [p.note.as_str(), &p.group]));
        out.extend(c.source.lines().filter_map(|l| l.strip_prefix("panel ")?.splitn(3, ' ').nth(2)));
    }
    for u in tayya_library::USES {
        out.extend([u.name, u.words]);
    }
    for t in out {
        println!("{t}");
    }
}
