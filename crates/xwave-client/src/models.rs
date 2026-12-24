//! The units. The sea dried up long ago; its people rebuilt their ships into
//! machines that skate, crawl and wade across the salt.
//!
//! Every model faces -z and stands on y = 0. One cell is 1.0 wide.
use crate::sculpt::{Sculpt, ring_y, ring_z};
use bevy::prelude::*;

/// The look of a side. Shapes differ as well as colours, so the sides can be
/// told apart without relying on colour alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Faction {
    /// Tidewrights: round, swept sails.
    Tidewright,
    /// Kiln: split, angular sails.
    Kiln,
}

impl Faction {
    pub fn of(owner: u8) -> Self {
        if owner == 0 { Self::Tidewright } else { Self::Kiln }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Tidewright => "TIDEWRIGHTS",
            Self::Kiln => "KILN",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::Tidewright => Color::srgb(0.04, 0.50, 0.50),
            Self::Kiln => Color::srgb(0.86, 0.27, 0.14),
        }
    }

    /// For rings and bars, which must stand out against the salt.
    pub fn bright(self) -> Color {
        match self {
            Self::Tidewright => Color::srgb(0.0, 0.85, 0.78),
            Self::Kiln => Color::srgb(1.0, 0.25, 0.08),
        }
    }

    pub fn glow(self) -> LinearRgba {
        match self {
            Self::Tidewright => LinearRgba::rgb(0.5, 6.0, 5.0),
            Self::Kiln => LinearRgba::rgb(9.0, 2.2, 0.3),
        }
    }
}

const BONE: Color = Color::srgb(0.90, 0.84, 0.72);
const IRON: Color = Color::srgb(0.20, 0.19, 0.25);
const BRASS: Color = Color::srgb(0.62, 0.43, 0.20);

/// How a part moves relative to the unit's body.
#[derive(Clone, Copy, PartialEq)]
pub enum Joint {
    Fixed,
    /// Turns to face what the unit shoots at.
    Turret,
    /// Swings while walking; `phase` offsets it from the other legs.
    Leg {
        phase: f32,
    },
}

/// One moving piece of a model, drawn around its `pivot`.
pub struct Part {
    pub shape: Sculpt,
    pub glows: bool,
    pub joint: Joint,
    pub pivot: Vec3,
}

impl Part {
    fn new(joint: Joint, pivot: Vec3) -> Self {
        Self { shape: Sculpt::default(), glows: false, joint, pivot }
    }

    fn glowing(joint: Joint, pivot: Vec3) -> Self {
        Self { glows: true, ..Self::new(joint, pivot) }
    }
}

/// What the client knows about a unit type beyond its statistics.
pub struct Look {
    pub role: &'static str,
    /// Where the health bar floats.
    pub height: f32,
    pub muzzle: Vec3,
    pub weapon: Weapon,
    pub build: fn(Faction) -> Vec<Part>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Bolt,
    Shell,
    Beam,
}

pub fn look(name: &str) -> Look {
    match name {
        "Dustrunner" => Look {
            role: "Fast scout",
            height: 1.0,
            muzzle: Vec3::new(0.0, 0.26, -0.6),
            weapon: Weapon::Bolt,
            build: dustrunner,
        },
        "Heronmast" => Look {
            role: "Long-range beam",
            height: 1.75,
            muzzle: Vec3::new(0.0, 1.3, -0.6),
            weapon: Weapon::Beam,
            build: heronmast,
        },
        // Also the stand-in for a unit that has rules but no model yet.
        _ => Look {
            role: "Siege crawler",
            height: 1.15,
            muzzle: Vec3::new(0.0, 0.95, -0.55),
            weapon: Weapon::Shell,
            build: bulwark,
        },
    }
}

