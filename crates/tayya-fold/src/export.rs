//! 3D files and pictures: GLB with the folding animation, OBJ, STL, PNG and animated GIF.

use crate::artwork::Artwork;
use crate::bend::Place;
use crate::math::{Pose, V3};
use crate::mesh::{faces, places, steps, Mesh, Setup};
use crate::render::Frame;
use crate::sequence::{state_at, total_time, Angles};
use crate::structure::Structure;
use serde_json::{json, Value};
use tayya_geom::{pt, P2};
use tayya_model::Phase;

pub fn png(f: &Frame) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(f.w as u32, f.h as u32, f.rgba.clone()).ok_or("bad picture size")?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Without a see-through background, because a JPEG has none.
pub fn jpeg(f: &Frame) -> Result<Vec<u8>, String> {
    let rgb: Vec<u8> = f.rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    let mut out = Vec::new();
    let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    e.encode(&rgb, f.w as u32, f.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Animated GIF. `frame` draws the picture for a moment between 0 and 1.
pub fn gif(count: usize, delay_ms: u32, mut frame: impl FnMut(f64) -> Frame) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    let mut out = Vec::new();
    {
        let mut enc = GifEncoder::new_with_speed(&mut out, 10);
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        for i in 0..count {
            let f = frame(i as f64 / (count - 1).max(1) as f64);
            let img = image::RgbaImage::from_raw(f.w as u32, f.h as u32, f.rgba).ok_or("bad picture size")?;
            // Hold the folded box for a moment at the end.
            let ms = if i + 1 == count { 1500 } else { delay_ms };
            enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(ms, 1))).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

pub fn stl(m: &Mesh) -> Vec<u8> {
    let mut out = vec![b' '; 80];
    out[..10].copy_from_slice(b"Box model ");
    out.extend((m.tris.len() as u32).to_le_bytes());
    for t in &m.tris {
        let n = (t.p[1] - t.p[0]).cross(t.p[2] - t.p[0]).unit();
        for v in [n, t.p[0], t.p[1], t.p[2]] {
            for c in [v.x, v.y, v.z] {
                out.extend((c as f32).to_le_bytes());
            }
        }
        out.extend([0, 0]);
    }
    out
}

pub fn obj(m: &Mesh) -> String {
    use std::fmt::Write;
    let mut s = String::from("# Afifi's Packaging Suite, millimetres, Z up\n");
    let mut i = 1;
    let mut panel = usize::MAX;
    for t in &m.tris {
        if t.panel != panel {
            panel = t.panel;
            let _ = writeln!(s, "g panel{}", panel + 1);
        }
        for p in t.p {
            let _ = writeln!(s, "v {:.4} {:.4} {:.4}", p.x, p.y, p.z);
        }
        let _ = writeln!(s, "f {} {} {}", i, i + 1, i + 2);
        i += 3;
    }
    s
}

struct Glb {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Glb {
    fn floats(&mut self, data: &[f32], kind: &str, size: usize, target: bool) -> usize {
        let start = self.bin.len();
        data.iter().for_each(|v| self.bin.extend(v.to_le_bytes()));
        let mut view = json!({"buffer": 0, "byteOffset": start, "byteLength": data.len() * 4});
        if target {
            view["target"] = json!(34962);
        }
        self.views.push(view);
        let col = |f: fn(f32, f32) -> f32, s: f32| -> Vec<f32> { (0..size).map(|c| data.iter().skip(c).step_by(size).copied().fold(s, f)).collect() };
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": 5126, "count": data.len() / size, "type": kind,
            "min": col(f32::min, f32::MAX), "max": col(f32::max, f32::MIN)
        }));
        self.accessors.len() - 1
    }
}

/// The artwork of one side as a see-through picture.
pub fn skin(t: &crate::artwork::Texture) -> Option<Vec<u8>> {
    let l = t.levels.first()?;
    let whole = |p: &[u8; 4]| {
        let a = f32::from(p[3]) / 255.0;
        // Colours were mixed with their strength before. A PNG wants them pure.
        let c = |v: u8| if a > 0.0 { (f32::from(v) / a).min(255.0) as u8 } else { 0 };
        [c(p[0]), c(p[1]), c(p[2]), p[3]]
    };
    png(&Frame { w: l.w, h: l.h, rgba: l.px.iter().flat_map(whole).collect() }).ok()
}

