//! Writes an image into the NOR flash as `tools/wad-flash` sends it over the VCOM port, in 4 KiB
//! sectors with a CRC-32 each:
//!
//! - `L` → `L`.
//! - `C`, count (u16), a CRC per sector from 0 → `C` and a bitmap of the sectors that differ, or
//!   `!` if the request arrived incomplete.
//! - `W`, sector (u16), CRC, 4096 bytes → `+` written, `!` received wrongly, `x` not written.
//! - `E` → `.`.

#![no_std]
#![no_main]

use apus::board::resources::Resources;
use apus::hal::pac;
use apus::hal::prelude::*;
use apus::hal::serial::Error;
use apus::hal::time::Bps;
use apus::peripherals::serial::usart3::{self, Usart3};
use apus_doom::nor::{self, Nor};
use cortex_m_rt::entry;
use crc::{CRC_32_ISO_HDLC, Crc};
use defmt_rtt as _;
use panic_probe as _;

const BAUD: Bps = Bps(2_000_000);
const SECTOR: usize = 4096;
const PAGE: usize = 256;
const MAX_SECTORS: usize = SECTOR / 4;
/// Receiver polls before a message counts as cut short, about 0.1 s.
const TIMEOUT: u32 = 500_000;
const CRC: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

struct Port(Usart3);

impl Port {
    fn byte(&mut self) -> u8 {
        loop {
            if let Ok(byte) = self.0.read() {
                return byte;
            }
        }
    }

    /// Fills `buf`; false if the sender stopped or a byte was lost. After a noise or framing error
    /// the byte still follows, and the CRC tells whether it is right.
    fn bytes(&mut self, buf: &mut [u8]) -> bool {
        for slot in buf {
            let mut polls = 0;
            *slot = loop {
                match self.0.read() {
                    Ok(byte) => break byte,
                    Err(nb::Error::WouldBlock) if polls < TIMEOUT => polls += 1,
                    Err(nb::Error::Other(Error::Noise | Error::Framing)) => {}
                    Err(_) => return false,
                }
            };
        }
        true
    }

    /// Waits for the line to fall silent.
    fn drain(&mut self) {
        let mut polls = 0;
        while polls < TIMEOUT {
            match self.0.read() {
                Err(nb::Error::WouldBlock) => polls += 1,
                _ => polls = 0,
            }
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            nb::block!(self.0.write(byte)).ok();
        }
    }
}

fn sector_crc(nor: &mut Nor, index: usize) -> u32 {
    let mut digest = CRC.digest();
    let mut page = [0; PAGE];
    for offset in (0..SECTOR).step_by(PAGE) {
        nor.read((index * SECTOR + offset) as u32, &mut page)
            .unwrap();
        digest.update(&page);
    }
    digest.finalize()
}

/// The sectors whose CRC differs from the host's; their count, or `None` if the request broke off.
fn check(port: &mut Port, nor: &mut Nor, buf: &mut [u8; SECTOR]) -> Option<usize> {
    let mut count = [0; 2];
    if !port.bytes(&mut count) {
        return None;
    }
    let count = usize::from(u16::from_le_bytes(count));
    if count > MAX_SECTORS || !port.bytes(&mut buf[..count * 4]) {
        return None;
    }
    let mut bitmap = [0u8; MAX_SECTORS / 8];
    let mut differ = 0;
    for (index, want) in buf[..count * 4].as_chunks::<4>().0.iter().enumerate() {
        if sector_crc(nor, index) != u32::from_le_bytes(*want) {
            bitmap[index / 8] |= 1 << (index % 8);
            differ += 1;
        }
    }
    port.send(b"C");
    port.send(&bitmap[..count.div_ceil(8)]);
    Some(differ)
}

fn write(port: &mut Port, nor: &mut Nor, buf: &mut [u8; SECTOR]) -> u8 {
    let mut header = [0; 6];
    if !port.bytes(&mut header) || !port.bytes(buf) {
        port.drain();
        return b'!';
    }
    let index = u32::from(u16::from_le_bytes([header[0], header[1]]));
    if CRC.checksum(buf) != u32::from_le_bytes([header[2], header[3], header[4], header[5]]) {
        return b'!';
    }
    if nor.erase_sector(index).is_err() {
        defmt::error!("erasing sector {=u32} failed", index);
        return b'x';
    }
    for (page, data) in buf.chunks(PAGE).enumerate() {
        let address = index * SECTOR as u32 + (page * PAGE) as u32;
        if data.iter().any(|&b| b != 0xff) && nor.write_blocking(address, data).is_err() {
            defmt::error!("writing {=u32:#x} failed", address);
            return b'x';
        }
    }
    b'+'
}

#[entry]
fn main() -> ! {
    let p = pac::Peripherals::take().unwrap();
    let mut res = Resources::new(p);
    let header = res.header;
    let pins = nor::Pins {
        cs: header.d10,
        sck: header.d13,
        miso: header.d12,
        mosi: header.d11,
    };
    let mut nor = nor::new(res.peripherals.free.spi2, pins, &mut res.rcc)
        .unwrap_or_else(|id| defmt::panic!("JEDEC ID {=[u8]:02x}", id));
    let mut port = Port(usart3::init(
        res.peripherals.usart3,
        res.usart3,
        BAUD,
        &mut res.rcc,
    ));
    defmt::info!("nor-loader ready");

    let mut buf = [0u8; SECTOR];
    let (mut differ, mut written) = (0, 0);
    loop {
        match port.byte() {
            b'L' => port.send(b"L"),
            b'C' => match check(&mut port, &mut nor, &mut buf) {
                Some(count) => (differ, written) = (count, 0),
                None => {
                    port.drain();
                    port.send(b"!");
                }
            },
            b'W' => {
                let reply = write(&mut port, &mut nor, &mut buf);
                written += usize::from(reply == b'+');
                port.send(&[reply]);
            }
            b'E' => {
                defmt::info!(
                    "{=usize} of {=usize} differing sectors written",
                    written,
                    differ
                );
                port.send(b".");
            }
            other => defmt::warn!("unknown command {=u8:#x}", other),
        }
    }
}
