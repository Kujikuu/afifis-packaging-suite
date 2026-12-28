//! Prints every design: code, folder, title.
fn main() {
    for d in tayya_library::designs() {
        println!("{}\t{}\t{}", d.code, d.folder, d.title);
    }
}
