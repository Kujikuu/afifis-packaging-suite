use std::collections::{BTreeSet, HashMap};
use tayya_geom::{poly::Region, region::Graph, BBox, Curve, P2};
use tayya_model::component::base_id;
use tayya_model::{FoldInfo, HingeKey, ObjId, Object, Process, Project};

/// A flat part of the box between fold lines.
#[derive(Clone, Debug)]
pub struct Panel {
    /// Stays the same when the box is resized.
    pub key: u64,
    /// What a box designer calls it: lid, dust flap, glue flap.
    pub name: String,
    pub region: Region,
    pub area: f64,
    /// Which separate piece of board it belongs to.
    pub piece: usize,
    /// Border of the region: segments, and whether each is a fold line. Outer ring first, then holes.
    pub border: Vec<(P2, P2, bool)>,
}

impl Panel {
    /// The bottom of a tray, as its component calls it.
    fn is_base(&self) -> bool {
        self.name == "Base" || self.name.starts_with("Base,")
    }
}

/// A fold line between two panels.
#[derive(Clone, Debug)]
pub struct Hinge {
    pub key: HingeKey,
    pub a: usize,
    pub b: usize,
    /// Ends of the line. Panel `b` is on the left of `p`→`q`.
    pub p: P2,
    pub q: P2,
    /// Points of a curved line from `p` to `q`. Empty when it is straight.
    pub curve: Vec<P2>,
    pub info: FoldInfo,
    /// Perforated or half-cut lines join panels but don't bend.
    pub bends: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Structure {
    pub panels: Vec<Panel>,
    pub hinges: Vec<Hinge>,
    pub pieces: usize,
    /// Lines on the surface that don't separate panels: half cuts, perforations.
    pub surface_lines: Vec<(usize, P2, P2)>,
    /// Cuts that end inside a panel, such as the slits for a card.
    pub slits: Vec<(usize, P2, P2)>,
    pub problems: Vec<String>,
    /// Panels that stay still while the box folds, and how they stand, as their components say.
    pub stands: Vec<(usize, tayya_model::component::Stand)>,
}

/// How panels hang together, starting from one that stays still.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub root: usize,
    /// (panel, hinge that carries it, panel it hangs on), parents before children.
    pub links: Vec<(usize, usize, usize)>,
}

/// More than any box has. A picture made of lines can have many thousands, and folding those would take forever.
const MOST_AREAS: usize = 1500;

