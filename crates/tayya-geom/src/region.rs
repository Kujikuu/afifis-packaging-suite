//! Finds the closed areas ("faces") that a set of loose curves makes.
//! The folding, nesting and die modules all start from this.

use crate::poly::{self, Poly, Region};
use crate::{pt, BBox, Curve, P2};
use std::collections::HashMap;

/// A straight piece of an input curve between two crossings.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    /// Which input curve it came from.
    pub source: usize,
}

/// One side of a face: the edge it runs along and whether it runs from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub edge: usize,
    pub forward: bool,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub sides: Vec<Side>,
    pub hole_sides: Vec<Vec<Side>>,
    pub region: Region,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<P2>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    /// Outer contour of every separate group of lines that isn't inside another one.
    outer: Vec<Poly>,
}

struct Snapper {
    cell: f64,
    map: HashMap<(i64, i64), Vec<usize>>,
    nodes: Vec<P2>,
}

impl Snapper {
    fn get(&mut self, p: P2) -> usize {
        let (cx, cy) = ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &i in self.map.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                    if self.nodes[i].dist(p) < self.cell {
                        return i;
                    }
                }
            }
        }
        self.nodes.push(p);
        self.map.entry((cx, cy)).or_default().push(self.nodes.len() - 1);
        self.nodes.len() - 1
    }
}

impl Graph {
    /// `tol` is how near two ends must be to count as joined.
    pub fn build(curves: &[Curve], tol: f64) -> Graph {
        // 1. Straight segments. Arcs become short chords.
        let mut segs: Vec<(P2, P2, usize)> = Vec::new();
        for (i, c) in curves.iter().enumerate() {
            let pts = c.flatten(0.05);
            segs.extend(pts.windows(2).filter(|w| w[0].dist(w[1]) > tol * 0.5).map(|w| (w[0], w[1], i)));
        }
        // 2. Cut the segments where they meet.
        let boxes: Vec<_> = segs.iter().map(|s| Curve::line(s.0, s.1).bbox().grow(tol)).collect();
        let mut order: Vec<usize> = (0..segs.len()).collect();
        order.sort_by(|&i, &j| boxes[i].min.x.total_cmp(&boxes[j].min.x));
        let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); segs.len()];
        for (k, &i) in order.iter().enumerate() {
            for &j in &order[k + 1..] {
                if boxes[j].min.x > boxes[i].max.x {
                    break;
                }
                if !boxes[i].touches(&boxes[j]) {
                    continue;
                }
                let (la, lb) = (Curve::line(segs[i].0, segs[i].1), Curve::line(segs[j].0, segs[j].1));
                for (t, s, _) in la.intersect(&lb) {
                    cuts[i].push(t);
                    cuts[j].push(s);
                }
                // Ends that almost touch, and lines that lie on top of each other.
                for (q, on_a) in [(segs[j].0, true), (segs[j].1, true), (segs[i].0, false), (segs[i].1, false)] {
                    let (line, idx) = if on_a { (&la, i) } else { (&lb, j) };
                    let (t, d) = line.nearest(q);
                    if d < tol {
                        cuts[idx].push(t);
                    }
                }
            }
        }
        // 3. Shared nodes, and one edge for each pair of nodes.
        let mut snap = Snapper { cell: tol, map: HashMap::new(), nodes: Vec::new() };
        let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
        let mut edges: Vec<Edge> = Vec::new();
        for (i, (p, q, source)) in segs.iter().enumerate() {
            let mut ts = std::mem::take(&mut cuts[i]);
            ts.extend([0.0, 1.0]);
            ts.sort_by(f64::total_cmp);
            let ids: Vec<usize> = ts.iter().map(|t| snap.get(p.lerp(*q, *t))).collect();
            for w in ids.windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                let key = (w[0].min(w[1]), w[0].max(w[1]));
                // When lines cover each other the later one wins.
                if let Some(&e) = seen.get(&key) {
                    edges[e] = Edge { a: w[0], b: w[1], source: *source };
                } else {
                    seen.insert(key, edges.len());
                    edges.push(Edge { a: w[0], b: w[1], source: *source });
                }
            }
        }
        let mut g = Graph { nodes: snap.nodes, edges, faces: Vec::new(), outer: Vec::new() };
        g.trace_faces();
        g
    }

    fn trace_faces(&mut self) {
        // Leave out loose ends: they can't bound an area.
        let mut degree = vec![0usize; self.nodes.len()];
        let mut at_node: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (i, e) in self.edges.iter().enumerate() {
            degree[e.a] += 1;
            degree[e.b] += 1;
            at_node[e.a].push(i);
            at_node[e.b].push(i);
        }
        let mut alive = vec![true; self.edges.len()];
        let mut stack: Vec<usize> = (0..self.nodes.len()).filter(|&n| degree[n] == 1).collect();
        while let Some(n) = stack.pop() {
            for &e in &at_node[n] {
                if alive[e] {
                    alive[e] = false;
                    let other = if self.edges[e].a == n { self.edges[e].b } else { self.edges[e].a };
                    degree[n] -= 1;
                    degree[other] -= 1;
                    if degree[other] == 1 {
                        stack.push(other);
                    }
                }
            }
        }
        // Half edges sorted around each node by direction.
        let half = |e: usize, fwd: bool| e * 2 + usize::from(!fwd);
        let from = |h: usize| if h % 2 == 0 { self.edges[h / 2].a } else { self.edges[h / 2].b };
        let to = |h: usize| from(h ^ 1);
        let mut fan: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (i, e) in self.edges.iter().enumerate() {
            if alive[i] {
                fan[e.a].push(half(i, true));
                fan[e.b].push(half(i, false));
            }
        }
        for list in &mut fan {
            list.sort_by(|&g, &h| {
                let ang = |h: usize| (self.nodes[to(h)] - self.nodes[from(h)]).angle();
                ang(g).total_cmp(&ang(h))
            });
        }
        // Always take the sharpest left turn: that walks around one area, keeping it on the left.
        let mut used = vec![false; self.edges.len() * 2];
        let (mut shells, mut islands) = (Vec::new(), Vec::new());
        for h0 in 0..used.len() {
            if used[h0] || !alive[h0 / 2] {
                continue;
            }
            let mut walk = Vec::new();
            let mut h = h0;
            while !used[h] {
                used[h] = true;
                walk.push(h);
                let list = &fan[to(h)];
                let k = list.iter().position(|&g| g == (h ^ 1)).unwrap_or(0);
                h = list[(k + list.len() - 1) % list.len()];
            }
            let pts: Poly = walk.iter().map(|&h| self.nodes[from(h)]).collect();
            let a = poly::area(&pts);
            let sides: Vec<Side> = walk.iter().map(|&h| Side { edge: h / 2, forward: h % 2 == 0 }).collect();
            if a > 1e-6 {
                shells.push((sides, pts, a));
            } else if a < -1e-6 {
                islands.push((sides, pts));
            }
        }
        self.faces =
            shells.iter().map(|(s, p, _)| Face { sides: s.clone(), hole_sides: Vec::new(), region: Region { outer: p.clone(), holes: Vec::new() } }).collect();
        // The outline of a separate group is a hole in the smallest area around it.
        let around: Vec<BBox> = shells.iter().map(|s| BBox::of(s.1.iter().copied())).collect();
        for (sides, pts) in islands {
            let edge_nodes = |s: &Side| (self.edges[s.edge].a, self.edges[s.edge].b);
            let (n0, n1) = edge_nodes(&sides[0]);
            let probe = self.nodes[n0].lerp(self.nodes[n1], 0.5);
            let group: std::collections::HashSet<usize> = sides.iter().map(|s| s.edge).collect();
            let size = poly::area(&pts).abs();
            let home = (0..shells.len())
                .filter(|&i| {
                    let touches = || shells[i].0.iter().any(|s| group.contains(&s.edge));
                    around[i].contains(probe) && shells[i].2 > size && !touches() && poly::contains(&shells[i].1, probe)
                })
                .min_by(|&i, &j| shells[i].2.total_cmp(&shells[j].2));
            if let Some(i) = home {
                self.faces[i].hole_sides.push(sides);
                self.faces[i].region.holes.push(pts);
            } else {
                self.outer.push(pts.into_iter().rev().collect());
            }
        }
    }

    /// Outer contours of the separate groups of lines, biggest first, counter-clockwise.
    pub fn outlines(&self) -> Vec<Poly> {
        let mut out = self.outer.clone();
        out.sort_by(|a, b| poly::area(b).total_cmp(&poly::area(a)));
        out
    }
}

