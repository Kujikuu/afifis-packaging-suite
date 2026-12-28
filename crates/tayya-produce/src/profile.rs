//! How near two shapes can be pushed to each other.
//!
//! Each shape is looked at from one side: for every height, how far out does it reach?
//! Comparing two such profiles gives the exact pushing distance, and it is quick enough to
//! try thousands of positions.

use tayya_geom::poly::Poly;
use tayya_geom::P2;

/// Between heights `lo` and `hi` the side runs straight from `x_lo` to `x_hi`.
#[derive(Clone, Copy, Debug)]
struct Strip {
    lo: f64,
    hi: f64,
    x_lo: f64,
    x_hi: f64,
}

impl Strip {
    fn at(&self, y: f64) -> f64 {
        self.x_lo + (self.x_hi - self.x_lo) * ((y - self.lo) / (self.hi - self.lo))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Profile(Vec<Strip>);

impl Profile {
    /// The right side of a shape, or its left side.
    pub fn new(shape: &[Poly], right: bool) -> Profile {
        let mut ys: Vec<f64> = shape.iter().flatten().map(|p| p.y).collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        let sides: Vec<(P2, P2)> = shape.iter().flat_map(|p| (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]))).collect();
        let strips = ys.windows(2).filter_map(|w| {
            let (lo, hi) = (w[0], w[1]);
            let mid = (lo + hi) * 0.5;
            // Sides of one shape never cross, so the outermost one stays outermost in the whole strip.
            let across = sides.iter().filter(|(a, b)| (a.y > mid) != (b.y > mid));
            let x = |s: &(P2, P2), y: f64| s.0.x + (s.1.x - s.0.x) * ((y - s.0.y) / (s.1.y - s.0.y));
            let far = |a: &&(P2, P2), b: &&(P2, P2)| x(a, mid).total_cmp(&x(b, mid));
            let s = if right { across.max_by(far) } else { across.min_by(far) }?;
            Some(Strip { lo, hi, x_lo: x(s, lo), x_hi: x(s, hi) })
        });
        Profile(strips.collect())
    }
    /// How far right `other` (a left side, lifted by `lift`) must be to clear this right side.
    /// `None` when they pass above or below each other. Shared heights under `dust` don't count.
    pub fn clear(&self, other: &Profile, lift: f64, dust: f64) -> Option<f64> {
        let (a, b) = (&self.0, &other.0);
        let (mut i, mut j) = (0, 0);
        let mut best: Option<f64> = None;
        while i < a.len() && j < b.len() {
            let (lo, hi) = (a[i].lo.max(b[j].lo + lift), a[i].hi.min(b[j].hi + lift));
            if hi - lo > dust {
                for y in [lo, hi] {
                    let d = a[i].at(y) - b[j].at(y - lift);
                    best = Some(best.map_or(d, |v| v.max(d)));
                }
            }
            if a[i].hi < b[j].hi + lift {
                i += 1
            } else {
                j += 1
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::poly::slide_x;
    use tayya_geom::pt;

    #[test]
    fn agrees_with_the_slow_way_and_ignores_grazing() {
        let l = vec![pt(0.0, 0.0), pt(30.0, 0.0), pt(30.0, 10.0), pt(12.0, 14.0), pt(10.0, 30.0), pt(0.0, 30.0)];
        let (right, left) = (Profile::new(std::slice::from_ref(&l), true), Profile::new(std::slice::from_ref(&l), false));
        for lift in [-22.0, -5.0, 0.0, 3.5, 11.0, 17.0] {
            let moved: Poly = l.iter().map(|p| *p + pt(0.0, lift)).collect();
            let d = right.clear(&left, lift, 1e-6).unwrap();
            assert!((d - slide_x(&l, &moved).unwrap()).abs() < 1e-9, "{lift}");
        }
        assert!(right.clear(&left, 30.0, 1e-6).is_none());
        assert!(right.clear(&left, 45.0, 1e-6).is_none());
    }
}
