#![no_std]
#![no_main]

use apus::board::resources::Resources;
use apus::hal::pac;
use cortex_m_rt::entry;
use defmt_rtt as _;
use panic_probe as _;

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom");

    let p = pac::Peripherals::take().unwrap();
    let _res = Resources::new(p);

    loop {
        cortex_m::asm::wfi();
    }
}
