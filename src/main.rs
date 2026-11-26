#![no_std]
#![no_main]

use apus::hal::pac;
use cortex_m_rt::entry;
use defmt_rtt as _;
use panic_probe as _;

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom");

    let p = pac::Peripherals::take().unwrap();
    let core = cortex_m::Peripherals::take().unwrap();
    let mut engine = apus_doom::start(p, core, None);
    loop {
        engine.step();
    }
}
