//! Prints the main sizes of designs: `cargo run --example sizes -- "FEFCO 0201" "RB 101"`
use tayya_library::*;
use tayya_model::project::DefCache;

fn main() {
    for code in std::env::args().skip(1) {
        let Some(d) = designs().iter().find(|d| d.code == code) else { continue };
        let m = materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap_or_default();
        let (p, id) = open_design(d, m);
        let ev = p.evaluate(id, &mut DefCache::default());
        println!("{} {}  ({} pieces) {}", d.code, d.title, d.pieces, d.note);
        for (r, v) in p.params.rows.iter().zip(&ev.rows).filter(|r| r.0.group == "Main") {
            println!("   {} = {} ({:?}) {}", r.name, r.expr, v.as_ref().ok(), r.note);
        }
    }
}
