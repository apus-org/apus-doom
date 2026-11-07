//! The game's keys: the touch pad, the buttons (USER0 fires, USER1 uses, WAKE_UP opens the menu)
//! and a computer's keyboard.

pub mod keyboard;
pub mod touch;

use apus::bsp::buttons::Buttons;
use apus::bsp::buttons::button::ButtonLike;

use keyboard::Keyboard;
use touch::Touch;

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

pub struct Controls {
    buttons: Buttons,
    touch: Touch,
    keyboard: Keyboard,
    held: u16,
}

impl Controls {
    pub fn new(buttons: Buttons, touch: Touch, keyboard: Keyboard) -> Self {
        Self {
            buttons,
            touch,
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
        let now = buttons.into_iter().filter(|&(pressed, _)| pressed).fold(
            self.touch.keys() | self.keyboard.keys(),
            |keys, (_, key)| keys | key,
        );
        let changed = now ^ self.held;
        self.held = now;
        (0..u16::BITS as u8)
            .filter(move |&key| changed >> key & 1 != 0)
            .map(move |key| (key, now >> key & 1 != 0))
    }
}
