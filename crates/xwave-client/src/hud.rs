//! The on-screen panels: your side, the selected units, and the result.
use crate::{
    Game, LOCAL_PLAYER, Selection,
    models::{self, Faction},
};
use bevy::{prelude::*, text::FontSize};
use std::collections::BTreeMap;

const INK: Color = Color::srgba(0.09, 0.06, 0.12, 0.88);
const PAPER: Color = Color::srgb(0.95, 0.88, 0.80);
const FADED: Color = Color::srgb(0.72, 0.63, 0.64);

/// For each selected unit type: how many, their health, and their full health.
type Groups = BTreeMap<String, (usize, i32, i32)>;

#[derive(Resource)]
pub struct Fonts {
    regular: Handle<Font>,
    bold: Handle<Font>,
}

impl Fonts {
    pub fn text(
        &self,
        content: impl Into<String>,
        size: f32,
        bold: bool,
        color: Color,
    ) -> impl Bundle {
        let font = if bold { &self.bold } else { &self.regular };
        (
            Text::new(content),
            TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() },
            TextColor(color),
        )
    }
}

#[derive(Component)]
pub struct Cards;

#[derive(Component)]
pub struct Tally;

#[derive(Component)]
pub struct Banner;

pub fn load_fonts(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let mut load = |bytes: &[u8]| fonts.add(Font::from_bytes(bytes.to_vec()));
    commands.insert_resource(Fonts {
        regular: load(include_bytes!("../../../assets/fonts/ChakraPetch-Regular.ttf")),
        bold: load(include_bytes!("../../../assets/fonts/ChakraPetch-SemiBold.ttf")),
    });
}

pub fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    let side = Faction::of(LOCAL_PLAYER);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(18),
                left: px(18),
                padding: UiRect::axes(px(16), px(10)),
                border: UiRect::left(px(4)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(side.color()),
        ))
        .with_children(|panel| {
            panel.spawn(fonts.text(side.name(), 20.0, true, PAPER));
            panel.spawn((fonts.text("", 15.0, false, FADED), Tally));
        });
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(18),
            left: px(18),
            column_gap: px(10),
            ..default()
        },
        Cards,
    ));
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: percent(34),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((
            fonts.text("", 72.0, true, PAPER),
            Node { padding: UiRect::axes(px(40), px(12)), ..default() },
            BackgroundColor(INK),
            Visibility::Hidden,
            Banner,
        ));
}

pub fn update_status(
    game: Res<Game>,
    mut tally: Single<&mut Text, (With<Tally>, Without<Banner>)>,
    banner: Single<(&mut Text, &mut Visibility), With<Banner>>,
) {
    let mine = game.world.units().filter(|(_, u)| u.owner == LOCAL_PLAYER).count();
    let theirs = game.world.units().count() - mine;
    let line = format!("Units {mine}   Enemies {theirs}");
    if tally.0 != line {
        tally.0 = line;
    }
    if let Some(winner) = game.world.winner() {
        let (mut text, mut visibility) = banner.into_inner();
        let result = if winner == LOCAL_PLAYER { "VICTORY" } else { "DEFEAT" };
        if text.0 != result {
            text.0 = result.into();
            *visibility = Visibility::Visible;
        }
    }
}

/// Rebuilds the cards, but only when what they show has changed.
pub fn update_cards(
    mut commands: Commands,
    fonts: Res<Fonts>,
    game: Res<Game>,
    selection: Res<Selection>,
    cards: Single<Entity, With<Cards>>,
    mut shown: Local<Option<Groups>>,
) {
    let mut groups = Groups::new();
    for unit in selection.0.iter().filter_map(|&id| game.world.unit(id)) {
        let kind = game.world.type_of(unit);
        let group = groups.entry(kind.name.clone()).or_default();
        *group = (group.0 + 1, group.1 + unit.health, group.2 + kind.health);
    }
    if shown.as_ref() == Some(&groups) {
        return;
    }
    let color = Faction::of(LOCAL_PLAYER).color();
    commands.entity(*cards).despawn_children().with_children(|row| {
        if groups.is_empty() {
            row.spawn((
                Node { padding: UiRect::axes(px(16), px(10)), ..default() },
                BackgroundColor(INK),
            ))
            .with_child(fonts.text(
                "Drag to select units, then right-click to move or attack",
                16.0,
                false,
                FADED,
            ));
        }
        for (name, (count, health, full)) in &groups {
            row.spawn((
                Node {
                    width: px(210),
                    padding: UiRect::axes(px(16), px(12)),
                    border: UiRect::top(px(4)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                },
                BackgroundColor(INK),
                BorderColor::all(color),
            ))
            .with_children(|card| {
                let title = if *count > 1 { format!("{name}  x{count}") } else { name.clone() };
                card.spawn(fonts.text(title, 20.0, true, PAPER));
                card.spawn(fonts.text(models::look(name).role, 15.0, false, FADED));
                card.spawn((
                    Node { height: px(6), margin: UiRect::top(px(8)), ..default() },
                    BackgroundColor(Color::srgb(0.24, 0.17, 0.27)),
                ))
                .with_child((
                    Node {
                        width: percent(100.0 * *health as f32 / *full as f32),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Faction::of(LOCAL_PLAYER).bright()),
                ));
            });
        }
    });
    *shown = Some(groups);
}