/// A land yacht: slim hull, two runners and a leaning sail.
fn dustrunner(side: Faction) -> Vec<Part> {
    let v = Vec3::new;
    let mut body = Part::new(Joint::Fixed, Vec3::ZERO);
    let s = &mut body.shape;
    let hull = [
        (-0.58, 0.02, 0.02, 0.24),
        (-0.34, 0.09, 0.07, 0.25),
        (0.0, 0.14, 0.11, 0.27),
        (0.28, 0.11, 0.09, 0.28),
        (0.46, 0.05, 0.05, 0.31),
    ];
    s.loft(&hull.map(|(z, rx, ry, y)| ring_z(v(0.0, y, z), rx, ry, 8)), BONE);
    s.dome(v(0.0, 0.34, -0.1), v(0.08, 0.09, 0.17), 0.0, IRON); // cockpit
    for x in [-0.36, 0.36] {
        let runner = [
            (-0.46, 0.012, 0.012, 0.14),
            (-0.26, 0.05, 0.035, 0.08),
            (0.2, 0.055, 0.04, 0.08),
            (0.38, 0.02, 0.02, 0.12),
        ];
        s.loft(&runner.map(|(z, rx, ry, y)| ring_z(v(x, y, z), rx, ry, 6)), side.color());
        s.tube(v(x * 0.2, 0.29, -0.12), v(x, 0.11, -0.16), 0.022, 0.018, IRON);
        s.tube(v(x * 0.2, 0.29, 0.18), v(x, 0.11, 0.14), 0.022, 0.018, IRON);
    }
    s.tube(v(0.0, 0.3, 0.1), v(0.0, 0.95, 0.24), 0.018, 0.01, BRASS); // mast
    let thin = v(0.018, 0.0, 0.0);
    match side {
        Faction::Tidewright => {
            let sail = [
                v(0.0, 0.42, 0.14),
                v(0.0, 0.92, 0.24),
                v(0.0, 0.84, 0.42),
                v(0.0, 0.66, 0.54),
                v(0.0, 0.42, 0.56),
            ];
            s.plate(&sail, thin, side.color());
        }
        Faction::Kiln => {
            for x in [-0.09, 0.09] {
                let sail = [v(x * 0.4, 0.4, 0.12), v(x * 2.2, 0.9, 0.34), v(x, 0.44, 0.6)];
                s.plate(&sail, thin, side.color());
            }
        }
    }
    let mut lamp = Part::glowing(Joint::Fixed, Vec3::ZERO);
    lamp.shape.tube(v(0.0, 0.31, 0.45), v(0.0, 0.31, 0.51), 0.045, 0.03, Color::WHITE);
    lamp.shape.dome(v(0.0, 0.25, -0.56), Vec3::splat(0.035), -0.9, Color::WHITE);
    vec![body, lamp]
}

/// A six-legged shell carrying a mortar on its back.
fn bulwark(side: Faction) -> Vec<Part> {
    let v = Vec3::new;
    let mut body = Part::new(Joint::Fixed, Vec3::ZERO);
    let s = &mut body.shape;
    s.dome(v(0.0, 0.34, 0.02), v(0.34, 0.2, 0.42), -0.75, IRON);
    s.dome(v(0.0, 0.36, 0.04), v(0.38, 0.27, 0.45), 0.0, side.color());
    // Overlapping bands, like an armoured back.
    for (z, w, h) in [(-0.24, 0.32, 0.25), (0.05, 0.4, 0.3), (0.32, 0.3, 0.23)] {
        let band = [-0.045, 0.045].map(|dz| ring_z(v(0.0, 0.37, z + dz), w, h, 12));
        s.loft(&band, BONE);
    }
    s.loft(
        &[(-0.38, 0.17, 0.09), (-0.54, 0.1, 0.05)]
            .map(|(z, rx, ry)| ring_z(v(0.0, 0.34, z), rx, ry, 8)),
        IRON,
    );
    if side == Faction::Kiln {
        for x in [-0.13, 0.13] {
            s.tube(v(x, 0.42, -0.36), v(x * 1.9, 0.62, -0.5), 0.035, 0.006, BONE); // horns
        }
    }
    let mut eyes = Part::glowing(Joint::Fixed, Vec3::ZERO);
    for x in [-0.07, 0.07] {
        eyes.shape.dome(v(x, 0.36, -0.52), Vec3::splat(0.032), -0.9, Color::WHITE);
    }

    let mount = v(0.0, 0.64, 0.08);
    let mut mortar = Part::new(Joint::Turret, mount);
    let aim = v(0.0, 0.5, -0.87);
    let m = &mut mortar.shape;
    m.loft(
        &[ring_y(v(0.0, -0.05, 0.0), 0.2, 0.2, 8), ring_y(v(0.0, 0.05, 0.0), 0.15, 0.15, 8)],
        IRON,
    );
    m.tube(aim * -0.14, aim * 0.5, 0.105, 0.075, IRON);
    m.tube(aim * 0.12, aim * 0.22, 0.12, 0.12, BRASS);
    m.tube(aim * 0.48, aim * 0.62, 0.095, 0.115, BRASS);
    let mut fire = Part::glowing(Joint::Turret, mount);
    fire.shape.tube(aim * 0.6, aim * 0.63, 0.07, 0.07, Color::WHITE);

    let mut parts = vec![body, eyes, mortar, fire];
    for (i, z) in [-0.26, 0.04, 0.33].into_iter().enumerate() {
        for x in [-1.0, 1.0] {
            let spread = (i as f32 - 1.0) * 0.13;
            // Neighbouring legs step in turn, three at a time.
            let phase = if (i % 2 == 0) == (x > 0.0) { 0.0 } else { std::f32::consts::PI };
            let mut leg = Part::new(Joint::Leg { phase }, v(x * 0.3, 0.34, z));
            let (knee, foot) = (v(x * 0.2, 0.12, spread * 0.6), v(x * 0.3, -0.34, spread * 1.3));
            leg.shape.tube(Vec3::ZERO, knee, 0.055, 0.045, IRON);
            leg.shape.dome(knee, Vec3::splat(0.06), -0.8, BRASS);
            leg.shape.tube(knee, foot, 0.05, 0.018, BONE);
            parts.push(leg);
        }
    }
    parts
}

