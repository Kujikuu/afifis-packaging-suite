//! Shows what the search makes of a description: `cargo run -p tayya-library --example describe "علبة عطر"`.
use tayya_library::Wish;

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let file = given.first().and_then(|f| std::fs::read_to_string(f).ok());
    for text in file.map_or(given, |f| f.lines().map(String::from).collect()) {
        let w = Wish::read(&text);
        let names: Vec<_> = w.found.iter().map(|e| e.english).collect();
        println!("\n{text}\n   {names:?} x{} {:?} written {} rest {:?}", w.count, w.size, w.written, w.rest);
        let list = w.designs();
        for d in list.iter().take(5) {
            println!("   {}  {} / {}", d.code, d.title, d.everyday());
        }
        println!("   {} designs", list.len());
    }
}
