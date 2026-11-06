//! The game's keys: a touch pad on the panel below the screen to move, turn and strafe, USER0
//! to fire, USER1 to use, WAKE_UP for the menu.
//!
//! The TSC2046 is read with integer arithmetic over apus-rs's SPI1, not with apus-rs's `Touch`,
//! whose floating point costs 4 KB of flash.

use apus::bsp::buttons::Buttons;
use apus::bsp::buttons::button::ButtonLike;
use apus::bsp::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use apus::bsp::touch::TouchPins;
use apus::hal::gpio::gpiof::PF2;
use apus::hal::gpio::{Input, PullUp};
use apus::peripherals::spi::spi1::{Spi1, Spi1Cs};
use embedded_hal::digital::InputPin;
use embedded_hal::spi::{Operation, SpiDevice};
use embedded_hal_bus::spi::{ExclusiveDevice, NoDelay};

use crate::config::SCREEN_HEIGHT;
use crate::screen::Screen;

/// femto-doom's keys, one bit each.
const A: u16 = 1 << 0;
const B: u16 = 1 << 1;
const L: u16 = 1 << 2;
const R: u16 = 1 << 3;
const UP: u16 = 1 << 4;
const DOWN: u16 = 1 << 5;
const LEFT: u16 = 1 << 6;
const RIGHT: u16 = 1 << 7;
const START: u16 = 1 << 8;
const UP_LEFT: u16 = UP | LEFT;
const UP_RIGHT: u16 = UP | RIGHT;

/// The pad's cells, top row first.
const CELLS: [[u16; 3]; 3] = [[UP_LEFT, UP, UP_RIGHT], [LEFT, 0, RIGHT], [L, DOWN, R]];

const PAD_TOP: i32 = SCREEN_HEIGHT as i32;
const PAD_HEIGHT: i32 = DISPLAY_HEIGHT as i32 - PAD_TOP;
const PAD_WIDTH: i32 = DISPLAY_WIDTH as i32;

const EDGE: u16 = 0x6b4d;
const CELL: u16 = 0x2124;
const ARROW: u16 = 0xbdf7;

/// TSC2046 conversions, with the pen interrupt left on.
const READ_X: u8 = 0xd0;
const READ_Y: u8 = 0x90;
const READ_Z1: u8 = 0xb0;
const READ_Z2: u8 = 0xc0;

/// Raw touch readings at the panel's left and right edges, and at its top and bottom.
const RAW_X: (i32, i32) = (360, 3840);
const RAW_Y: (i32, i32) = (3761, 350);

type TouchSpi = ExclusiveDevice<Spi1, Spi1Cs, NoDelay>;

pub struct Controls {
    buttons: Buttons,
    touch: TouchSpi,
    pen: PF2<Input<PullUp>>,
    held: u16,
}

impl Controls {
    /// The TSC2046 on `spi`, chip select `cs`, as apus-rs sets them up.
    pub fn new(buttons: Buttons, spi: Spi1, cs: Spi1Cs, pins: TouchPins) -> Self {
        let Ok(touch) = ExclusiveDevice::new_no_delay(spi, cs);
        let pen = cortex_m::interrupt::free(|cs| pins.penirq.into_pull_up_input(cs));
        Self {
            buttons,
            touch,
            pen,
            held: 0,
        }
    }

    /// The keys that went down (`true`) or up since the last call, as femto-doom numbers them.
    pub fn poll(&mut self) -> impl Iterator<Item = (u8, bool)> + use<> {
        let buttons = [
            (self.buttons.user_0.pressed(), B),
            (self.buttons.user_1.pressed(), A),
            (self.buttons.wake_up.pressed(), START),
        ];
        let now = buttons
            .into_iter()
            .filter(|&(pressed, _)| pressed)
            .fold(self.pad(), |keys, (_, key)| keys | key);
        let changed = now ^ self.held;
        self.held = now;
        (0..u16::BITS as u8)
            .filter(move |&key| changed >> key & 1 != 0)
            .map(move |key| (key, now >> key & 1 != 0))
    }

