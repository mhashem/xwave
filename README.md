# XWave

An original real-time strategy game in Rust, built on [Bevy](https://bevy.org).
Classic RTS feel, with its own units, maps and art. It contains no code or
assets from any other game.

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

Units are in `assets/data/units.ini`, the map in `assets/maps/saltpan.map`.
Both are plain text and compiled into the game, so edit them and run again.

## Known limits

- The enemy defends itself but does not attack yet.
- Units can overlap when they chase the same target.

## Next

1. Opponent AI
2. Buildings, resources and unit production
3. Fog of war and a minimap
4. Multiplayer
