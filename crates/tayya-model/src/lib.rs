//! The project itself: parameters, styles, materials, drawn objects, parametric
//! components, every kind of drawing, and saving and opening files.
//! Nothing in here knows about windows or buttons.

pub mod braille;
pub mod codes;
pub mod component;
pub mod drawing;
pub mod edit;
pub mod expr;
pub mod goods;
pub mod material;
pub mod naming;
pub mod object;
pub mod params;
pub mod project;
pub mod relations;
pub mod style;

pub use component::{ComponentDef, Instance, Placement, PointRef};
pub use drawing::*;
pub use goods::Goods;
pub use material::Material;
pub use object::*;
pub use params::{Param, ParamTable};
pub use project::{Drawing, DrawingId, DrawingKind, Evaluated, History, Project};
pub use style::{Process, Style, StyleId};
