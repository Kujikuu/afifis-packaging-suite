//! Reads STEP and IGES models whose exact size and volume are known. The files in `tests/cad` were
//! made for these tests with Open CASCADE. A name that ends in `_f` holds loose surfaces, not a solid.

use std::collections::HashMap;
use tayya_io::solid;

/// Name, volume in mm³, and the corners of the box around it.
const MODELS: &[(&str, f64, [f64; 3], [f64; 3])] = &[
    ("bottle.step", 464535.36, [-32.76, -32.76, 0.0], [32.76, 32.76, 190.0]),
    ("bottle.igs", 464535.36, [-32.76, -32.76, 0.0], [32.76, 32.76, 190.0]),
    ("bottle_f.igs", 464535.36, [-32.76, -32.76, 0.0], [32.76, 32.76, 190.0]),
    ("torus.step", 37899.28, [-38.0, -38.0, -8.0], [38.0, 38.0, 8.0]),
    ("torus.igs", 37899.28, [-38.0, -38.0, -8.0], [38.0, 38.0, 8.0]),
    ("torus_f.igs", 37899.28, [-38.0, -38.0, -8.0], [38.0, 38.0, 8.0]),
    ("half.step", 32724.92, [-25.0, -25.0, 0.0], [25.0, 25.0, 25.0]),
    ("half.igs", 32724.92, [-25.0, -25.0, 0.0], [25.0, 25.0, 25.0]),
    ("half_f.igs", 32724.92, [-25.0, -25.0, 0.0], [25.0, 25.0, 25.0]),
    // Three parts, two of them moved and turned to their place.
    ("asm.step", 206831.85, [-30.0, -30.0, -15.0], [120.0, 220.0, 110.0]),
    // Drawn in inches.
    ("inch.igs", 72000.0, [-30.0, -20.0, -15.0], [30.0, 20.0, 15.0]),
];

fn file(name: &str) -> (Vec<u8>, &str) {
    let path = format!("{}/tests/cad/{name}", env!("CARGO_MANIFEST_DIR"));
    (std::fs::read(path).unwrap(), name.rsplit('.').next().unwrap())
}

#[test]
fn models_have_their_exact_size_and_are_closed() {
    for (name, volume, lo, hi) in MODELS {
        let (data, ext) = file(name);
        let tris = solid::read(&data, ext).unwrap_or_else(|e| panic!("{name}: {e}")).tris;
        let (mut from, mut to, mut sum) = ([f64::MAX; 3], [f64::MIN; 3], 0.0);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in &tris {
            let [a, b, c] = t.map(|p| p.map(f64::from));
            sum += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
            for p in [a, b, c] {
                for k in 0..3 {
                    from[k] = from[k].min(p[k]);
                    to[k] = to[k].max(p[k]);
                }
            }
            let key = t.map(|p| p.map(|x| (f64::from(x) * 1000.0).round() as i64));
            for i in 0..3 {
                let (a, b) = (key[i], key[(i + 1) % 3]);
                let (pair, way) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                *edges.entry(pair).or_default() += if a == b { 0 } else { way };
            }
        }
        // The outside faces out, or the volume would be negative.
        assert!((sum / volume - 1.0).abs() < 0.008, "{name}: volume {sum:.0} instead of {volume:.0}");
        for k in 0..3 {
            assert!((from[k] - lo[k]).abs() < 0.3 && (to[k] - hi[k]).abs() < 0.3, "{name}: box {from:.2?} {to:.2?}");
        }
        assert!(edges.values().all(|n| *n == 0), "{name} has a gap");
    }
}

#[test]
fn damaged_files_give_a_message_and_never_stop_the_program() {
    for (name, ..) in MODELS {
        let (data, ext) = file(name);
        for part in 1..12 {
            let _ = solid::read(&data[..data.len() * part / 12], ext);
        }
        // Numbers that point to the wrong place.
        for step in [7, 11, 13] {
            let mut n = 0;
            let wrong: Vec<u8> = data
                .iter()
                .map(|c| {
                    n += usize::from(c.is_ascii_digit());
                    if c.is_ascii_digit() && n % (step * 5) == 0 {
                        b'0' + (c - b'0' + 3) % 10
                    } else {
                        *c
                    }
                })
                .collect();
            let _ = solid::read(&wrong, ext);
        }
    }
    assert!(solid::read(b"hello", "step").is_err() && solid::read(b"hello", "igs").is_err());
}
