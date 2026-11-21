# apus-doom

Doom on the **APUS board**, a development board built around the STM32F072VBT6 (Arm Cortex-M0,
128 KB flash / 16 KB RAM).

[![CI](https://github.com/apus-org/apus-doom/actions/workflows/ci.yml/badge.svg)](https://github.com/apus-org/apus-doom/actions/workflows/ci.yml)

![apus-doom on the APUS board](docs/img/apus-doom-board.png)

## Contents

- [Overview](#overview)
- [Features](#features)
- [Specs](#specs)
- [Status](#status)
- [Setup](#setup)
- [Controls](#controls)
- [Where's All the Data?](#wheres-all-the-data)
- [Tests](#tests)
- [Project layout](#project-layout)
- [License](#license)

## Overview

![Overview](docs/img/overview/overview.svg)

The engine is [femto-doom](https://github.com/jj-libre/femto-doom), a Doom engine for about 16 KB
of RAM. apus-doom is its platform on the APUS board: game data from an external NOR flash, the
picture straight onto the display, input from the touch pad, the buttons and a computer's
keyboard or gamepad. The board support comes from [apus-rs](https://github.com/apus-org/apus-rs).

## Features

- Shareware episode, every map that fits into the zone
- 3D view 80 × 58, stretched to 240 × 128 on the panel
- Status bar, menus and intermission at 240 × 160
- Game data read in place from a 16 MB SPI NOR flash, through a 512-byte line cache
- No frame buffer: columns and pictures go straight to the display
- Touch pad and buttons on the board, keyboard and gamepad over the USB serial port
- Doom's PC speaker sounds and one-voice music on the buzzer, volume on the potentiometer
- No saving or multiplayer

## Specs

| | |
|---|---|
| MCU | STM32F072VBT6, Arm Cortex-M0, 48 MHz |
| Flash | 128 KB |
| RAM | 16 KB |
| Game data | W25Q128JV NOR flash, 16 MB, SPI at 24 MHz |
| Display | ST7789, 240 × 320, 8080 parallel bus |
| Touch | TSC2046, resistive |
| 3D view | 80 × 58, on the panel 240 × 128 |
| Screen | 240 × 160 |
| Frame rate | ~20 fps |

## Status

| Map | I'm too young to die | Hey, not too rough | Hurt me plenty | Ultra-Violence | Nightmare! |
|-----|:---:|:---:|:---:|:---:|:---:|
| E1M1 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M2 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M3 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M4 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M5 | ✓ | ✓ | ✓ | – | – |
| E1M6 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M7 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M8 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M9 | ✓ | ✓ | ✓ | – | – |

- ✓: the level fits into the zone; – needs more and stops with an error
- Long fights leave corpses and drops, which take zone too
- No saving, demos or multiplayer
- Shareware episode only

## Setup

### Hardware

- APUS board with an ST-LINK on the SWD connector
- USB cable to the VCOM port
- [Adafruit 5643](https://www.digikey.at/de/products/detail/adafruit-industries-llc/5643/17051328) SPI flash breakout (W25Q128JV) on the Arduino header:

![Wiring](docs/img/wiring/wiring.svg)

### Toolchain

```bash
rustup target add thumbv6m-none-eabi
cargo install flip-link probe-rs-tools
```

Also needed: [Arm Toolchain for Embedded](https://github.com/arm/arm-toolchain/releases) for
femto-doom's C, its `clang` first in `PATH` or named by `CC_thumbv6m_none_eabi`, and
[uv](https://docs.astral.sh/uv/) for the tools.

### Game data

The game data comes from Doom's shareware `doom1.wad`.
[femtowad](https://github.com/jj-libre/femto-doom/tree/main/tools/femtowad) builds femto-doom's
two WADs from it:

```bash
git clone --recursive https://github.com/apus-org/apus-doom
cd apus-doom
uv run --project femto-doom/tools/femtowad femtowad wads doom1.wad wads --sprite-column-shift 0
```

### NOR flash

The loader firmware receives both WADs over VCOM and writes them to the NOR flash, in about a
minute. Start the loader:

```bash
cargo run --release --bin nor-loader
```

Then send the WADs from a second terminal:

```bash
uv run --project tools/wad-flash wad-flash wads/GRAPHICS.WAD wads/MAPS.WAD
```

### Play

```bash
cargo run --release
```

## Controls

| Action | Board | Keyboard | Gamepad |
|--------|-------|----------|---------|
| forward, back | pad ▲ ▼ | Up, Down | D-pad, left stick |
| turn | pad ◀ ▶ | Left, Right | D-pad, left stick |
| strafe | pad ⏪ ⏩ | Alt+Left, Alt+Right, comma, period | LB, RB |
| fire | USER0 | Ctrl | RT, B |
| use, select | USER1 | Space, Enter | A |
| menu | WAKE-UP | Escape | Start |
| automap | – | Tab | Back |

The pad's corners combine forward with a turn. Keyboard and gamepad reach the board through the
controls window, which sends the held keys over VCOM:

```bash
uv run --project tools/controls controls
```

## Where's All the Data?

![Memory](docs/img/memory/memory.svg)

Doom needed 4 MB of RAM in 1993 and loaded its 4 MB of game data from disk. Here the game data
stays in the NOR flash and is read in place, a few bytes at a time. RAM holds only the level's
changing state and the engine's working buffers.

| Memory | Contents |
|--------|----------|
| Flash | femto-doom code; tables: sine, tangent, angles, things, states; apus-doom, apus-rs |
| RAM | zone: sectors, lines and things of the level; player, view, draw segments; NOR line cache, panel palette, light map; stack |
| NOR flash | GRAPHICS.WAD: sprites, wall textures as columns, screens, menus, status bar, palettes, light maps, PC speaker sounds, one-voice songs |
| | MAPS.WAD: the nine maps with thing and geometry lists |

Left out of `doom1.wad`: the sampled sounds, the full music and the floor textures; floors and
ceilings are drawn in one colour.

## Tests

The regression run plays a fixed script, one tic per step, and hashes every drawing call. The
board, the host and Renode must give the same hash; CI runs the host and Renode.

On the board, with the WADs in its NOR flash:

```bash
cargo test --release --test regression
```

On the host:

```bash
cd tests/regression/host
cargo run --release -- ../../../wads/GRAPHICS.WAD ../../../wads/MAPS.WAD
```

In Renode, with [apus-renode](https://github.com/apus-org/apus-renode) next to this repository and
the binary that `cargo test --release --test regression --no-run` names:

```bash
uv run --project tools/wad-flash wad-flash wads/GRAPHICS.WAD wads/MAPS.WAD --image target/nor.img
renode-test tests/regression/renode/regression.robot --variable FIRMWARE:<binary> --variable HASH:<hash>
```

## Project layout

| Path | Contents |
|------|----------|
| [src/](src/) | firmware: engine platform, display, NOR flash, controls, sound |
| [src/bin/](src/bin/) | NOR loader |
| [femto-doom/](femto-doom/) | engine, submodule |
| [femto-doom.toml](femto-doom.toml) | engine build options |
| [tests/regression/](tests/regression/) | regression run: on the board, on the host, in Renode, and their shared script and hash |
| [tools/wad-flash/](tools/wad-flash/) | flash WADs onto NOR flash |
| [tools/controls/](tools/controls/) | keyboard and gamepad over VCOM |
| [docs/](docs/) | images |

## License

GPL-2.0-or-later, see [LICENSE](LICENSE). No game data included.
