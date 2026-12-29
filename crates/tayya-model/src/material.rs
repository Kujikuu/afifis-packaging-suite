use serde::{Deserialize, Serialize};

/// A board the job is made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Kind of board: "Folding Carton Cardboard", "Corrugated Board", ...
    pub base: String,
    pub name: String,
    pub kind: String,
    /// Used in the formulas, and returned by `d()`.
    pub thickness: f64,
    /// Used in 3D and in production.
    pub real_thickness: f64,
    /// Grams per square metre.
    pub grammage: f64,
    /// Direction of the grain or flute, in degrees from the X axis.
    pub grain_deg: f64,
    pub front: [u8; 3],
    pub back: [u8; 3],
    pub price_per_kg: f64,
    /// Numbers of its own, like an edge crush value. Formulas use them with `board_` in front.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<(String, f64)>,
}

impl Material {
    pub fn is_corrugated(&self) -> bool {
        self.base.starts_with("Corrugated")
    }
}

impl Default for Material {
    fn default() -> Self {
        Material {
            base: "Folding Carton Cardboard".into(),
            name: "GC1 300".into(),
            kind: "Coated white back".into(),
            thickness: 0.5,
            real_thickness: 0.5,
            grammage: 300.0,
            grain_deg: 0.0,
            front: [250, 250, 248],
            back: [236, 233, 226],
            price_per_kg: 1.1,
            extra: vec![],
        }
    }
}