impl Structure {
    pub fn build(project: &Project, objects: &[Object], thickness: f64) -> Structure {
        let mut curves: Vec<Curve> = Vec::new();
        let mut from: Vec<(ObjId, Process, FoldInfo)> = Vec::new();
        for o in objects {
            let process = project.style(o.style).process;
            let wanted = matches!(process, Process::Cut | Process::Crease | Process::CutCrease | Process::Perforate | Process::HalfCut);
            if let (true, Some(c)) = (wanted, o.as_curve()) {
                curves.push(*c);
                from.push((base_id(o.id), process, o.fold.unwrap_or_default()));
            }
        }
        close_crease_gaps(&mut curves, &from, 1.5 + 2.0 * thickness);
        let g = Graph::build(&curves, 0.02);

        // Which faces lie on each side of every edge.
        let mut sides: Vec<[Option<usize>; 2]> = vec![[None; 2]; g.edges.len()];
        for (f, face) in g.faces.iter().enumerate() {
            for s in face.sides.iter().chain(face.hole_sides.iter().flatten()) {
                sides[s.edge][usize::from(!s.forward)] = Some(f);
            }
        }
        // Edges between two faces join them, unless they are cut.
        let mut joints: HashMap<(usize, usize, ObjId), Vec<usize>> = HashMap::new();
        for (e, s) in sides.iter().enumerate() {
            if let [Some(l), Some(r)] = *s {
                let (id, process, _) = from[g.edges[e].source];
                if l != r && !process.is_cut() {
                    joints.entry((l.min(r), l.max(r), id)).or_default().push(e);
                }
            }
        }
        // Groups of joined faces.
        let mut group: Vec<usize> = (0..g.faces.len()).collect();
        fn find(g: &mut [usize], i: usize) -> usize {
            let mut r = i;
            while g[r] != r {
                r = g[r];
            }
            g[i] = r;
            r
        }
        for &(a, b, _) in joints.keys() {
            let (a, b) = (find(&mut group, a), find(&mut group, b));
            group[a.max(b)] = a.min(b);
        }
        // A group is waste when its only neighbours are around it (it fills somebody's hole)
        // or when it is enclosed between cut lines of a bigger group.
        let groups: Vec<usize> = (0..g.faces.len()).map(|i| find(&mut group, i)).collect();
        let mut area: HashMap<usize, f64> = HashMap::new();
        for (i, f) in g.faces.iter().enumerate() {
            *area.entry(groups[i]).or_default() += f.region.area();
        }
        let mut open: BTreeSet<usize> = BTreeSet::new();
        let holes: Vec<_> = g.faces.iter().enumerate().flat_map(|(i, f)| f.region.holes.iter().map(move |h| (i, h))).collect();
        for s in &sides {
            match *s {
                [Some(f), None] | [None, Some(f)] => {
                    // Open to the outside only when it isn't sitting in a hole.
                    let q = g.faces[f].region.outer[0];
                    let around = |h: &[P2]| h.iter().any(|p| p.near(q, 0.05)) || tayya_geom::poly::contains(h, q);
                    let inside = !open.contains(&groups[f]) && holes.iter().any(|(i, h)| groups[*i] != groups[f] && around(h));
                    if !inside {
                        open.insert(groups[f]);
                    }
                }
                _ => {}
            }
        }
        // Faces that touch the outside but are cut off from everything are pieces of their own.
        let mut order: Vec<usize> = open.into_iter().collect();
        order.sort_by(|a, b| area[b].total_cmp(&area[a]));
        let biggest = order.first().map_or(0.0, |o| area[o]);
        order.retain(|o| area[o] > biggest * 0.002);

        let mut out = Structure { pieces: order.len(), ..Default::default() };
        if g.faces.len() > MOST_AREAS {
            out.pieces = 0;
            out.problems
                .push(format!("The drawing has {} separate areas, too many for a box. Keep only the lines that cut and crease the box.", g.faces.len()));
            return out;
        }
        let mut index: HashMap<usize, usize> = HashMap::new();
        for (f, face) in g.faces.iter().enumerate() {
            let Some(piece) = order.iter().position(|o| *o == groups[f]) else { continue };
            index.insert(f, out.panels.len());
            let border = face
                .sides
                .iter()
                .chain(face.hole_sides.iter().flatten())
                .map(|s| {
                    let e = g.edges[s.edge];
                    let (a, b) = if s.forward { (e.a, e.b) } else { (e.b, e.a) };
                    let other = sides[s.edge][usize::from(s.forward)];
                    let joined = other.is_some_and(|o| groups[o] == groups[f]) && !from[e.source].1.is_cut();
                    (g.nodes[a], g.nodes[b], joined)
                })
                .collect();
            out.panels.push(Panel { key: 0, name: String::new(), region: face.region.clone(), area: face.region.area(), piece, border });
        }
        // One hinge for each straight run of a crease between the same two panels.
        for (&(fa, fb, id), edges) in &joints {
            let (Some(&a), Some(&b)) = (index.get(&fa), index.get(&fb)) else { continue };
            let src = from[g.edges[edges[0]].source];
            let ends: Vec<P2> = edges.iter().flat_map(|&e| [g.nodes[g.edges[e].a], g.nodes[g.edges[e].b]]).collect();
            let (mut p, mut q) = farthest(&ends);
            // Make `b` lie on the left.
            let e = edges[0];
            let along = (g.nodes[g.edges[e].b] - g.nodes[g.edges[e].a]).dot(q - p) > 0.0;
            let left = if along { sides[e][0] } else { sides[e][1] };
            if left != Some(fb) {
                std::mem::swap(&mut p, &mut q);
            }
            let bends = src.1.is_fold();
            let mut curve = if bends { curved(&ends, p, q) } else { vec![] };
            if curve.windows(2).any(|w| (w[1] - w[0]).dot(q - p) < 0.0) {
                out.problems.push("A curved fold line turns back on itself, so it folds as a straight one.".into());
                curve.clear();
            }
            out.hinges.push(Hinge { key: HingeKey(id, 0), a, b, p, q, curve, info: src.2, bends });
        }
        // Number the hinges that share a crease, in an order that doesn't depend on hashing.
        out.hinges.sort_by(|x, y| {
            let m = |h: &Hinge| h.p.lerp(h.q, 0.5);
            x.key.cmp(&y.key).then(m(x).x.total_cmp(&m(y).x)).then(m(x).y.total_cmp(&m(y).y))
        });
        for i in 1..out.hinges.len() {
            if out.hinges[i].key.0 == out.hinges[i - 1].key.0 {
                out.hinges[i].key.1 = out.hinges[i - 1].key.1.wrapping_add(1);
            }
        }
        for i in 0..out.panels.len() {
            let mut mine: Vec<(HingeKey, bool)> = out.hinges.iter().filter(|h| h.a == i || h.b == i).map(|h| (h.key, side_of_crease(h, i))).collect();
            mine.sort_unstable();
            // FNV hash: the same on every computer and in every run.
            let mut k: u64 = 0xcbf2_9ce4_8422_2325;
            for (h, s) in mine {
                for v in [h.0, u64::from(h.1), u64::from(s)] {
                    k = (k ^ v).wrapping_mul(0x0100_0000_01b3);
                }
            }
            out.panels[i].key = k;
        }
        if out.panels.is_empty() && !curves.is_empty() {
            out.problems.push("The drawing has no closed contour, so there is nothing to fold. Close the gaps between the cut lines.".into());
        }
        for (e, _) in g.edges.iter().zip(&sides).filter(|(e, s)| s.iter().all(Option::is_none) && from[e.source].1.is_cut()) {
            let (a, b) = (g.nodes[e.a], g.nodes[e.b]);
            if let Some(i) = out.panels.iter().position(|p| p.region.contains(a.lerp(b, 0.5))) {
                out.slits.push((i, a, b));
            }
        }
        // Lines drawn on the surface.
        for (c, f) in curves.iter().zip(&from) {
            if matches!(f.1, Process::Perforate | Process::HalfCut) {
                if let Some(i) = out.panels.iter().position(|p| p.region.contains(c.mid())) {
                    out.surface_lines.extend(c.flatten(0.1).windows(2).map(|w| (i, w[0], w[1])));
                }
            }
        }
        out
    }

