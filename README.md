# XWave

An original real-time strategy game in Rust, built on [Bevy](https://bevy.org).
It contains no code or assets from any other game.

![Battle on the salt pan](docs/battle.png)

The sea dried up long ago. Its people rebuilt their ships into machines that
skate, crawl and wade across the salt, and now two of them fight over what is
left: the round-sailed **Tidewrights** and the split-sailed **Kiln**.

![All units](docs/units.png)

| Unit | Role |
|---|---|
| Dustrunner | Fast scout: a land yacht with a light bolt gun |
| Bulwark | Siege crawler: six legs, thick shell, a mortar |
| Heronmast | Tall and fragile, with a long-range beam |

## Run

```sh
cargo run -p xwave-client
```

The first build compiles Bevy and takes a while. On Linux, first install
`libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

| Input | Action |
|---|---|
| Left click / drag | Select units |
| Right click | Move, or attack an enemy |
| WASD / arrows | Move the camera |
| Mouse wheel | Zoom |

You are teal. Destroy every coral unit to win.

To look at the models up close: `cargo run -p xwave-client -- gallery`.

## Layout

| Crate | Job |
|---|---|
| `xwave-formats` | Reads `.big` archives and unit files |
| `xwave-logic` | Game rules: movement, pathfinding, combat |
| `xwave-client` | Window, drawing, mouse and keyboard |

Think of it as a Maven multi-module project. `xwave-logic` knows nothing about
Bevy, so it can be tested without a window. It is also *deterministic*: the same
commands always produce the same match. Multiplayer can then send only commands
over the network, instead of every unit's position.

The models are Rust code too: `sculpt.rs` is a small kit of shapes and
`models.rs` builds the units from them.

Unit statistics are in `assets/data/units.ini`, the map in `assets/maps/saltpan.map`.
Both are plain text and compiled into the game, so edit them and run again.

## Known limits

- The enemy defends itself but does not attack yet.
- Units pass through each other while moving.

## Next

1. Opponent AI
2. Buildings, resources and unit production
3. Fog of war and a minimap
4. Multiplayer

## Credits

The font is Chakra Petch, under the SIL Open Font License (`assets/fonts/OFL.txt`).
