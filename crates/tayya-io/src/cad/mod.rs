//! Reads CAD models: STEP and IGES. Such files hold exact surfaces and the edges that trim them.
//! `step` and `iges` read those, `face` turns every trimmed surface into triangles.

mod curve;
mod face;
mod iges;
mod step;
mod surface;
mod vec;

pub use iges::read as iges;
pub use step::read as step;

pub type Tris = Vec<[[f32; 3]; 3]>;

/// How far triangles may be from the real shape, for a model of this size.
fn tolerance(size: f64) -> f64 {
    if size > 0.0 && size.is_finite() {
        (size / 1200.0).max(1e-4)
    } else {
        0.05
    }
}

/// Does the same work for every item, on all the cores. The results keep their order.
fn share<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(items.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..cores)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { return out };
                        out.push((i, work(item)));
                    }
                })
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    all.sort_by_key(|r| r.0);
    all.into_iter().map(|r| r.1).collect()
}
