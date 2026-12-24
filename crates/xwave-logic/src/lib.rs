//! The game rules. No rendering, no clock, no randomness, no floats:
//! the same commands always give the same result on every machine, which is
//! what lets a future multiplayer mode send only commands over the network.
pub mod map;
pub mod path;
pub mod rules;
pub mod world;

pub use map::{Cell, Map, Terrain};
pub use rules::{Rules, UnitType};
pub use world::{Command, Event, Player, Pos, UNIT, Unit, UnitId, World};

pub const TICKS_PER_SECOND: u32 = 30;
