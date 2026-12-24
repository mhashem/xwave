//! Unit statistics, loaded from `units.ini`.

use crate::world::UNIT;
use xwave_formats::ini::{self, IniError};

/// Distances are fixed-point: [`UNIT`] is one cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitType {
    pub name: String,
    pub health: i32,
    pub speed: i32,
    pub damage: i32,
    pub range: i32,
    pub reload: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Rules {
    pub units: Vec<UnitType>,
}

impl Rules {
    pub fn parse(text: &str) -> Result<Self, IniError> {
        let mut units = Vec::new();
        for block in ini::parse(text)?.iter().filter(|b| b.kind.eq_ignore_ascii_case("unit")) {
            let weapon = block.child("Weapon").ok_or_else(|| IniError {
                line: block.line,
                message: format!("unit '{}' has no Weapon", block.name),
            })?;
            units.push(UnitType {
                name: block.name.clone(),
                health: block.get("Health")?,
                speed: to_fixed(block.get("Speed")?),
                damage: weapon.get("Damage")?,
                range: to_fixed(weapon.get("Range")?),
                reload: weapon.get("Reload")?,
            });
        }
        Ok(Self { units })
    }

    /// Finds the type whose name starts with a map letter.
    pub fn by_letter(&self, letter: char) -> Option<usize> {
        self.units
            .iter()
            .position(|u| u.name.chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&letter)))
    }
}

/// Floats exist only here, at load time; the simulation itself has none.
fn to_fixed(cells: f64) -> i32 {
    (cells * f64::from(UNIT)).round() as i32
}
