//! Reads drawings and says how long each step takes: `time file...`
use std::time::Instant;

fn main() {
    for f in std::env::args().skip(1) {
        let data = std::fs::read(&f).unwrap();
        let format = tayya_io::Format::from_ext(f.rsplit('.').next().unwrap()).unwrap();
        let t = Instant::now();
        let got = tayya_io::import(&data, format, None).unwrap();
        let read = t.elapsed();
        let n = got.objects.len();
        let t = Instant::now();
        let clean = tayya_io::clean_up(got.objects, 0.05);
        println!("{f}: {n} objects in {read:?}, {} after clean up in {:?}", clean.len(), t.elapsed());
    }
}
