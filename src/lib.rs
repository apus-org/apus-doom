#![no_std]

use core::ffi::CStr;

use apus::board::defaults::SPI1_FREQUENCY;
use apus::board::resources::Resources;
use apus::bsp::buttons::Buttons;
use apus::bsp::delay::BusyDelay;
use apus::bsp::display;
use apus::hal::pac;
use apus::peripherals::spi::spi1;

use crate::controls::Controls;
use crate::controls::keyboard::Keyboard;
use crate::controls::touch::{self, Touch};
use crate::engine::Engine;
use crate::storage::nor;
use crate::storage::wad::Wad;
use crate::video::screen::Screen;

pub mod controls;
pub mod engine;
pub mod packet;
pub mod sound;
pub mod storage;
pub mod video;

/// The engine's numeric build options.
pub mod config {
    include!(concat!(env!("OUT_DIR"), "/config.rs"));

    /// The status bar's rows at the bottom of the screen.
    pub const ST_HEIGHT: usize = if SCREEN_HEIGHT > 200 {
        (32 * SCREEN_HEIGHT + 100) / 200
    } else {
        32
    };
}

/// Sets the board up and the game on it; with `demo`, the game plays that demo once and quits.
///
/// # Panics
///
/// If the NOR or the WAD image in it is missing, or on a second call.
pub fn start(
    p: pac::Peripherals,
    core: cortex_m::Peripherals,
    demo: Option<&'static CStr>,
) -> Engine {
    let mut res = Resources::new(p);
    let sysclk = res.rcc.clocks.sysclk().0;

    let header = res.header;
    let pins = nor::Pins {
        cs: header.d10,
        sck: header.d13,
        miso: header.d12,
        mosi: header.d11,
    };
    let nor = nor::reader(res.peripherals.free.spi2, pins, &mut res.rcc)
        .unwrap_or_else(|id| defmt::panic!("JEDEC ID {=[u8]:02x}", id));
    let wad = Wad::open(nor).unwrap_or_else(|error| defmt::panic!("WAD image: {}", error));
    let packet = packet::take(res.peripherals.usb, res.usb);
    let mut screen = Screen::new(
        display::init(res.display, BusyDelay::new(sysclk)),
        packet.palette,
    );
    touch::draw_pad(&mut screen);

    let (spi, cs) = spi1::init(res.peripherals.spi1, res.spi1, SPI1_FREQUENCY, &mut res.rcc);
    let touch = Touch::new(spi, cs, res.touch);
    let keyboard = Keyboard::new(res.peripherals.usart3, res.usart3, &mut res.rcc);
    let controls = Controls::new(Buttons::new(res.buttons), touch, keyboard);
    sound::init(res.peripherals.tim3, res.buzzer, packet.sound, &mut res.rcc);
    let knob = sound::Knob::new(res.peripherals.adc, res.potentiometer, &mut res.rcc);

    let draw = video::draw::State::new(packet.colormap);

    Engine::init(wad, screen, draw, controls, knob, core.SYST, sysclk, demo)
}
