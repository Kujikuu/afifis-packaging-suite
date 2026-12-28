//! Plane geometry used by the whole program: points, transforms, curves,
//! polygons and the tracing of closed regions out of loose lines.
//! Every length is in millimetres and every angle in radians unless the name says `deg`.

mod curve;
mod point;
pub mod poly;
pub mod region;

pub use curve::{arc_from_three_points, Curve};
pub use point::{pt, BBox, Xf, P2};

/// Two points closer than this are the same point.
pub const EPS: f64 = 1e-6;
