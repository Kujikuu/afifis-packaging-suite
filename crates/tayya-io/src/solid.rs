//! Reads 3D models: STEP, IGES, STL, OBJ, GLB, PLY and 3MF. They all become plain triangles in
//! millimetres with Z up.

use crate::xml;
use std::collections::HashMap;
use std::io::Read;
use tayya_model::goods::Solid;

pub const EXTENSIONS: &[&str] = &["stl", "obj", "glb", "ply", "3mf", "step", "stp", "iges", "igs"];

type P3 = [f32; 3];

/// Reads a model. `ext` is the ending of the file name.
pub fn read(data: &[u8], ext: &str) -> Result<Solid, String> {
    let mut tris = match ext.to_lowercase().as_str() {
        "stl" => stl(data)?,
        "obj" => obj(&String::from_utf8_lossy(data)),
        "glb" => glb(data)?,
        "ply" => ply(data)?,
        "3mf" => three_mf(data)?,
        "step" | "stp" => crate::cad::step(&String::from_utf8_lossy(data))?,
        "iges" | "igs" => crate::cad::iges(&String::from_utf8_lossy(data))?,
        _ => return Err(format!("3D files that end in .{ext} can't be opened. STEP, IGES, STL, OBJ, GLB, PLY and 3MF can.")),
    };
    tris.retain(|t| t.iter().flatten().all(|v| v.is_finite()));
    if tris.is_empty() {
        return Err("There is no 3D shape in this file".into());
    }
    if tris.len() > 2_000_000 {
        return Err("This model has more than 2 million triangles. Save a simpler one and try again.".into());
    }
    Ok(Solid { tris })
}

fn short() -> String {
    "The file ends too early".into()
}

fn f32_at(d: &[u8], at: usize) -> Result<f32, String> {
    d.get(at..at + 4).and_then(|b| b.try_into().ok()).map(f32::from_le_bytes).ok_or_else(short)
}
fn u32_at(d: &[u8], at: usize) -> Result<usize, String> {
    d.get(at..at + 4).and_then(|b| b.try_into().ok()).map(|b| u32::from_le_bytes(b) as usize).ok_or_else(short)
}

fn stl(data: &[u8]) -> Result<Vec<[P3; 3]>, String> {
    let count = u32_at(data, 80).unwrap_or(0);
    // Text files start with "solid", but so do some binary ones. Their length tells.
    if data.len() >= 84 && data.len() == 84 + count * 50 || !data.starts_with(b"solid") {
        return (0..count.min(data.len() / 50))
            .map(|i| {
                let at = 84 + i * 50 + 12;
                let mut t = [[0.0; 3]; 3];
                for (k, v) in t.iter_mut().flatten().enumerate() {
                    *v = f32_at(data, at + k * 4)?;
                }
                Ok(t)
            })
            .collect();
    }
    let text = String::from_utf8_lossy(data);
    let points: Vec<P3> = text.lines().filter_map(|l| three(l.trim().strip_prefix("vertex")?)).collect();
    Ok(points.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect())
}

/// The first three numbers of a line.
fn three(s: &str) -> Option<P3> {
    let mut w = s.split_whitespace().map(|w| w.parse::<f32>());
    Some([w.next()?.ok()?, w.next()?.ok()?, w.next()?.ok()?])
}

/// A flat shape with any number of corners as triangles.
fn fan(p: &[P3]) -> impl Iterator<Item = [P3; 3]> + '_ {
    (2..p.len()).map(|k| [p[0], p[k - 1], p[k]])
}

fn obj(text: &str) -> Vec<[P3; 3]> {
    let (mut points, mut out) = (Vec::new(), Vec::new());
    for l in text.lines() {
        if let Some(p) = l.strip_prefix("v ").and_then(three) {
            points.push(p);
        } else if let Some(f) = l.strip_prefix("f ") {
            // Numbers count from 1, or backwards from the end when negative.
            let corner = |w: &str| {
                let i: i64 = w.split('/').next()?.parse().ok()?;
                let i = if i < 0 { points.len() as i64 + i } else { i - 1 };
                points.get(usize::try_from(i).ok()?).copied()
            };
            let corners: Vec<P3> = f.split_whitespace().filter_map(corner).collect();
            out.extend(fan(&corners));
        }
    }
    out
}

