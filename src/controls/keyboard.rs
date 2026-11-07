//! Keys from a computer over the VCOM port: frames of the held keys, femto-doom's key bits split
//! into `0b100` + bits 0–4, `0b010` + bits 5–9 and `0b001` + both XORed.

#![allow(unsafe_code)]

use core::cell::RefCell;
use core::sync::atomic::{AtomicU16, AtomicU32, Ordering};

use apus::hal::pac::{self, USART3, interrupt};
use apus::hal::prelude::*;
use apus::hal::rcc::Rcc;
use apus::hal::serial::{Event, Rx};
use apus::hal::time::Bps;
use apus::peripherals::serial::usart3::{self, Usart3Pins};
use cortex_m::interrupt::Mutex;
use cortex_m::peripheral::NVIC;

const BAUD: Bps = Bps(115_200);

/// Tics without a frame after which the keys count as released.
const STALE: u8 = 8;

const MARK: u8 = 0b1110_0000;
const LOW: u8 = 0b1000_0000;
const HIGH: u8 = 0b0100_0000;
const CHECK: u8 = 0b0010_0000;
const BITS: u8 = 0b0001_1111;

static KEYS: AtomicU16 = AtomicU16::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(0);
static RECEIVER: Mutex<RefCell<Option<Receiver>>> = Mutex::new(RefCell::new(None));

struct Receiver {
    rx: Rx<USART3>,
    /// The frame so far: its low bits, then its high bits.
    low: Option<u8>,
    high: Option<u8>,
}

impl Receiver {
    fn byte(&mut self, byte: u8) {
        let bits = byte & BITS;
        match (byte & MARK, self.low, self.high) {
            (LOW, _, _) => (self.low, self.high) = (Some(bits), None),
            (HIGH, Some(_), None) => self.high = Some(bits),
            (CHECK, Some(low), Some(high)) if low ^ high == bits => {
                KEYS.store(u16::from(high) << 5 | u16::from(low), Ordering::Relaxed);
                FRAMES.store(FRAMES.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
                (self.low, self.high) = (None, None);
            }
            _ => (self.low, self.high) = (None, None),
        }
    }
}

pub struct Keyboard {
    frames: u32,
    stale: u8,
}

impl Keyboard {
    /// Listens on USART3, as apus-rs wires it to the VCOM port.
    pub fn new(usart: pac::USART3, pins: Usart3Pins, rcc: &mut Rcc) -> Self {
        let mut serial = usart3::init(usart, pins, BAUD, rcc);
        serial.listen(Event::Rxne);
        let (_, rx) = serial.split();
        cortex_m::interrupt::free(|cs| {
            RECEIVER.borrow(cs).replace(Some(Receiver {
                rx,
                low: None,
                high: None,
            }))
        });
        // SAFETY: the handler only takes the receiver inside a critical section.
        unsafe { NVIC::unmask(pac::Interrupt::USART3_4) };
        Self {
            frames: 0,
            stale: STALE,
        }
    }

    /// The held keys, as femto-doom numbers them; none once the computer stops sending.
    pub fn keys(&mut self) -> u16 {
        let frames = FRAMES.load(Ordering::Relaxed);
        if frames != self.frames {
            (self.frames, self.stale) = (frames, 0);
        } else if self.stale < STALE {
            self.stale += 1;
        }
        if self.stale < STALE {
            KEYS.load(Ordering::Relaxed)
        } else {
            0
        }
    }
}

#[interrupt]
fn USART3_4() {
    cortex_m::interrupt::free(|cs| {
        if let Some(receiver) = RECEIVER.borrow(cs).borrow_mut().as_mut() {
            loop {
                match receiver.rx.read() {
                    Ok(byte) => receiver.byte(byte),
                    Err(nb::Error::WouldBlock) => break,
                    Err(nb::Error::Other(_)) => (receiver.low, receiver.high) = (None, None),
                }
            }
        }
    });
}
