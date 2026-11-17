//! The USB peripheral's 1 KiB packet memory as RAM, with USB itself left off. It takes 16-bit
//! writes only; a byte write lands in both bytes of its pair, a 32-bit access in one pair.

#![allow(unsafe_code)]

use core::ptr;

use apus::hal::pac::USB;
use apus::hal::usb::{Peripheral, UsbBus};
use apus::peripherals::usb::UsbPins;

const BASE: usize = 0x4000_6000;

/// `N` bytes of the packet memory from `start`, read by bytes or pairs and written by pairs.
pub struct Region<const N: usize> {
    start: usize,
}

// SAFETY: a region is the only handle on its bytes.
unsafe impl<const N: usize> Send for Region<N> {}

impl<const N: usize> Region<N> {
    fn pair_at(&self, i: usize) -> *mut u16 {
        assert!(i < N / 2);
        ptr::without_provenance_mut(BASE + self.start + 2 * i)
    }

    /// Byte `i`.
    #[inline]
    pub fn byte(&self, i: usize) -> u8 {
        assert!(i < N);
        // SAFETY: inside the packet memory, which `take` has clocked; byte reads are allowed.
        unsafe { ptr::without_provenance::<u8>(BASE + self.start + i).read_volatile() }
    }

    /// Bytes `2 * i` and `2 * i + 1`.
    #[inline]
    pub fn pair(&self, i: usize) -> [u8; 2] {
        // SAFETY: inside the packet memory, which `take` has clocked.
        unsafe { self.pair_at(i).read_volatile() }.to_ne_bytes()
    }

    /// Sets bytes `2 * i` and `2 * i + 1`.
    #[inline]
    pub fn set_pair(&mut self, i: usize, pair: [u8; 2]) {
        // SAFETY: inside the packet memory, which `take` has clocked; a 16-bit write.
        unsafe { self.pair_at(i).write_volatile(u16::from_ne_bytes(pair)) }
    }

    /// Copies `bytes` to the pairs from pair `i` on; an odd last byte goes with a zero.
    pub fn set_pairs(&mut self, i: usize, bytes: &[u8]) {
        let (pairs, rest) = bytes.as_chunks::<2>();
        for (k, &pair) in pairs.iter().enumerate() {
            self.set_pair(i + k, pair);
        }
        if let [last] = rest {
            self.set_pair(i + pairs.len(), [*last, 0]);
        }
    }
}

/// The packet memory, split by user.
pub struct Regions {
    pub palette: Region<512>,
    pub colormap: Region<256>,
    pub sound: Region<256>,
}

/// Clocks the USB peripheral through its HAL driver, which leaves USB itself off, and splits its
/// packet memory.
pub fn take(usb: USB, pins: UsbPins) -> Regions {
    UsbBus::new(Peripheral {
        usb,
        pin_dm: pins.dm,
        pin_dp: pins.dp,
    });
    Regions {
        palette: Region { start: 0 },
        colormap: Region { start: 512 },
        sound: Region { start: 768 },
    }
}