    /// Takes over what the components know about the box: names of panels, and how it stands.
    pub fn describe(&mut self, ev: &tayya_model::project::Evaluated) {
        self.name_panels(&ev.panels);
        self.stands = ev.stands.iter().filter_map(|s| Some((self.panels.iter().position(|p| p.region.contains(s.at))?, *s))).collect();
    }

    /// Names every panel. `known` holds the names that the components give, each with a point on
    /// its panel. The rest are named after their size and place.
    pub fn name_panels(&mut self, known: &[(String, P2)]) {
        let roots: Vec<usize> = (0..self.pieces).filter_map(|p| self.best_root(p)).collect();
        let base_area = |s: &Structure, piece: usize| roots.iter().find(|r| s.panels[**r].piece == piece).map_or(0.0, |r| s.panels[*r].area);
        // The last name wins: a part that was added to a panel knows better what it cut out of it.
        let mut picks: Vec<Option<usize>> = self.panels.iter().map(|p| known.iter().rposition(|k| p.region.contains(k.1))).collect();
        // A name whose point lies in a window, or in such a part, belongs to the panel around it.
        for (p, i) in self.panels.iter().zip(0..) {
            if picks[i].is_none() {
                let b = BBox::of(p.region.outer.iter().copied());
                picks[i] = (0..known.len()).find(|k| b.contains(known[*k].1) && !picks.contains(&Some(*k)));
            }
        }
        let mut list: Vec<(String, P2)> = Vec::new();
        for (i, p) in self.panels.iter().enumerate() {
            let b = BBox::of(p.region.outer.iter().copied());
            let name = picks[i].map(|k| known[k].0.clone()).unwrap_or_else(|| {
                let kind = if roots.contains(&i) {
                    "Base"
                } else if p.area < base_area(self, p.piece) * 0.3 {
                    "Flap"
                } else {
                    "Panel"
                };
                kind.to_string()
            });
            list.push((name, b.center()));
        }
        for (p, n) in self.panels.iter_mut().zip(tayya_model::naming::tell_apart(&list)) {
            p.name = n;
        }
    }