/// GLB (glTF 2.0) in metres with Y up. Every panel is a node that hangs on its neighbour,
/// and the folding order becomes an animation. `closed` is the finished box with its products,
/// which stand still in the file.
#[allow(clippy::too_many_arguments)]
pub fn glb(
    s: &Structure,
    setup: &Setup,
    phases: &[Phase],
    t: f64,
    front: [u8; 3],
    back: [u8; 3],
    art: Option<&Artwork>,
    closed: Option<&Mesh>,
    name: &str,
) -> Vec<u8> {
    const M: f64 = 0.001;
    let mut g = Glb { bin: vec![], views: vec![], accessors: vec![] };
    let mut meshes = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let area = art.map(|a| a.area);
    let uv = |p: P2| area.map_or(pt(0.0, 0.0), |b| pt((p.x - b.min.x) / b.w(), (b.max.y - p.y) / b.h()));
    // Curved panels have the shape of the finished box all the time.
    let done = state_at(phases, total_time(phases) + 1.0);
    let curves = steps(s, setup, &done, t).1;
    for (i, (panel, bend)) in s.panels.iter().zip(curves).enumerate() {
        let place = Place { pose: Pose::ID, bend };
        // Position, normal and texture place for: front, back, cut edge.
        let mut parts: [(Vec<f32>, Vec<f32>, Vec<f32>); 3] = Default::default();
        let mut add = |k: usize, p: P2, z: f64, n: V3| {
            let at = place.at(p, z);
            parts[k].0.extend([at.x, at.y, at.z].map(|v| (v * M) as f32));
            parts[k].1.extend([n.x, n.y, n.z].map(|v| v as f32));
            let u = uv(p);
            parts[k].2.extend([u.x as f32, u.y as f32]);
        };
        for (q, front) in faces(&place, &panel.region) {
            let (k, z, sign) = if front { (0, 0.0, 1.0) } else { (1, -t, -1.0) };
            q.iter().for_each(|p| add(k, *p, z, place.normal(*p) * sign));
        }
        for &(a, b, _) in &panel.border {
            for part in place.slice(&[a, b]) {
                let (a, b) = (part[0], part[1]);
                let n = (place.at(b, 0.0) - place.at(a, 0.0)).cross(place.normal(a.lerp(b, 0.5))).unit();
                for (p, z) in [(a, -t), (b, -t), (b, 0.0), (a, -t), (b, 0.0), (a, 0.0)] {
                    add(2, p, z, n);
                }
            }
        }
        let prims: Vec<Value> = parts
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.0.is_empty())
            .map(|(k, p)| {
                let (a, b, c) = (g.floats(&p.0, "VEC3", 3, true), g.floats(&p.1, "VEC3", 3, true), g.floats(&p.2, "VEC2", 2, true));
                json!({"attributes": {"POSITION": a, "NORMAL": b, "TEXCOORD_0": c}, "material": k})
            })
            .collect();
        meshes.push(json!({"primitives": prims}));
        nodes.push(json!({"name": format!("Panel {}", i + 1), "mesh": i}));
    }
    // Tree of panels, and rotation and place of each one through time.
    let total = total_time(phases).max(0.01);
    let count = ((total * 12.0) as usize).clamp(2, 400);
    let times: Vec<f32> = (0..count).map(|i| (i as f64 / (count - 1) as f64 * total) as f32).collect();
    let time_acc = g.floats(&times, "SCALAR", 1, false);
    let states: Vec<Angles> = times.iter().map(|t| state_at(phases, f64::from(*t) + 1e-4)).collect();
    let (mut samplers, mut channels, mut roots) = (Vec::new(), Vec::new(), Vec::new());
    let mut goods: Vec<[u8; 3]> = Vec::new();
    let last = states.last().cloned().unwrap_or_default();
    let ends = places(s, setup, &last, t);
    let moves: Vec<Vec<Pose>> = states.iter().map(|a| steps(s, setup, a, t).0).collect();
    let mut x = 0.0;
    for (tree, start) in &setup.trees {
        // Root: millimetres with Z up become metres with Y up.
        let piece = s.panels[tree.root].piece;
        let width = s
            .panels
            .iter()
            .zip(&ends)
            .filter(|(p, _)| p.piece == piece)
            .flat_map(|(p, e)| p.region.outer.iter().map(move |q| e.at(*q, 0.0).x))
            .fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let q = start.quaternion();
        nodes[tree.root]["rotation"] = json!(q);
        nodes[tree.root]["translation"] = json!([(x - width.0 + start.o.x) * M, start.o.y * M, start.o.z * M]);
        x += (width.1 - width.0) * 1.3;
        roots.push(tree.root);
        for &(child, h, parent) in &tree.links {
            let hinge = &s.hinges[h];
            let list = nodes[parent].as_object_mut().map(|o| o.entry("children").or_insert(json!([])));
            if let Some(Value::Array(a)) = list {
                a.push(json!(child));
            }
            let local: Vec<_> = moves.iter().map(|m| m[child]).collect();
            let end = local.last().copied().unwrap_or(Pose::ID);
            nodes[child]["rotation"] = json!(end.quaternion());
            nodes[child]["translation"] = json!([end.o.x * M, end.o.y * M, end.o.z * M]);
            if !hinge.bends {
                continue;
            }
            let mut rot: Vec<f32> = Vec::new();
            let mut before = [0.0, 0.0, 0.0, 1.0];
            for p in &local {
                let mut q = p.quaternion();
                // Keep to the short way round between two moments.
                if (0..4).map(|i| q[i] * before[i]).sum::<f64>() < 0.0 {
                    q = q.map(|v| -v);
                }
                before = q;
                rot.extend(q.map(|v| v as f32));
            }
            let mov: Vec<f32> = local.iter().flat_map(|p| [p.o.x, p.o.y, p.o.z].map(|v| (v * M) as f32)).collect();
            for (data, kind, size, path) in [(rot, "VEC4", 4, "rotation"), (mov, "VEC3", 3, "translation")] {
                let acc = g.floats(&data, kind, size, false);
                samplers.push(json!({"input": time_acc, "output": acc, "interpolation": "LINEAR"}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": child, "path": path}}));
            }
        }
    }
    // Products: a part and a colour for each.
    for (i, colour) in closed.iter().flat_map(|m| m.goods.iter().enumerate()) {
        let (Some(m), Some((tree, _))) = (closed, setup.trees.first()) else { break };
        let at = nodes[tree.root]["translation"].as_array().map(|v| [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) / M)).unwrap_or_default();
        let from = m.places[tree.root].pose.o;
        let mine = || m.tris.iter().filter(|t| t.surface == crate::Surface::Goods && t.panel == s.panels.len() + i);
        let places: Vec<f32> =
            mine().flat_map(|t| t.p).flat_map(|p| [p.x - from.x + at[0], p.y - from.y + at[1], p.z - from.z + at[2]].map(|v| (v * M) as f32)).collect();
        let ways: Vec<f32> = mine().flat_map(|t| t.n).flat_map(|n| [n.x, n.y, n.z].map(|v| v as f32)).collect();
        let (p, n) = (g.floats(&places, "VEC3", 3, true), g.floats(&ways, "VEC3", 3, true));
        meshes.push(json!({"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}, "material": 3 + goods.len()}]}));
        roots.push(nodes.len());
        nodes.push(json!({"name": format!("Product {}", i + 1), "mesh": meshes.len() - 1}));
        goods.push(*colour);
    }
    // Other boxes that stand in this one: all in one piece, with their own artwork.
    let other = |t: &&crate::mesh::Tri| t.panel >= crate::goods::OTHERS;
    if let (Some(m), Some((tree, _))) = (closed.filter(|m| m.tris.iter().any(|t| other(&t))), setup.trees.first()) {
        let at = nodes[tree.root]["translation"].as_array().map(|v| [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) / M)).unwrap_or_default();
        let from = m.places[tree.root].pose.o;
        let mut prims = Vec::new();
        for (k, side) in [crate::Surface::Front, crate::Surface::Back, crate::Surface::Edge].into_iter().enumerate() {
            let mine = || m.tris.iter().filter(other).filter(|t| t.surface == side);
            if mine().next().is_none() {
                continue;
            }
            let places: Vec<f32> =
                mine().flat_map(|t| t.p).flat_map(|p| [p.x - from.x + at[0], p.y - from.y + at[1], p.z - from.z + at[2]].map(|v| (v * M) as f32)).collect();
            let ways: Vec<f32> = mine().flat_map(|t| t.n).flat_map(|n| [n.x, n.y, n.z].map(|v| v as f32)).collect();
            let on: Vec<f32> = mine().flat_map(|t| t.uv).map(uv).flat_map(|p| [p.x as f32, p.y as f32]).collect();
            let (p, n, u) = (g.floats(&places, "VEC3", 3, true), g.floats(&ways, "VEC3", 3, true), g.floats(&on, "VEC2", 2, true));
            prims.push(json!({"attributes": {"POSITION": p, "NORMAL": n, "TEXCOORD_0": u}, "material": k}));
        }
        meshes.push(json!({"primitives": prims}));
        roots.push(nodes.len());
        nodes.push(json!({"name": "Other parts", "mesh": meshes.len() - 1}));
    }
    let top = nodes.len();
    let half = std::f64::consts::FRAC_1_SQRT_2;
    nodes.push(json!({"name": name, "children": roots, "rotation": [-half, 0.0, 0.0, half]}));
    // glTF colours are linear.
    let color = |c: [u8; 3]| {
        let l = c.map(|v| (f64::from(v) / 255.0).powf(2.2));
        json!([l[0], l[1], l[2], 1.0])
    };
    let mut materials: Vec<Value> = [front, back, back]
        .iter()
        .chain(&goods)
        .map(|c| json!({"pbrMetallicRoughness": {"baseColorFactor": color(*c), "metallicFactor": 0.0, "roughnessFactor": 0.85}}))
        .collect();
    let (mut images, mut textures) = (Vec::new(), Vec::new());
    if let Some(a) = art {
        for (k, (tex, base)) in [(&a.front, front), (&a.back, back)].iter().enumerate() {
            let Some(l) = tex.as_ref().map(|t| &t.levels[0]) else { continue };
            let rgba: Vec<u8> =
                l.px.iter()
                    .flat_map(|p| {
                        let o = |i: usize| (f32::from(p[i]) + f32::from(base[i]) * (1.0 - f32::from(p[3]) / 255.0)).min(255.0) as u8;
                        [o(0), o(1), o(2), 255]
                    })
                    .collect();
            if let Ok(file) = png(&Frame { w: l.w, h: l.h, rgba }) {
                while g.bin.len() % 4 != 0 {
                    g.bin.push(0);
                }
                g.views.push(json!({"buffer": 0, "byteOffset": g.bin.len(), "byteLength": file.len()}));
                g.bin.extend(file);
                images.push(json!({"bufferView": g.views.len() - 1, "mimeType": "image/png"}));
                textures.push(json!({"source": images.len() - 1}));
                materials[k]["pbrMetallicRoughness"] =
                    json!({"baseColorTexture": {"index": textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 0.85});
            }
        }
    }
    while g.bin.len() % 4 != 0 {
        g.bin.push(0);
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "Afifi's Packaging Suite"},
        "scene": 0, "scenes": [{"nodes": [top]}],
        "nodes": nodes, "meshes": meshes, "materials": materials,
        "buffers": [{"byteLength": g.bin.len()}], "bufferViews": g.views, "accessors": g.accessors
    });
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
    }
    if !channels.is_empty() {
        doc["animations"] = json!([{"name": "Folding", "samplers": samplers, "channels": channels}]);
    }
    let mut text = doc.to_string().into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut out = Vec::with_capacity(28 + text.len() + g.bin.len());
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((28 + text.len() + g.bin.len()) as u32).to_le_bytes());
    for (kind, data) in [(b"JSON", &text), (b"BIN\0", &g.bin)] {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(kind);
        out.extend(data.iter());
    }
    out
}
