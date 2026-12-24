//! Draws the match and turns mouse input into commands.
//! The rules live in `xwave-logic`; nothing here decides who wins.
mod camera;
mod input;
mod view;

use bevy::prelude::*;
use xwave_logic::{Command, Map, Player, Rules, TICKS_PER_SECOND, UnitId, World as Match};

const MAP: &str = include_str!("../../../assets/maps/saltpan.map");
const UNITS: &str = include_str!("../../../assets/data/units.ini");

/// The side this client plays.
const LOCAL_PLAYER: Player = 0;

/// The running match, plus the orders waiting for the next tick.
#[derive(Resource)]
struct Game {
    world: Match,
    orders: Vec<Command>,
}

#[derive(Resource, Default)]
struct Selection(Vec<UnitId>);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let world = Match::new(Map::parse(MAP)?, Rules::parse(UNITS)?)?;
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "XWave".into(), ..default() }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.10, 0.09, 0.14)))
        .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
        .insert_resource(Game { world, orders: Vec::new() })
        .init_resource::<Selection>()
        .add_systems(Startup, thicker_lines)
        .add_systems(Startup, (camera::setup, view::setup))
        .add_systems(FixedUpdate, view::tick)
        .add_systems(
            Update,
            (camera::control, input::select, input::order, view::place_units, view::draw_overlays),
        )
        .run();
    Ok(())
}

/// Selection rings, health bars and shots are drawn as lines.
fn thicker_lines(mut config: ResMut<GizmoConfigStore>) {
    config.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 4.0;
}
