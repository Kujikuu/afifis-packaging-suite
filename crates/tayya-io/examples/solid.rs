//! Measures 3D models: `cargo run -p tayya-io --example solid file.step ...`
//! Prints how many triangles there are, the volume, the box around them and how many edges are
//! not shared by exactly two triangles (0 for a closed model).

use std::collections::HashMap;

fn main() {
    for path in std::env::args().skip(1) {
        let Ok(data) = std::fs::read(&path) else { continue };
        let ext = path.rsplit('.').next().unwrap_or("");
        let from = std::time::Instant::now();
        match tayya_io::solid::read(&data, ext) {
            Ok(s) => {
                let (mut lo, mut hi, mut volume) = ([f32::MAX; 3], [f32::MIN; 3], 0.0f64);
                let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
                for t in &s.tris {
                    let [a, b, c] = t.map(|p| p.map(f64::from));
                    volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
                    let key = t.map(|p| p.map(|x| (f64::from(x) * 1000.0).round() as i64));
                    for i in 0..3 {
                        for k in 0..3 {
                            lo[k] = lo[k].min(t[i][k]);
                            hi[k] = hi[k].max(t[i][k]);
                        }
                        let (a, b) = (key[i], key[(i + 1) % 3]);
                        if a != b {
                            *edges.entry(if a < b { (a, b) } else { (b, a) }).or_default() += if a < b { 1 } else { -1 };
                        }
                    }
                }
                if std::env::var("DUMP").is_ok() {
                    for t in &s.tris {
                        println!("{t:?}");
                    }
                }
                let open = edges.values().filter(|n| **n != 0).count();
                println!("{path}\t{}\t{volume:.0}\t{lo:.1?}\t{hi:.1?}\topen {open}\t{:?}", s.tris.len(), from.elapsed());
            }
            Err(e) => println!("{path}\t{e}"),
        }
    }
}
