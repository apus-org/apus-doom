//! SPI2 as an embedded-hal `SpiBus` that keeps the FIFOs full, two bytes per 16-bit DR access.

#![allow(unsafe_code)]

use core::convert::Infallible;
use core::ptr;

use apus::hal::gpio::gpiob::{PB13, PB14, PB15};
use apus::hal::gpio::{AF0, Alternate};
use apus::hal::pac;
use apus::peripherals::spi::spi2::Spi2;
use embedded_hal::spi::{ErrorType, SpiBus};

type Pins = (
    PB13<Alternate<AF0>>,
    PB14<Alternate<AF0>>,
    PB15<Alternate<AF0>>,
);

pub struct Bus {
    spi: pac::SPI2,
    _pins: Pins,
    /// Halfwords a write left in flight, whose received frames are still to be discarded.
    stale: usize,
}

impl Bus {
    /// Takes over SPI2 as the HAL set it up.
    pub fn new(spi: Spi2) -> Self {
        let (spi, pins) = spi.release();
        spi.cr2.modify(|_, w| w.frxth().clear_bit());
        Self {
            spi,
            _pins: pins,
            stale: 0,
        }
    }

    #[inline]
    fn send(&self, half: u16) {
        // SAFETY: a 16-bit access to DR queues two frames; at most two halfwords are in flight.
        unsafe { ptr::write_volatile(self.spi.dr.as_ptr().cast::<u16>(), half) };
    }

    #[inline]
    fn receive(&self) -> u16 {
        while self.spi.sr.read().rxne().bit_is_clear() {}
        // SAFETY: with FRXTH clear, RXNE means two frames, which a 16-bit access to DR takes.
        unsafe { ptr::read_volatile(self.spi.dr.as_ptr().cast::<u16>()) }
    }

    #[inline]
    fn exchange_byte(&self, byte: u8) -> u8 {
        let dr = self.spi.dr.as_ptr().cast::<u8>();
        self.spi.cr2.modify(|_, w| w.frxth().set_bit());
        // SAFETY: an 8-bit access to DR queues one frame; the FIFOs are empty.
        unsafe { ptr::write_volatile(dr, byte) };
        while self.spi.sr.read().rxne().bit_is_clear() {}
        // SAFETY: an 8-bit access to DR takes the one frame received.
        let received = unsafe { ptr::read_volatile(dr) };
        self.spi.cr2.modify(|_, w| w.frxth().clear_bit());
        received
    }

    #[inline]
    fn discard_stale(&mut self) {
        while self.stale > 0 {
            self.receive();
            self.stale -= 1;
        }
    }

    /// Discards what a write left in flight while sending the first of `pairs` halfwords, so two
    /// stay in flight; returns how many it sent.
    #[inline]
    fn start(&mut self, pairs: usize, pair: impl Fn(usize) -> u16) -> usize {
        let mut sent = 0;
        while sent < pairs && self.stale + sent < 2 {
            self.send(pair(sent));
            sent += 1;
        }
        while self.stale > 0 {
            self.receive();
            self.stale -= 1;
            if sent < pairs {
                self.send(pair(sent));
                sent += 1;
            }
        }
        sent
    }
}

impl ErrorType for Bus {
    type Error = Infallible;
}

impl SpiBus<u8> for Bus {
    #[inline]
    fn read(&mut self, words: &mut [u8]) -> Result<(), Infallible> {
        let (pairs, tail) = words.as_chunks_mut::<2>();
        self.start(pairs.len(), |_| 0xffff);
        let (body, end) = pairs.split_at_mut(pairs.len().saturating_sub(2));
        for pair in body {
            let half = self.receive();
            self.send(0xffff);
            *pair = half.to_le_bytes();
        }
        for pair in end {
            *pair = self.receive().to_le_bytes();
        }
        if let [byte] = tail {
            *byte = self.exchange_byte(0xff);
        }
        Ok(())
    }

    #[inline]
    fn write(&mut self, words: &[u8]) -> Result<(), Infallible> {
        let (pairs, tail) = words.as_chunks::<2>();
        let sent = self.start(pairs.len(), |i| u16::from_le_bytes(pairs[i]));
        for pair in &pairs[sent..] {
            self.receive();
            self.send(u16::from_le_bytes(*pair));
        }
        self.stale = pairs.len().min(2);
        if let [byte] = tail {
            self.discard_stale();
            self.exchange_byte(*byte);
        }
        Ok(())
    }

    fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Infallible> {
        self.discard_stale();
        for i in 0..read.len().max(write.len()) {
            let byte = self.exchange_byte(write.get(i).copied().unwrap_or(0xff));
            if let Some(slot) = read.get_mut(i) {
                *slot = byte;
            }
        }
        Ok(())
    }

    fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Infallible> {
        self.discard_stale();
        for word in words {
            *word = self.exchange_byte(*word);
        }
        Ok(())
    }

    #[inline]
    fn flush(&mut self) -> Result<(), Infallible> {
        self.discard_stale();
        while self.spi.sr.read().bsy().bit_is_set() {}
        Ok(())
    }
}
