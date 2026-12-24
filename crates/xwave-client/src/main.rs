//! Draws the match and turns mouse input into commands.
//! The rules live in `xwave-logic`; nothing here decides who wins.
mod camera;
mod effects;
mod gallery;
mod hud;
mod input;
mod models;
mod sculpt;
mod terrain;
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
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "XWave".into(), ..default() }),
        ..default()
    }))
    .insert_resource(ClearColor(camera::HORIZON))
    .insert_resource(Game { world, orders: Vec::new() })
    .add_systems(Startup, camera::light);

    if std::env::args().any(|arg| arg == "gallery") {
        app.add_systems(Startup, gallery::setup).add_systems(Update, gallery::spin);
    } else {
        play(&mut app);
    }
    app.run();
    Ok(())
}

fn play(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
        .init_resource::<Selection>()
        .add_systems(PreStartup, hud::load_fonts)
        .add_systems(
            Startup,
            (camera::setup, effects::setup, hud::setup, terrain::setup, view::setup, thicker_lines),
        )
        .add_systems(FixedUpdate, view::tick)
        .add_systems(
            Update,
            (
                camera::control,
                (input::select, input::order),
                (view::place_units, view::move_joints, view::draw_overlays).chain(),
                (effects::animate_particles, effects::animate_shots),
                (hud::update_status, hud::update_cards),
            ),
        );
}

/// Selection rings and health bars are drawn as lines.
fn thicker_lines(mut config: ResMut<GizmoConfigStore>) {
    config.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 4.0;
}