    /// The keys of the pad cell under the touch.
    fn pad(&mut self) -> u16 {
        if !matches!(self.pen.is_low(), Ok(true)) {
            return 0;
        }
        let Some((x, y)) = self.touch() else {
            return 0;
        };
        let x = along(x, RAW_X, PAD_WIDTH);
        let y = along(y, RAW_Y, DISPLAY_HEIGHT.into()) - PAD_TOP;
        if y < 0 {
            return 0;
        }
        CELLS[(y * 3 / PAD_HEIGHT) as usize][(x * 3 / PAD_WIDTH) as usize]
    }

    /// Raw X and Y, if the panel is pressed as firmly as apus-rs's default threshold asks.
    fn touch(&mut self) -> Option<(u16, u16)> {
        let [x, y, z1, z2] = [READ_X, READ_Y, READ_Z1, READ_Z2].map(|command| self.sample(command));
        let (x, y, z1, z2) = (x?, y?, u32::from(z1?), u32::from(z2?));
        (z1 > 0 && u32::from(x) * z2.saturating_sub(z1) < 4096 * z1).then_some((x, y))
    }

    fn sample(&mut self, command: u8) -> Option<u16> {
        let mut reply = [0; 2];
        self.touch
            .transaction(&mut [Operation::Write(&[command]), Operation::Read(&mut reply)])
            .ok()?;
        Some(u16::from_be_bytes(reply) >> 3 & 0xfff)
    }
}

/// Where `raw` lies on a panel axis `len` long whose ends read `ends`.
fn along(raw: u16, (from, to): (i32, i32), len: i32) -> i32 {
    ((i32::from(raw) - from) * len / (to - from)).clamp(0, len - 1)
}

/// Draws the pad's cells, each with arrows for what it does.
pub fn draw_pad(screen: &mut Screen) {
    for (row, cells) in (0..).zip(CELLS) {
        for (column, keys) in (0..).zip(cells) {
            let arrows: &[((i32, i32), i32)] = match keys {
                UP => &[((0, -1), 0)],
                DOWN => &[((0, 1), 0)],
                LEFT => &[((-1, 0), 0)],
                RIGHT => &[((1, 0), 0)],
                UP_LEFT => &[((-1, -1), 0)],
                UP_RIGHT => &[((1, -1), 0)],
                L => &[((-1, 0), -7), ((-1, 0), 7)],
                R => &[((1, 0), -7), ((1, 0), 7)],
                _ => continue,
            };
            let (left, right) = (column * PAD_WIDTH / 3, (column + 1) * PAD_WIDTH / 3 - 1);
            let (top, bottom) = (
                PAD_TOP + row * PAD_HEIGHT / 3,
                PAD_TOP + (row + 1) * PAD_HEIGHT / 3 - 1,
            );
            screen.fill_panel(window(left, top, right, bottom), EDGE);
            screen.fill_panel(window(left + 1, top + 1, right - 1, bottom - 1), CELL);
            let (cx, cy) = ((left + right) / 2, (top + bottom) / 2);
            let size = if arrows.len() > 1 { 8 } else { 12 };
            for y in top + 1..bottom {
                let mut start = None;
                for x in left + 1..=right {
                    let on = x < right
                        && arrows.iter().any(|&(direction, shift)| {
                            in_arrow(x - cx - shift, y - cy, direction, size)
                        });
                    match (on, start) {
                        (true, None) => start = Some(x),
                        (false, Some(first)) => {
                            screen.fill_panel(window(first, y, x - 1, y), ARROW);
                            start = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

fn window(left: i32, top: i32, right: i32, bottom: i32) -> [u16; 4] {
    [left, top, right, bottom].map(|at| at as u16)
}

/// Whether `dx`, `dy` from an arrow's centre is on it, a triangle `size` from its centre to
/// its tip along `direction`.
fn in_arrow(dx: i32, dy: i32, (ux, uy): (i32, i32), size: i32) -> bool {
    let along = dx * ux + dy * uy;
    let across = dx * uy - dy * ux;
    (-size..=size).contains(&along) && across.abs() <= size - along
}