/// A tall three-legged wader with a lens for a head.
fn heronmast(side: Faction) -> Vec<Part> {
    let v = Vec3::new;
    let hip = 0.95;
    let mut body = Part::new(Joint::Fixed, Vec3::ZERO);
    let s = &mut body.shape;
    s.loft(
        &[(0.8, 0.06), (0.88, 0.17), (1.0, 0.2), (1.08, 0.1), (1.2, 0.05)]
            .map(|(y, r)| ring_y(v(0.0, y, 0.0), r, r, 8)),
        side.color(),
    );
    s.loft(&[0.93, 0.97].map(|y| ring_y(v(0.0, y, 0.0), 0.215, 0.215, 8)), BRASS);

    let neck = v(0.0, 1.3, 0.0);
    let mut head = Part::new(Joint::Turret, neck);
    let h = &mut head.shape;
    let skull = [
        (0.24, 0.03, 0.03, 0.04),
        (0.1, 0.11, 0.1, 0.02),
        (-0.08, 0.13, 0.11, 0.0),
        (-0.26, 0.07, 0.06, 0.0),
    ];
    h.loft(&skull.map(|(z, rx, ry, y)| ring_z(v(0.0, y, z), rx, ry, 8)), BONE);
    h.tube(v(0.0, 0.0, -0.2), v(0.0, 0.0, -0.56), 0.05, 0.022, IRON);
    h.tube(v(0.0, 0.0, -0.3), v(0.0, 0.0, -0.35), 0.075, 0.075, BRASS);
    let thin = v(0.016, 0.0, 0.0);
    match side {
        Faction::Tidewright => {
            let crest =
                [v(0.0, 0.08, -0.1), v(0.0, 0.32, 0.16), v(0.0, 0.3, 0.36), v(0.0, 0.05, 0.22)];
            h.plate(&crest, thin, side.color());
        }
        Faction::Kiln => {
            for tilt in [-0.12, 0.12] {
                let crest =
                    [v(tilt * 0.3, 0.07, -0.06), v(tilt * 1.6, 0.4, 0.3), v(tilt * 0.3, 0.05, 0.2)];
                h.plate(&crest, thin, side.color());
            }
        }
    }
    let mut lens = Part::glowing(Joint::Turret, neck);
    lens.shape.dome(v(0.0, 0.0, -0.57), Vec3::splat(0.035), -0.9, Color::WHITE);
    for x in [-0.115, 0.115] {
        lens.shape.dome(v(x, 0.02, -0.08), Vec3::splat(0.03), -0.9, Color::WHITE);
    }

    let mut parts = vec![body, head, lens];
    for (i, angle) in [0.0_f32, 2.1, 4.2].into_iter().enumerate() {
        let out = v(angle.sin(), 0.0, angle.cos());
        let mut leg = Part::new(Joint::Leg { phase: i as f32 * 2.1 }, out * 0.12 + Vec3::Y * hip);
        let (knee, foot) = (out * 0.24 - Vec3::Y * 0.36, out * 0.32 - Vec3::Y * hip);
        leg.shape.tube(Vec3::ZERO, knee, 0.045, 0.035, IRON);
        leg.shape.dome(knee, Vec3::splat(0.05), -0.8, BRASS);
        leg.shape.tube(knee, foot, 0.035, 0.018, BONE);
        leg.shape.dome(foot, v(0.07, 0.04, 0.07), 0.0, IRON);
        parts.push(leg);
    }
    parts
}
