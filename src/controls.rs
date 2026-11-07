//! The game's keys: a touch pad on the panel below the screen to move, turn and strafe, USER0
//! to fire, USER1 to use, WAKE_UP for the menu, and a computer's keyboard.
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
use crate::keyboard::Keyboard;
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

/// The pad's cells, top row first: the keys each sends and the arrows it shows.
const PAD: [[(u16, &[Arrow]); 3]; 3] = [
    [
        (UP | LEFT, &[Arrow::big((-1, -1))]),
        (UP, &[Arrow::big((0, -1))]),
        (UP | RIGHT, &[Arrow::big((1, -1))]),
    ],
    [
        (LEFT, &[Arrow::big((-1, 0))]),
        (0, &[]),
        (RIGHT, &[Arrow::big((1, 0))]),
    ],
    [
        (L, &[Arrow::small((-1, 0), -7), Arrow::small((-1, 0), 7)]),
        (DOWN, &[Arrow::big((0, 1))]),
        (R, &[Arrow::small((1, 0), -7), Arrow::small((1, 0), 7)]),
    ],
];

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
    keyboard: Keyboard,
    held: u16,
}

impl Controls {
    /// The TSC2046 on `spi`, chip select `cs`, as apus-rs sets them up.
    pub fn new(
        buttons: Buttons,
        spi: Spi1,
        cs: Spi1Cs,
        pins: TouchPins,
        keyboard: Keyboard,
    ) -> Self {
        let Ok(touch) = ExclusiveDevice::new_no_delay(spi, cs);
        let pen = cortex_m::interrupt::free(|cs| pins.penirq.into_pull_up_input(cs));
        Self {
            buttons,
            touch,
            pen,
            keyboard,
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
            .fold(self.pad() | self.keyboard.keys(), |keys, (_, key)| {
                keys | key
            });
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
        PAD[(y * 3 / PAD_HEIGHT) as usize][(x * 3 / PAD_WIDTH) as usize].0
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

/// Draws the pad's cells that send keys, each with its arrows.
pub fn draw_pad(screen: &mut Screen) {
    for (i, &(keys, arrows)) in (0..).zip(PAD.as_flattened()) {
        if keys != 0 {
            draw_cell(screen, Rect::cell(i), arrows);
        }
    }
}

fn draw_cell(screen: &mut Screen, cell: Rect, arrows: &[Arrow]) {
    screen.fill_panel(cell.window(), EDGE);
    let inside = cell.inset();
    screen.fill_panel(inside.window(), CELL);
    let (cx, cy) = cell.centre();
    for arrow in arrows {
        for y in inside.top..=inside.bottom {
            let mut covered =
                (inside.left..=inside.right).filter(|&x| arrow.covers(x - cx, y - cy));
            if let Some(left) = covered.next() {
                let right = covered.next_back().unwrap_or(left);
                screen.fill_panel(Rect::row(left, right, y).window(), ARROW);
            }
        }
    }
}

/// A triangle pointing along `direction`, `size` from its centre to its tip, the centre
/// `shift` right of the cell's.
struct Arrow {
    direction: (i32, i32),
    size: i32,
    shift: i32,
}

impl Arrow {
    const fn big(direction: (i32, i32)) -> Self {
        Self {
            direction,
            size: 12,
            shift: 0,
        }
    }

    const fn small(direction: (i32, i32), shift: i32) -> Self {
        Self {
            direction,
            size: 8,
            shift,
        }
    }

    /// Whether the pixel `dx`, `dy` from the cell's centre is on the arrow.
    fn covers(&self, dx: i32, dy: i32) -> bool {
        let (ux, uy) = self.direction;
        let dx = dx - self.shift;
        let along = dx * ux + dy * uy;
        let across = dx * uy - dy * ux;
        (-self.size..=self.size).contains(&along) && across.abs() <= self.size - along
    }
}

/// A rectangle of panel pixels, edges included.
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    /// Pad cell `i`, counted row by row.
    fn cell(i: i32) -> Self {
        let (row, column) = (i / 3, i % 3);
        Self {
            left: column * PAD_WIDTH / 3,
            top: PAD_TOP + row * PAD_HEIGHT / 3,
            right: (column + 1) * PAD_WIDTH / 3 - 1,
            bottom: PAD_TOP + (row + 1) * PAD_HEIGHT / 3 - 1,
        }
    }

    fn row(left: i32, right: i32, y: i32) -> Self {
        Self {
            left,
            top: y,
            right,
            bottom: y,
        }
    }

    /// Without its outermost pixels.
    fn inset(self) -> Self {
        Self {
            left: self.left + 1,
            top: self.top + 1,
            right: self.right - 1,
            bottom: self.bottom - 1,
        }
    }

    fn centre(self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }

    fn window(self) -> [u16; 4] {
        [self.left, self.top, self.right, self.bottom].map(|at| at as u16)
    }
}