/// Removes points that sit in the middle of a straight side.
pub fn simplify(p: &[P2], tol: f64) -> Poly {
    let n = p.len();
    if n < 4 {
        return p.to_vec();
    }
    let mut out: Poly = Vec::with_capacity(n);
    for i in 0..n {
        let prev = *out.last().unwrap_or(&p[n - 1]);
        let next = p[(i + 1) % n];
        let d = next - prev;
        let off = if d.len() < 1e-9 { 1.0 } else { ((p[i] - prev).cross(d) / d.len()).abs() };
        if off > tol || (p[i] - prev).dot(d) < 0.0 {
            out.push(p[i]);
        }
    }
    if out.len() < 3 {
        p.to_vec()
    } else {
        out
    }
}

pub fn rect_curves(x: f64, y: f64, w: f64, h: f64) -> Vec<Curve> {
    let c = [pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)];
    (0..4).map(|i| Curve::line(c[i], c[(i + 1) % 4])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_panels_a_hole_and_a_loose_slit() {
        let mut c = rect_curves(0.0, 0.0, 100.0, 50.0);
        c.push(Curve::line(pt(40.0, 0.0), pt(40.0, 50.0)));
        c.push(Curve::circle(pt(70.0, 25.0), 10.0));
        c.push(Curve::line(pt(10.0, 10.0), pt(20.0, 10.0)));
        let g = Graph::build(&c, 0.01);
        assert_eq!(g.faces.len(), 3);
        let mut areas: Vec<f64> = g.faces.iter().map(|f| f.region.area()).collect();
        areas.sort_by(f64::total_cmp);
        let disc = std::f64::consts::PI * 100.0;
        assert!((areas[0] - disc).abs() < 3.0);
        assert!((areas[1] - 2000.0).abs() < 1e-6);
        assert!((areas[2] - (3000.0 - disc)).abs() < 3.0);
        assert_eq!(g.outlines().len(), 1);
    }

    #[test]
    fn small_gaps_are_closed() {
        let mut c = rect_curves(0.0, 0.0, 100.0, 50.0);
        c.push(Curve::line(pt(40.0, 0.004), pt(40.0, 49.996)));
        assert_eq!(Graph::build(&c, 0.01).faces.len(), 2);
    }
}