fn ply(data: &[u8]) -> Result<Vec<[P3; 3]>, String> {
    const END: &[u8] = b"end_header";
    let end = data.windows(END.len()).position(|w| w == END).ok_or("This PLY file has no header")?;
    let start = end + data[end..].iter().position(|b| *b == b'\n').ok_or_else(short)? + 1;
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let binary = head.contains("format binary_little_endian");
    if head.contains("format binary_big_endian") {
        return Err("PLY files with big-endian numbers can't be opened".into());
    }
    // Elements in the order of the file, each with its properties.
    let mut elements: Vec<(String, usize, Vec<Vec<String>>)> = Vec::new();
    for l in head.lines() {
        let w: Vec<String> = l.split_whitespace().map(String::from).collect();
        match w.first().map(String::as_str) {
            Some("element") if w.len() == 3 => elements.push((w[1].clone(), w[2].parse().map_err(|_| "Bad PLY header")?, vec![])),
            Some("property") => {
                if let Some(e) = elements.last_mut() {
                    e.2.push(w[1..].to_vec());
                }
            }
            _ => {}
        }
    }
    let mut at = start;
    let words = String::from_utf8_lossy(if binary { &[] } else { &data[start..] }).into_owned();
    let mut words = words.split_whitespace();
    let mut number = |kind: &str| -> Result<f64, String> {
        if !binary {
            return words.next().and_then(|w| w.parse().ok()).ok_or_else(short);
        }
        let size = match kind {
            "char" | "uchar" | "int8" | "uint8" => 1,
            "short" | "ushort" | "int16" | "uint16" => 2,
            "double" | "float64" => 8,
            _ => 4,
        };
        let b = data.get(at..at + size).ok_or_else(short)?;
        at += size;
        Ok(match kind {
            "char" | "int8" => f64::from(b[0] as i8),
            "uchar" | "uint8" => f64::from(b[0]),
            "short" | "int16" => f64::from(i16::from_le_bytes([b[0], b[1]])),
            "ushort" | "uint16" => f64::from(u16::from_le_bytes([b[0], b[1]])),
            "int" | "int32" => f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            "uint" | "uint32" => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            "double" | "float64" => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            _ => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        })
    };
    let (mut points, mut out) = (Vec::<P3>::new(), Vec::new());
    for (name, count, props) in &elements {
        for _ in 0..*count {
            let mut p = [0.0f32; 3];
            for prop in props {
                if prop[0] == "list" && prop.len() == 4 {
                    let n = number(&prop[1])? as usize;
                    let corners: Vec<usize> = (0..n).map(|_| number(&prop[2]).map(|v| v as usize)).collect::<Result<_, _>>()?;
                    if name == "face" && prop[3].starts_with("vert") {
                        let corners: Vec<P3> = corners.iter().filter_map(|i| points.get(*i).copied()).collect();
                        out.extend(fan(&corners));
                    }
                } else {
                    let v = number(&prop[0])? as f32;
                    if let Some(i) = ["x", "y", "z"].iter().position(|n| prop.last().is_some_and(|l| l == n)) {
                        p[i] = v;
                    }
                }
            }
            if name == "vertex" {
                points.push(p);
            }
        }
    }
    Ok(out)
}

/// A move, turn and stretch: three axes and an origin.
type Matrix = [[f32; 3]; 4];
const STILL: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]];

fn moved(m: &Matrix, p: P3) -> P3 {
    [0, 1, 2].map(|i| m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2] + m[3][i])
}
/// First `b`, then `a`.
fn both(a: &Matrix, b: &Matrix) -> Matrix {
    let turn = |v: P3| [0, 1, 2].map(|i| a[0][i] * v[0] + a[1][i] * v[1] + a[2][i] * v[2]);
    [turn(b[0]), turn(b[1]), turn(b[2]), moved(a, b[3])]
}

