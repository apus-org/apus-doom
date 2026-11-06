#![no_std]
#![no_main]

use apus::board::resources::Resources;
use apus::bsp::delay::BusyDelay;
use apus::bsp::display;
use apus::hal::pac;
use apus_doom::engine::Engine;
use apus_doom::nor;
use apus_doom::screen::Screen;
use apus_doom::wads::Wads;
use cortex_m_rt::entry;
use defmt_rtt as _;
use panic_probe as _;

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom");

    let p = pac::Peripherals::take().unwrap();
    let core = cortex_m::Peripherals::take().unwrap();
    let mut res = Resources::new(p);
    let sysclk = res.rcc.clocks.sysclk().0;

    let header = res.header;
    let pins = nor::Pins {
        cs: header.d10,
        sck: header.d13,
        miso: header.d12,
        mosi: header.d11,
    };
    let nor = nor::new(res.peripherals.free.spi2, pins, &mut res.rcc)
        .unwrap_or_else(|id| defmt::panic!("JEDEC ID {=[u8]:02x}", id));
    let wads = Wads::open(nor).unwrap_or_else(|error| defmt::panic!("WAD image: {}", error));
    let screen = Screen::new(display::init(res.display, BusyDelay::new(sysclk)));

    let mut engine = Engine::init(wads, screen, core.SYST, sysclk);
    loop {
        engine.step();
    }
}
