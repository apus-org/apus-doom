# apus-doom

Doom on the **APUS board**, a development board built around the STM32F072VBT6 (Arm Cortex-M0,
128 KB flash / 16 KB RAM).

[![CI](https://github.com/apus-org/apus-doom/actions/workflows/ci.yml/badge.svg)](https://github.com/apus-org/apus-doom/actions/workflows/ci.yml)
[![MemBrowse](https://membrowse.com/badge.svg)](https://membrowse.com/public/apus-org/apus-doom)

![apus-doom on the APUS board](docs/img/apus-doom-board.png)

## Contents

- [Overview](#overview)
- [Gameplay](#gameplay)
- [Features](#features)
- [Specs](#specs)
- [Status](#status)
- [Limitations](#limitations)
- [Setup](#setup)
- [Controls](#controls)
- [Where's All the Data?](#wheres-all-the-data)
- [Tests](#tests)
- [Benches](#benches)
- [Project layout](#project-layout)
- [License](#license)

## Overview

![Overview](docs/img/overview/overview.svg)

`apus-doom` runs Doom on the APUS board. The underlying engine is
[femto-doom](https://github.com/embedded-doom/femto-doom), a Doom engine in C for resource-limited
devices, and its board support is [apus-rs](https://github.com/apus-org/apus-rs), in Rust.

The game data lies in an external NOR flash and is read in place. The game draws straight onto the
display and takes its input from the touch pad and the buttons on the board.

On the computer, probe-rs flashes the firmware over SWD and shows its logs. Over the VCOM port,
the `wad-flash` tool writes the game data into the NOR flash, and the `controls` tool brings in a keyboard or gamepad.

## Gameplay

![E1M1 played on the board](docs/img/gameplay/e1m1.gif)

## Features

- **Game:** shareware episode, nine maps
- **3D view:** 80 × 58, scaled to 240 × 128 on the panel
- **Screens:** status bar, menus and intermission at 240 × 160
- **Game data:** read in place from an external 16 MB SPI NOR flash
- **Drawing:** no frame buffer; columns and pictures go straight to the display
- **Input:** touch pad and buttons on the board, keyboard and gamepad over VCOM
- **Sound:** Doom's PC speaker sounds and one-voice music on the buzzer, volume on the
  potentiometer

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
| Frame rate | 10–20 fps |

## Status

| Demo | Map | Skill | Runs |
|------|-----|-------|:---:|
| DEMO1 | E1M5 | Hurt me plenty | ✓ |
| DEMO2 | E1M3 | Hurt me plenty | ✓ |
| DEMO3 | E1M7 | Hurt me plenty | ✓ |

## Limitations

- Shareware episode only
- No saving or multiplayer
- Floors and ceilings in one colour, no floor textures
- PC speaker sounds and one-voice music instead of the sampled sounds and the full music

## Setup

### Hardware

- APUS board, with USB cables connected to PROG (1) and VCOM (3):

  ![USB ports](docs/img/usb-ports.png)

- [Adafruit 5643](https://www.digikey.at/de/products/detail/adafruit-industries-llc/5643/17051328) SPI flash breakout (W25Q128JV) connected on the Arduino header:

  ![Wiring](docs/img/wiring/wiring.svg)

  ![SPI flash on the back of the board](docs/img/nor-flash.jpg)

### Source

```bash
git clone --recursive https://github.com/apus-org/apus-doom
cd apus-doom
```

### Toolchain

- [Rust](https://rustup.rs)
- Rust tools:

  ```bash
  rustup target add thumbv6m-none-eabi # Cortex-M0 target
  cargo install flip-link # linker wrapper for zero-cost stack overflow protection
  ```

- [probe-rs](https://probe.rs/docs/getting-started/installation/)
- [Arm Toolchain for Embedded](https://github.com/arm/arm-toolchain/releases) for femto-doom's C:
  its `clang` on `PATH`, or its path in `CC_thumbv6m_none_eabi`
- [uv](https://docs.astral.sh/uv/) for the Python tools
- [Renode](https://renode.io) for the regression run in Renode

Alternatively, the repo can be opened in its [devcontainer](.devcontainer), with all necessary tooling preconfigured. Accessing the probe from the
devcontainer still needs USB passthrough.

### Game data

The game data comes from Doom's shareware `doom1.wad`; the devcontainer has it in `/usr/share/games/doom`.
[femtowad](https://github.com/embedded-doom/femto-doom/tree/main/tools/femtowad) builds femto-doom's
WAD from it:

```bash
uv run --project engine/femto-doom/tools/femtowad femtowad wad doom1.wad target/femto.wad
```

### NOR flash

The loader firmware receives the WAD over VCOM and writes it to the NOR flash, in about a
minute. Start the loader:

```bash
cargo run --release --bin nor-loader
```

Then send the WAD from a second terminal:

```bash
uv run --project tools/wad-flash wad-flash target/femto.wad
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

Keyboard and gamepad reach the board through the controls window, which sends the held keys over
VCOM:

```bash
uv run --project tools/controls controls
```

## Where's All the Data?

![Memory](docs/img/memory/memory.svg)

Doom needed 4 MB of RAM in 1993 and loaded its 4 MB of game data from disk. In apus-doom, the game
data stays in the NOR flash and is read in place, a few bytes at a time. RAM holds only the level's
changing state and the engine's working buffers.

| Memory | Contents |
|--------|----------|
| Flash | code of femto-doom, apus-doom and apus-rs; the engine's tables |
| RAM | zone with the level's changing state; the engine's working buffers; NOR flash cache; stack |
| NOR flash | femto.wad: the nine maps, sprites, wall textures, screens and menus, palettes, sounds, music and demos |

## Tests

### Regression

The regression run plays DEMO3 to its end and hashes every drawing call.
The board, the host and Renode each must yield the exact same hash.

![Regression](docs/img/regression/regression.svg)

On the board:

```bash
uv run tests/regression/board/run.py
```

On the host:

```bash
uv run tests/regression/host/run.py
```

In Renode, with apus-renode next to apus-doom:

```bash
git clone https://github.com/apus-org/apus-renode ../apus-renode
uv run tests/regression/renode/run.py
```

### Demos

The shareware demos (DEMO1, DEMO2, DEMO3) must play to their end in the zone, the memory the
firmware sets aside for the level. The script plays them on the host, built for 32 bits, in a zone
of the firmware's size:

```bash
uv run tests/demos/run.py
```

## Benches

Benchmarks on the board for the shareware demos.

Time per tic:

```bash
uv run benches/run.py
```

Frames per second, in real time:

```bash
uv run benches/run.py --play
```

Profile by function and source file:

```bash
uv run benches/run.py --profile
```

## Project layout

| Path | Contents |
|------|----------|
| [src/](src/) | firmware: engine platform, display, NOR flash, controls, sound |
| [src/bin/nor-loader.rs](src/bin/nor-loader.rs) | NOR flash loader |
| [engine/femto-doom/](engine/femto-doom/) | engine, submodule |
| [engine/femto-doom.toml](engine/femto-doom.toml) | engine build options |
| [tests/regression/](tests/regression/) | regression run: on the board, on the host and in Renode |
| [tests/demos/](tests/demos/) | shareware demos in the firmware's zone |
| [benches/](benches/) | time per tic of the shareware demos on the board |
| [tools/wad-flash/](tools/wad-flash/) | flash the WAD onto NOR flash |
| [tools/controls/](tools/controls/) | keyboard and gamepad over VCOM |
| [tools/profile/](tools/profile/) | profiler: samples the program counter of the running firmware |
| [docs/](docs/) | images |

## License

GPL-2.0-or-later, see [LICENSE](LICENSE). No game data included.