fn glb(data: &[u8]) -> Result<Vec<[P3; 3]>, String> {
    if !data.starts_with(b"glTF") {
        return Err("This is not a GLB file".into());
    }
    let len = u32_at(data, 12)?;
    let text = data.get(20..20 + len).ok_or_else(short)?;
    let json: serde_json::Value = serde_json::from_slice(text).map_err(|_| "The description inside the GLB file is damaged")?;
    let bin = data.get(20 + len + 8..).unwrap_or(&[]);
    if json["extensionsRequired"].as_array().is_some_and(|l| l.iter().any(|e| e.as_str().is_some_and(|s| s.contains("draco") || s.contains("meshopt")))) {
        return Err("This GLB file is compressed. Save it without Draco or Meshopt compression and try again.".into());
    }
    let whole = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
    // Numbers of an accessor, `per` for each item.
    let numbers = |i: usize, per: usize| -> Result<Vec<f32>, String> {
        let a = &json["accessors"][i];
        let view = &json["bufferViews"][whole(&a["bufferView"])];
        let kind = whole(&a["componentType"]);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let start = whole(&view["byteOffset"]) + whole(&a["byteOffset"]);
        let stride = view["byteStride"].as_u64().map_or(size * per, |s| s as usize);
        let count = whole(&a["count"]);
        if count.saturating_mul(stride) > bin.len() + stride {
            return Err(short());
        }
        let mut out = Vec::with_capacity(count * per);
        for k in 0..count {
            for c in 0..per {
                let at = start + k * stride + c * size;
                let b = bin.get(at..at + size).ok_or_else(short)?;
                out.push(match size {
                    1 => f32::from(b[0]),
                    2 => f32::from(u16::from_le_bytes([b[0], b[1]])),
                    _ if kind == 5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                    _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                });
            }
        }
        Ok(out)
    };
    let list = |v: &serde_json::Value| -> Vec<usize> { v.as_array().into_iter().flatten().map(whole).collect() };
    let floats = |v: &serde_json::Value| -> Vec<f32> { v.as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32).collect() };
    // Metres with Y up become millimetres with Z up.
    let top: Matrix = [[1000.0, 0.0, 0.0], [0.0, 0.0, 1000.0], [0.0, -1000.0, 0.0], [0.0; 3]];
    let scene = &json["scenes"][whole(&json["scene"])]["nodes"];
    let mut todo: Vec<(usize, Matrix, u32)> = list(scene).into_iter().map(|n| (n, top, 0)).collect();
    let mut out = Vec::new();
    while let Some((n, above, depth)) = todo.pop() {
        let node = &json["nodes"][n];
        let mut own = STILL;
        if let [a, b, c, _, d, e, f, _, g, h, i, _, x, y, z, _] = floats(&node["matrix"])[..] {
            own = [[a, b, c], [d, e, f], [g, h, i], [x, y, z]];
        } else {
            if let [x, y, z, w] = floats(&node["rotation"])[..] {
                own = [
                    [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
                    [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
                    [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
                    [0.0; 3],
                ];
            }
            if let [x, y, z] = floats(&node["scale"])[..] {
                for (axis, k) in [x, y, z].into_iter().enumerate() {
                    own[axis] = own[axis].map(|v| v * k);
                }
            }
            if let [x, y, z] = floats(&node["translation"])[..] {
                own[3] = [x, y, z];
            }
        }
        let here = both(&above, &own);
        // A damaged file could go around in circles.
        if depth < 64 {
            todo.extend(list(&node["children"]).into_iter().map(|c| (c, here, depth + 1)));
        }
        if node["mesh"].is_null() {
            continue;
        }
        for prim in json["meshes"][whole(&node["mesh"])]["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 || prim["attributes"]["POSITION"].is_null() {
                continue;
            }
            let points: Vec<P3> = numbers(whole(&prim["attributes"]["POSITION"]), 3)?.chunks_exact(3).map(|c| moved(&here, [c[0], c[1], c[2]])).collect();
            let order: Vec<usize> = if prim["indices"].is_null() {
                (0..points.len()).collect()
            } else {
                numbers(whole(&prim["indices"]), 1)?.into_iter().map(|v| v as usize).collect()
            };
            out.extend(order.chunks_exact(3).filter_map(|c| Some([*points.get(c[0])?, *points.get(c[1])?, *points.get(c[2])?])));
        }
    }
    Ok(out)
}

/// The content of one file in a ZIP archive.
fn from_zip(data: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<u8>, String> {
    let word = |at: usize| data.get(at..at + 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))).ok_or_else(short);
    let end = data.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("This is not a 3MF file")?;
    let mut at = u32_at(data, end + 16)?;
    for _ in 0..word(end + 10)? {
        if data.get(at..at + 4) != Some(b"PK\x01\x02") {
            break;
        }
        let (name_len, extra, note) = (word(at + 28)?, word(at + 30)?, word(at + 32)?);
        let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + name_len).ok_or_else(short)?).into_owned();
        if wanted(&name) {
            let (method, packed, local) = (word(at + 10)?, u32_at(data, at + 20)?, u32_at(data, at + 42)?);
            let start = local + 30 + word(local + 26)? + word(local + 28)?;
            let body = data.get(start..start + packed).ok_or_else(short)?;
            if method == 0 {
                return Ok(body.to_vec());
            }
            let mut out = Vec::new();
            // A small file can unpack to an enormous one, so there is a limit.
            flate2::read::DeflateDecoder::new(body).take(1 << 30).read_to_end(&mut out).map_err(|_| "The 3MF file is damaged")?;
            return Ok(out);
        }
        at += 46 + name_len + extra + note;
    }
    Err("There is no model in this 3MF file".into())
}

