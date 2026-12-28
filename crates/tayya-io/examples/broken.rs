//! Damages good files in many ways and reads them, to see that a broken file never stops the program:
//! `cargo run --release -p tayya-io --example broken -- folder [rounds] [only this ending]`
//!
//! The folder holds good files (`samples` makes some). It prints every panic and everything that is slow
//! or takes much memory, and leaves the damaged file in the folder `found` below it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::panic::catch_unwind;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Counts the memory in use.
struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        PEAK.fetch_max(NOW.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}

#[global_allocator]
static MEMORY: Counting = Counting;

/// Numbers that follow each other without a pattern, the same in every run.
struct Dice(u64);
impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

const ODD: &[&str] = &["0", "-1", "1e308", "-1e308", "1e-320", "99999999999999999999", "NaN", "inf", "2147483647", "-2147483648", "65535", ".", "-", ""];

fn damage(good: &[u8], d: &mut Dice) -> Vec<u8> {
    let mut v = good.to_vec();
    for _ in 0..=d.next(3) {
        if v.is_empty() {
            break;
        }
        let at = d.next(v.len());
        match d.next(9) {
            0 => v.truncate(at),
            1 => (0..=d.next(20)).for_each(|_| {
                let i = d.next(v.len());
                v[i] = d.next(256) as u8;
            }),
            2 => (at..(at + 4).min(v.len())).for_each(|i| v[i] = 0xff),
            3 => (at..(at + 8).min(v.len())).for_each(|i| v[i] = 0),
            4 => {
                let end = (at + d.next(400)).min(v.len());
                v.drain(at..end);
            }
            5 => {
                let part = v[at..(at + d.next(400)).min(v.len())].to_vec();
                let to = d.next(v.len());
                v.splice(to..to, part);
            }
            // The other kinds change a number that is written as text.
            _ => {
                let Some(from) = (at..v.len()).find(|&i| v[i].is_ascii_digit()) else { continue };
                let to = (from..v.len()).find(|&i| !v[i].is_ascii_digit() && v[i] != b'.').unwrap_or(v.len());
                let odd = ODD[d.next(ODD.len())];
                v.splice(from..to, odd.bytes());
            }
        }
    }
    v
}

fn read(data: &[u8], ext: &str) -> bool {
    match ext {
        "afbox" => tayya_model::Project::from_file(data).is_ok_and(|p| {
            for d in &p.drawings {
                let _ = p.evaluate(d.id, &mut Default::default());
            }
            true
        }),
        "stl" | "obj" | "step" | "stp" | "igs" | "iges" | "glb" => tayya_io::solid::read(data, ext).is_ok(),
        "png" | "jpg" => tayya_io::art::read(data, ext, "picture").is_ok(),
        _ => {
            let art = matches!(ext, "pdf" | "ai" | "svg") && tayya_io::art::read(data, ext, "picture").is_ok();
            let f = tayya_io::Format::from_ext(ext).expect("unknown ending");
            art | tayya_io::import(data, f, None).is_ok_and(|i| {
                let _ = tayya_io::clean_up(i.objects, 0.05);
                true
            })
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let folder = Path::new(&a[1]);
    let rounds: usize = a.get(2).map_or(500, |n| n.parse().unwrap());
    let only = a.get(3).map(String::as_str);
    let found = folder.join("found");
    std::fs::create_dir_all(&found).unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    files.sort();
    for f in files {
        let ext = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if only.is_some_and(|o| o != ext) {
            continue;
        }
        let good = std::fs::read(&f).unwrap();
        let mut d = Dice(0x9e37_79b9_7f4a_7c15);
        let (mut bad, mut slow, mut big, mut fine, mut worst) = (0, 0, 0, 0, 0.0f64);
        let now = found.join(format!("now.{ext}"));
        for n in 0..rounds {
            let data = if n == 0 { good.clone() } else { damage(&good, &mut d) };
            // Should the program itself die, this is the file that did it.
            std::fs::write(&now, &data).unwrap();
            let (t, before) = (Instant::now(), NOW.load(Relaxed));
            PEAK.store(before, Relaxed);
            let place = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let p = place.clone();
            std::panic::set_hook(Box::new(move |i| {
                *p.lock().unwrap() = format!("{} {}", i.location().unwrap(), i.payload().downcast_ref::<String>().cloned().unwrap_or_default())
            }));
            let r = catch_unwind(|| read(&data, &ext));
            let (s, mb) = (t.elapsed().as_secs_f64(), PEAK.load(Relaxed).saturating_sub(before) / 1_000_000);
            worst = worst.max(s);
            let kind = match r {
                Err(_) => {
                    bad += 1;
                    "panic"
                }
                Ok(_) if s > 2.0 => {
                    slow += 1;
                    "slow"
                }
                Ok(_) if mb > 600 => {
                    big += 1;
                    "memory"
                }
                Ok(ok) => {
                    fine += usize::from(ok);
                    continue;
                }
            };
            if bad + slow + big <= 12 {
                let name = found.join(format!("{}-{n}-{kind}.{ext}", f.file_stem().unwrap().to_string_lossy()));
                println!("  {kind} {s:.1} s {mb} MB {} {}", name.display(), place.lock().unwrap());
                std::fs::write(name, &data).unwrap();
            }
        }
        let _ = std::fs::remove_file(&now);
        println!(
            "{}: {rounds} files, {fine} still readable, {bad} panics, {slow} slow, {big} big, longest {worst:.2} s",
            f.file_name().unwrap().to_string_lossy()
        );
    }
}
