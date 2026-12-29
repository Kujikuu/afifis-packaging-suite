//! Turns a flat drawing into panels joined by fold lines, folds them in space,
//! and draws or exports the result. The renderer runs on the processor alone, so pictures
//! look the same on every computer and can be made without a window.

pub mod artwork;
pub mod bend;
pub mod export;
pub mod glue;
pub mod goods;
pub mod math;
pub mod mesh;
pub mod photo;
pub mod prc;
pub mod render;
pub mod sequence;
pub mod structure;
pub mod video;
pub mod web;

pub use artwork::Artwork;
pub use math::{v3, Pose, V3};
pub use mesh::{Mesh, Surface};
pub use render::{render, Frame, Scene, View};
pub use sequence::{auto_phases, state_at, total_time, Angles};
pub use structure::{Hinge, Panel, Structure};
