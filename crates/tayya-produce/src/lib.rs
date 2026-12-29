//! From the flat box to production: sheet layouts, nesting, cost, dieboards, stripping
//! tools, counterplates and tool paths. Everything comes back as plain drawing objects or
//! numbers; nothing in here knows about windows or file formats.

mod artwork;
mod blank;
mod cam;
mod cost;
mod counterplate;
mod die;
mod layout;
mod lines;
mod nest;
mod parts;
mod profile;
mod run;
mod shape;
mod steel;
mod strip;
mod varnish;

pub use artwork::artwork;
pub use blank::{blank, glue_marks, Blank};
pub use cam::{default_tools, gcode, hpgl, plan, Pass, Plan};
pub use cost::{cost, CostInput, COST_FUNCTIONS};
pub use counterplate::{counterplate, PlateWork};
pub use die::{dieboard, DieWork, RuleLine};
pub use layout::{array, automatic, better, check, for_machine, layout_objects, nest_on, refill, stats, trimmed, Candidate, Stats, Trouble};
pub use lines::{join, Rule};
pub use nest::{nest, Nested};
pub use parts::{parts, Part, Parts};
pub use run::{plan_run, RunPlan};
pub use steel::{steel, Steel, Step};
pub use strip::{stripping, StripWork};
pub use varnish::{varnish, VarnishWork};

#[cfg(test)]
mod testing;
