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
- [Limitations](#limitations)
- [Setup](#setup)
- [Controls](#controls)
- [Where's All the Data?](#wheres-all-the-data)
- [Tests](#tests)
- [Project layout](#project-layout)
- [License](#license)

## Overview

![Overview](docs/img/overview/overview.svg)

`apus-doom` runs Doom on the APUS board. The underlying engine is
[femto-doom](https://github.com/jj-libre/femto-doom), a Doom engine in C for about 16 KB of RAM,
and its board support is [apus-rs](https://github.com/apus-org/apus-rs), in Rust.

The game data lies in an external NOR flash and is read in place. The game draws straight onto the
display and takes its input from the touch pad and the buttons on the board.

On the computer, probe-rs flashes the firmware over SWD and shows its logs. Over the VCOM port,
the `wad-flash` tool writes the game data into the NOR flash, and the `controls` tool brings in a keyboard or gamepad.

## Features

- Shareware episode, every map on every skill that fits into the zone
- 3D view 80 × 58, scaled to 240 × 128 on the panel
- Status bar, menus and intermission at 240 × 160
- Game data read in place from an external 16 MB SPI NOR flash
- No frame buffer: columns and pictures go straight to the display
- Touch pad and buttons on the board, keyboard and gamepad over the USB serial port
- Doom's PC speaker sounds and one-voice music on the buzzer, volume on the potentiometer

## Specs

| | |
|---|---|
| MCU | STM32F072VBT6, Arm Cortex-M0, 48 MHz |
| Flash | 128 KB |
| RAM | 16 KB |
| Game data | W25Q128JV NOR flash, 16 MB, SPI at 24 MHz |
| Display | ST7789, 240 × 320, 8080 parallel bus |
| Touch | TSC2046, resistive |
| 3D view | 80 × 58, scaled to 240 × 128 on the panel |
| Screen | 240 × 160 |
| Frame rate | ~20 fps |

## Status

| Map | I'm too young to die | Hey, not too rough | Hurt me plenty | Ultra-Violence | Nightmare! |
|-----|:---:|:---:|:---:|:---:|:---:|
| E1M1 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M2 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M3 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M4 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M5 | ✓ | ✓ | ✓ | ✓ | – |
| E1M6 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M7 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M8 | ✓ | ✓ | ✓ | ✓ | ✓ |
| E1M9 | ✓ | ✓ | ✓ | – | – |

- ✓: the level fits into the zone; 
- –: it needs more and stops with an error.

## Limitations

- Shareware episode only
- No saving, demos or multiplayer
- Floors and ceilings in one colour, no floor textures
- PC speaker sounds and one-voice music instead of the sampled sounds and the full music

## Setup

### Hardware

- APUS board with an ST-LINK on the SWD connector
- USB cable to the VCOM port
- [Adafruit 5643](https://www.digikey.at/de/products/detail/adafruit-industries-llc/5643/17051328) SPI flash breakout (W25Q128JV) on the Arduino header:

![Wiring](docs/img/wiring/wiring.svg)

### Source

```bash
git clone --recursive https://github.com/apus-org/apus-doom
cd apus-doom
```

### Toolchain

- [Rust](https://rustup.rs)
- Rust tools:

  ```bash
  rustup target add thumbv6m-none-eabi #Cortex-M0 target
  cargo install flip-link #linker wrapper for zero-cost stack overflow protection 
  ```

- [probe-rs](https://probe.rs/docs/getting-started/installation/)
- [Arm Toolchain for Embedded](https://github.com/arm/arm-toolchain/releases) for femto-doom's C:
  its `clang` on `PATH`, or its path in `CC_thumbv6m_none_eabi`
- [uv](https://docs.astral.sh/uv/) for the tools

### Game data

The game data comes from Doom's shareware `doom1.wad`.
[femtowad](https://github.com/jj-libre/femto-doom/tree/main/tools/femtowad) builds femto-doom's
two WADs from it:

```bash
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
| Flash | code of femto-doom, apus-doom and apus-rs; the engine's tables |
| RAM | zone with the level's changing state; the engine's working buffers; NOR cache; stack |
| NOR flash | GRAPHICS.WAD: sprites, wall textures, screens and menus, palettes, sounds and music |
| | MAPS.WAD: the nine maps |

## Tests

The regression run starts a new game on E1M1, plays a fixed input script and hashes every drawing
call. The board, the host and Renode must give the same hash; CI runs the host and
Renode.

On the board, with the WADs in its NOR flash:

```bash
cargo test --release --test regression
```

On the host:

```bash
cd tests/regression/host
cargo run --release -- ../../../wads/GRAPHICS.WAD ../../../wads/MAPS.WAD
```

## Project layout

| Path | Contents |
|------|----------|
| [src/](src/) | firmware: engine platform, display, NOR flash, controls, sound |
| [src/bin/](src/bin/) | NOR loader |
| [femto-doom/](femto-doom/) | engine, submodule |
| [femto-doom.toml](femto-doom.toml) | engine build options |
| [tests/regression/](tests/regression/) | regression run: on the board, on the host and in Renode |
| [tools/wad-flash/](tools/wad-flash/) | flash WADs onto NOR flash |
| [tools/controls/](tools/controls/) | keyboard and gamepad over VCOM |
| [docs/](docs/) | images |

## License

GPL-2.0-or-later, see [LICENSE](LICENSE). No game data included.