fn kids<'a>(n: &'a xml::Node, name: &'a str) -> impl Iterator<Item = &'a xml::Node> {
    n.children.iter().filter(move |k| k.name == name)
}
fn find<'a>(n: &'a xml::Node, name: &'a str) -> Option<&'a xml::Node> {
    kids(n, name).next()
}

fn three_mf(data: &[u8]) -> Result<Vec<[P3; 3]>, String> {
    let text = from_zip(data, |n| n.to_lowercase().ends_with(".model"))?;
    let file = xml::parse(&String::from_utf8_lossy(&text))?;
    let root = find(&file, "model").ok_or("There is no model in this 3MF file")?;
    let unit = match root.attr("unit").unwrap_or("millimeter") {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0,
    };
    let matrix = |n: &xml::Node| {
        let v: Vec<f32> = n.attr("transform").unwrap_or("").split_whitespace().filter_map(|w| w.parse().ok()).collect();
        if v.len() == 12 {
            [0, 3, 6, 9].map(|i| [v[i], v[i + 1], v[i + 2]])
        } else {
            STILL
        }
    };
    let number = |n: &xml::Node, name: &str| n.attr(name).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let id = |n: &xml::Node, name: &str| n.attr(name).unwrap_or("").to_string();
    let resources = find(root, "resources");
    let objects: HashMap<String, &xml::Node> = resources.into_iter().flat_map(|r| kids(r, "object")).map(|o| (id(o, "id"), o)).collect();
    let scale = STILL.map(|a| a.map(|v| v * unit));
    let build = find(root, "build");
    let mut todo: Vec<(String, Matrix, u32)> =
        build.into_iter().flat_map(|b| kids(b, "item")).map(|i| (id(i, "objectid"), both(&scale, &matrix(i)), 0)).collect();
    if todo.is_empty() {
        todo = objects.keys().map(|k| (k.clone(), scale, 0)).collect();
    }
    let mut out = Vec::new();
    while let Some((name, here, depth)) = todo.pop() {
        let Some(o) = objects.get(&name) else { continue };
        if let Some(c) = find(o, "components").filter(|_| depth < 32) {
            todo.extend(kids(c, "component").map(|k| (id(k, "objectid"), both(&here, &matrix(k)), depth + 1)));
        }
        let Some(mesh) = find(o, "mesh") else { continue };
        let points: Vec<P3> = find(mesh, "vertices")
            .into_iter()
            .flat_map(|v| kids(v, "vertex"))
            .map(|v| moved(&here, [number(v, "x"), number(v, "y"), number(v, "z")]))
            .collect();
        for t in find(mesh, "triangles").into_iter().flat_map(|v| kids(v, "triangle")) {
            let corner = |n: &str| points.get(number(t, n) as usize).copied();
            if let (Some(a), Some(b), Some(c)) = (corner("v1"), corner("v2"), corner("v3")) {
                out.push([a, b, c]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(s: &Solid) -> [f32; 3] {
        let all = || s.tris.iter().flatten();
        [0, 1, 2].map(|i| all().map(|p| p[i]).fold(f32::MIN, f32::max) - all().map(|p| p[i]).fold(f32::MAX, f32::min))
    }

    #[test]
    fn text_and_binary_stl() {
        let text = "solid part\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 20 5\nendloop\nendfacet\nendsolid";
        assert_eq!(size(&read(text.as_bytes(), "STL").unwrap()), [10.0, 20.0, 5.0]);
        let mut b = vec![b's'; 80];
        b.extend(1u32.to_le_bytes());
        [0.0f32, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0, 5.0].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([0, 0]);
        assert_eq!(size(&read(&b, "stl").unwrap()), [3.0, 4.0, 5.0]);
    }

    #[test]
    fn obj_with_four_corners_and_backward_numbers() {
        let s = read(b"v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\nf 1/1 2/2 3/3 4/4\nf -4 -3 -2\n", "obj").unwrap();
        assert_eq!((s.tris.len(), size(&s)), (3, [2.0, 3.0, 0.0]));
    }

    #[test]
    fn ply_as_text_and_as_numbers() {
        let head = |f: &str| {
            format!("ply\nformat {f} 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n")
        };
        let s = read((head("ascii") + "0 0 0\n4 0 0\n0 5 6\n3 0 1 2\n").as_bytes(), "ply").unwrap();
        assert_eq!(size(&s), [4.0, 5.0, 6.0]);
        let mut b = head("binary_little_endian").into_bytes();
        [0.0f32, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 5.0, 6.0].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.push(3);
        [0i32, 1, 2].iter().for_each(|v| b.extend(v.to_le_bytes()));
        assert_eq!(read(&b, "ply").unwrap(), s);
    }

    #[test]
    fn three_mf_with_units_and_a_moved_copy() {
        let xml = r#"<?xml version="1.0"?><model unit="centimeter"><resources><object id="1"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="2" z="3"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources><build><item objectid="1"/><item objectid="1" transform="1 0 0 0 1 0 0 0 1 4 0 0"/></build></model>"#;
        // A ZIP archive with one file that isn't packed.
        let name = b"3D/3dmodel.model";
        let mut z = b"PK\x03\x04".to_vec();
        z.extend([0; 22]);
        z.extend((name.len() as u16).to_le_bytes());
        z.extend([0; 2]);
        z.extend(name);
        z.extend(xml.as_bytes());
        let list = z.len() as u32;
        z.extend(b"PK\x01\x02");
        z.extend([0; 16]);
        z.extend((xml.len() as u32).to_le_bytes());
        z.extend((xml.len() as u32).to_le_bytes());
        z.extend((name.len() as u16).to_le_bytes());
        z.extend([0; 16]);
        z.extend(name);
        z.extend(b"PK\x05\x06");
        z.extend([0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0]);
        z.extend(list.to_le_bytes());
        z.extend([0; 2]);
        let s = read(&z, "3mf").unwrap();
        assert_eq!((s.tris.len(), size(&s)), (2, [50.0, 20.0, 30.0]));
    }

    #[test]
    fn broken_files_give_a_sentence() {
        for (data, ext) in [(&b"glTF"[..], "glb"), (b"solid", "stl"), (b"", "obj"), (b"ply", "ply"), (b"PK", "3mf"), (b"x", "step")] {
            assert!(read(data, ext).is_err(), "{ext}");
        }
    }
}
