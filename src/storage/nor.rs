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
use embedded_hal::spi::SpiBus;
use embedded_hal_bus::spi::{ExclusiveDevice, NoDelay};
use w25q32jv::W25q32jv;

use crate::storage::spi2::Bus;

pub const JEDEC_ID: [u8; 3] = [0xef, 0x40, 0x18];
const FREQUENCY: KiloHertz = KiloHertz(24_000);
const RELEASE_POWER_DOWN: u8 = 0xab;
const READ_JEDEC_ID: u8 = 0x9f;
const READ_DATA: u8 = 0x03;
/// tRES1, 3 us, at 48 MHz.
const RELEASE_CYCLES: u32 = 3 * 48;

type ChipSelect = PB12<Output<PushPull>>;
pub type Device = ExclusiveDevice<Bus, ChipSelect, NoDelay>;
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

/// Reads of the flash, straight on the bus.
pub struct Reader {
    bus: Bus,
    cs: ChipSelect,
}

impl Reader {
    /// Fills `buf` from `address`.
    pub fn read(&mut self, address: u32, buf: &mut [u8]) {
        let [_, high, middle, low] = address.to_be_bytes();
        self.select(|bus| {
            let Ok(()) = bus.write(&[READ_DATA, high, middle, low]);
            let Ok(()) = bus.read(buf);
        });
    }

    fn select(&mut self, f: impl FnOnce(&mut Bus)) {
        let Ok(()) = self.cs.set_low();
        f(&mut self.bus);
        let Ok(()) = self.bus.flush();
        let Ok(()) = self.cs.set_high();
    }
}

/// The flash for reading, or the JEDEC ID read in its place.
pub fn reader(spi: pac::SPI2, pins: Pins, rcc: &mut Rcc) -> Result<Reader, [u8; 3]> {
    let Pins {
        cs,
        sck,
        miso,
        mosi,
    } = pins;
    let cs = cortex_m::interrupt::free(|c| cs.into_push_pull_output_hs(c));
    let bus = spi2::init(spi, Spi2Pins { sck, miso, mosi }, FREQUENCY, rcc);
    // SAFETY: only the speed bits of PB13 and PB15, which this function owns.
    unsafe {
        (*pac::GPIOB::ptr())
            .ospeedr
            .modify(|r, w| w.bits(r.bits() | 0b11 << 26 | 0b11 << 30))
    };
    let mut reader = Reader {
        bus: Bus::new(bus),
        cs,
    };
    reader.select(|bus| {
        let Ok(()) = bus.write(&[RELEASE_POWER_DOWN]);
    });
    cortex_m::asm::delay(RELEASE_CYCLES);
    let mut id = [0; 3];
    reader.select(|bus| {
        let Ok(()) = bus.write(&[READ_JEDEC_ID]);
        let Ok(()) = bus.read(&mut id);
    });
    if id == JEDEC_ID { Ok(reader) } else { Err(id) }
}

/// The flash for reading and writing, or the JEDEC ID read in its place.
pub fn new(spi: pac::SPI2, pins: Pins, rcc: &mut Rcc) -> Result<Nor, [u8; 3]> {
    let Reader { bus, cs } = reader(spi, pins, rcc)?;
    let Ok(device) = ExclusiveDevice::new_no_delay(bus, cs);
    match W25q32jv::new(device, TiedHigh, TiedHigh) {
        Ok(nor) => Ok(nor),
        Err(_) => unreachable!(),
    }
}
