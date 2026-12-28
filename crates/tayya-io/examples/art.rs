//! Shows how a design is read, and puts it into a PDF: `cargo run -p tayya-io --example art -- design.pdf out-folder`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).expect("the file opens");
    let start = std::time::Instant::now();
    let art = match tayya_io::art::read(&data, a[1].rsplit('.').next().unwrap_or(""), "design") {
        Ok(a) => a,
        Err(e) => return println!("{e}"),
    };
    let p = &art.picture;
    println!(
        "{} pages, {:.2} x {:.2} mm, trim {:?}, {:?} pixels, PNG {} KB, page {} KB, {:?}",
        art.pages,
        p.place.a,
        p.place.d,
        p.master.as_ref().unwrap().trim,
        p.px,
        p.file.len() / 1024,
        p.master.as_ref().unwrap().file.len() / 1024,
        start.elapsed()
    );
    std::fs::write(format!("{}/screen.png", a[2]), p.file.as_slice()).unwrap();
    std::fs::write(format!("{}/page.pdf", a[2]), p.master.as_ref().unwrap().file.as_slice()).unwrap();
}
