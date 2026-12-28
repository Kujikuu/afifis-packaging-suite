//! Prints what an import finds in a file: `cargo run -p tayya-io --example look -- drawing.wmf`
fn main() {
    let path = std::env::args().nth(1).expect("the path of a drawing");
    let data = std::fs::read(&path).expect("the file opens");
    let f = tayya_io::Format::from_ext(path.rsplit('.').next().unwrap_or("")).expect("a known kind of file");
    match tayya_io::import(&data, f, None) {
        Err(e) => println!("{e}"),
        Ok(i) => {
            let all = i.objects.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
            println!("{} objects, {:.2} x {:.2} mm, {:?}", i.objects.len(), all.w(), all.h(), i.notes);
            for o in i.objects.iter().take(40) {
                println!("{} {:?}", o.style, o.geom);
            }
        }
    }
}
