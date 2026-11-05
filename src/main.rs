#![no_std]
#![no_main]

use apus::board::resources::Resources;
use apus::hal::pac;
use apus_doom::engine::Engine;
use cortex_m_rt::entry;
use defmt_rtt as _;
use panic_probe as _;

#[repr(C, align(4))]
struct Wad([u8; 12]);

static EMPTY: Wad = Wad([0; 12]);

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom");

    let p = pac::Peripherals::take().unwrap();
    let _res = Resources::new(p);

    let mut engine = Engine::init(&EMPTY.0, &EMPTY.0);
    loop {
        engine.step();
    }
}