    pub fn panel_by_key(&self, key: u64) -> Option<usize> {
        self.panels.iter().position(|p| p.key == key)
    }
    pub fn hinge_by_key(&self, key: HingeKey) -> Option<usize> {
        self.hinges.iter().position(|h| h.key == key)
    }

    /// Panel with the shortest way to all the others. Bigger wins when two are equal.
    pub fn best_root(&self, piece: usize) -> Option<usize> {
        let mine: Vec<usize> = (0..self.panels.len()).filter(|&i| self.panels[i].piece == piece).collect();
        if let Some(s) = self.stands.iter().find(|s| mine.contains(&s.0)) {
            return Some(s.0);
        }
        if let Some(b) = mine.iter().copied().find(|&i| self.panels[i].is_base()) {
            return Some(b);
        }
        mine.iter().copied().min_by(|&i, &j| {
            let far = |r: usize| {
                self.tree(r)
                    .links
                    .iter()
                    .fold((0usize, HashMap::from([(r, 0usize)])), |(m, mut d), &(c, _, p)| {
                        let k = d[&p] + 1;
                        d.insert(c, k);
                        (m.max(k), d)
                    })
                    .0
            };
            far(i).cmp(&far(j)).then(self.panels[j].area.total_cmp(&self.panels[i].area))
        })
    }

    /// Walks from the root over the fold lines. Real creases go before stiff joints.
    pub fn tree(&self, root: usize) -> Tree {
        let mut seen = vec![false; self.panels.len()];
        seen[root] = true;
        let mut t = Tree { root, links: Vec::new() };
        let mut queue = std::collections::VecDeque::from([root]);
        while let Some(i) = queue.pop_front() {
            for (h, hinge) in self.hinges.iter().enumerate() {
                let other = if hinge.a == i {
                    hinge.b
                } else if hinge.b == i {
                    hinge.a
                } else {
                    continue;
                };
                if !seen[other] {
                    seen[other] = true;
                    t.links.push((other, h, i));
                    queue.push_back(other);
                }
            }
        }
        t
    }

    /// True for boxes that stand up: a big panel faces another big one across an upright side.
    /// Trays and mailers have no such pair, so they lie on their base.
    pub fn stands_up(&self, piece: usize) -> bool {
        if let Some(s) = self.stands.iter().find(|s| self.panels[s.0].piece == piece) {
            return s.1.lean.abs() < 45.0 || s.1.lean.abs() > 135.0;
        }
        if self.panels.iter().any(|p| p.piece == piece && p.is_base()) {
            return false;
        }
        let big = self.panels.iter().filter(|p| p.piece == piece).map(|p| p.area).fold(0.0, f64::max) * 0.4;
        let upright = |h: &&Hinge| h.bends && (h.q - h.p).unit().x.abs() < 0.05;
        (0..self.panels.len()).filter(|&i| self.panels[i].piece == piece).any(|side| {
            let across: Vec<f64> = self
                .hinges
                .iter()
                .filter(upright)
                .filter(|h| h.a == side || h.b == side)
                .map(|h| self.panels[if h.a == side { h.b } else { h.a }].area)
                .collect();
            across.iter().filter(|a| **a >= big).count() >= 2 && self.panels[side].area >= big * 0.4
        }) && !self.has_flat_base(piece)
    }

