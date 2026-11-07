//! The W25Q128 on the Arduino header: SPI2, chip select on D10.

#![allow(unsafe_code)]

use core::convert::Infallible;

use apus::hal::gpio::gpiob::{PB12, PB13, PB14, PB15};
use apus::hal::gpio::{Floating, Input, Output, PushPull};
use apus::hal::pac;
use apus::hal::rcc::Rcc;
use apus::hal::time::KiloHertz;
use apus::peripherals::spi::spi2::{self, Spi2Pins};
use embedded_hal::digital::{ErrorType, OutputPin};
use embedded_hal::spi::{Operation, SpiDevice};
use embedded_hal_bus::spi::{ExclusiveDevice, NoDelay};
use w25q32jv::W25q32jv;

use crate::storage::spi2::Bus;

pub const JEDEC_ID: [u8; 3] = [0xef, 0x40, 0x18];
const FREQUENCY: KiloHertz = KiloHertz(24_000);
const RELEASE_POWER_DOWN: u8 = 0xab;
/// tRES1, 3 us, at 48 MHz.
const RELEASE_CYCLES: u32 = 3 * 48;

pub type Device = ExclusiveDevice<Bus, PB12<Output<PushPull>>, NoDelay>;
pub type Nor = W25q32jv<Device, TiedHigh, TiedHigh>;

/// HOLD and WP, which the breakout ties high.
pub struct TiedHigh;

impl ErrorType for TiedHigh {
    type Error = Infallible;
}

impl OutputPin for TiedHigh {
    fn set_low(&mut self) -> Result<(), Infallible> {
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Infallible> {
        Ok(())
    }
}

pub struct Pins {
    pub cs: PB12<Input<Floating>>,
    pub sck: PB13<Input<Floating>>,
    pub miso: PB14<Input<Floating>>,
    pub mosi: PB15<Input<Floating>>,
}

/// The flash, or the JEDEC ID read in its place.
pub fn new(spi: pac::SPI2, pins: Pins, rcc: &mut Rcc) -> Result<Nor, [u8; 3]> {
    let cs = cortex_m::interrupt::free(|c| pins.cs.into_push_pull_output_hs(c));
    let bus = spi2::init(
        spi,
        Spi2Pins {
            sck: pins.sck,
            miso: pins.miso,
            mosi: pins.mosi,
        },
        FREQUENCY,
        rcc,
    );
    // SAFETY: only the speed bits of PB13 and PB15, which this function owns; 24 MHz needs fast
    // SCK and MOSI edges, which the HAL does not set for alternate functions.
    unsafe {
        (*pac::GPIOB::ptr())
            .ospeedr
            .modify(|r, w| w.bits(r.bits() | 0b11 << 26 | 0b11 << 30))
    };
    let Ok(mut device) = ExclusiveDevice::new_no_delay(Bus::new(bus), cs);
    let Ok(()) = device.write(&[RELEASE_POWER_DOWN]);
    cortex_m::asm::delay(RELEASE_CYCLES);
    let mut id = [0; 3];
    let Ok(()) = device.transaction(&mut [Operation::Write(&[0x9f]), Operation::Read(&mut id)]);
    if id != JEDEC_ID {
        return Err(id);
    }
    match W25q32jv::new(device, TiedHigh, TiedHigh) {
        Ok(nor) => Ok(nor),
        Err(_) => unreachable!(),
    }
}