    /// A panel with walls on all four sides that lead nowhere else, as in a tray.
    fn has_flat_base(&self, piece: usize) -> bool {
        let Some(root) = self.best_root(piece) else { return false };
        // Folding around upright creases, the panel four folds away meets the first one again.
        let step = |from: usize, not: usize| {
            self.hinges.iter().filter(|h| h.bends && (h.q - h.p).unit().x.abs() < 0.05).find_map(|h| {
                let o = if h.a == from {
                    h.b
                } else if h.b == from {
                    h.a
                } else {
                    return None;
                };
                (o != not).then_some(o)
            })
        };
        let small = |i: usize| self.panels[i].area < self.panels[root].area * 0.12;
        let Some(a) = step(root, root) else { return true };
        let Some(b) = step(a, root) else {
            // Nothing beyond this side. Try the other one.
            let other = self
                .hinges
                .iter()
                .filter(|h| h.bends && (h.q - h.p).unit().x.abs() < 0.05)
                .filter_map(|h| {
                    if h.a == root {
                        Some(h.b)
                    } else if h.b == root {
                        Some(h.a)
                    } else {
                        None
                    }
                })
                .find(|o| *o != a);
            return other.and_then(|o| step(o, root)).is_none_or(small);
        };
        small(b)
    }
}

/// Side of the crease that the panel lies on, seen in a fixed direction.
fn side_of_crease(h: &Hinge, panel: usize) -> bool {
    let d = h.q - h.p;
    let forward = d.x > 1e-6 || (d.x.abs() <= 1e-6 && d.y > 0.0);
    (h.b == panel) == forward
}

/// The points of a line in order from `p` to `q`, or nothing when it is straight.
fn curved(ends: &[P2], p: P2, q: P2) -> Vec<P2> {
    let u = (q - p).unit();
    if ends.iter().all(|e| u.cross(*e - p).abs() < 0.05) {
        return vec![];
    }
    // Neighbouring edges share a point, so walk from one to the next.
    let mut left: Vec<[P2; 2]> = ends.chunks(2).map(|c| [c[0], c[1]]).collect();
    let mut out = vec![p];
    while let Some(i) = left.iter().position(|e| e.iter().any(|x| x.near(out[out.len() - 1], 1e-6))) {
        let e = left.swap_remove(i);
        out.push(if e[0].near(out[out.len() - 1], 1e-6) { e[1] } else { e[0] });
    }
    out
}

fn farthest(p: &[P2]) -> (P2, P2) {
    let mut best = (p[0], p[0]);
    let mut d = -1.0;
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            if p[i].dist(p[j]) > d {
                d = p[i].dist(p[j]);
                best = (p[i], p[j]);
            }
        }
    }
    best
}

/// Creases are often drawn a little short of the edge. Lengthens them so that panels close.
fn close_crease_gaps(curves: &mut [Curve], from: &[(ObjId, Process, FoldInfo)], reach: f64) {
    // Whatever closes a gap comes near the loose end, and boxes tell that quickly.
    let mut near: Vec<BBox> = curves.iter().map(|c| c.bbox().grow(reach + 0.05)).collect();
    for i in 0..curves.len() {
        if !from[i].1.is_fold() || !matches!(curves[i], Curve::Line { .. }) {
            continue;
        }
        for end in [false, true] {
            let tip = if end { curves[i].end() } else { curves[i].start() };
            let others = || curves.iter().enumerate().filter(|(j, _)| *j != i && near[*j].contains(tip)).map(|(_, c)| c);
            let loose = others().all(|c| c.nearest(tip).1 > 0.02);
            if !loose {
                continue;
            }
            let len = curves[i].len();
            let me = curves[i];
            let hit = others()
                .flat_map(|c| {
                    let tol = 0.02 / c.len().max(1e-9);
                    me.intersect_extended(c, true).into_iter().filter(move |h| h.1 > -tol && h.1 < 1.0 + tol)
                })
                .map(|h| if end { h.0 - 1.0 } else { -h.0 })
                .filter(|d| *d > 0.0 && *d * len <= reach)
                .min_by(f64::total_cmp);
            if let Some(d) = hit {
                curves[i] = me.with_end(end, if end { 1.0 + d } else { -d });
                near[i] = curves[i].bbox().grow(reach + 0.05);
            }
        }
    }
}
