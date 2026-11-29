//! Regression run: the game plays the demo to its end, one tic per step. Prints the hash of the
//! drawing calls, to compare with the reference, and the time per tic.

#![no_std]
#![no_main]

mod wrap;

use core::cell::RefCell;

use apus::hal::pac;
use apus_doom::engine::{self, Demo};
use cortex_m::interrupt::{self, Mutex};
use cortex_m_rt::entry;
use cortex_m_semihosting::debug;
use defmt_rtt as _;
use panic_probe as _;

/// Histogram bins of a millisecond, in µs.
const BIN: u32 = 1000;
const BINS: usize = 128;

/// Times per tic, in µs.
struct Times {
    bins: [u16; BINS],
    count: u32,
    sum: u32,
    max: u32,
}

impl Times {
    fn add(&mut self, us: u32) {
        self.bins[((us / BIN) as usize).min(BINS - 1)] += 1;
        self.count += 1;
        self.sum += us;
        self.max = self.max.max(us);
    }

    /// The upper end of the bin below which `per_mille` ‰ of the tics took; the longest time for
    /// the last bin.
    fn quantile(&self, per_mille: u32) -> u32 {
        let wanted = self.count * per_mille / 1000;
        let mut seen = 0;
        for (bin, &n) in (1..).zip(&self.bins[..BINS - 1]) {
            seen += u32::from(n);
            if seen > wanted {
                return bin * BIN;
            }
        }
        self.max
    }
}

static TIMES: Mutex<RefCell<Times>> = Mutex::new(RefCell::new(Times {
    bins: [0; BINS],
    count: 0,
    sum: 0,
    max: 0,
}));

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom regression run");

    let p = pac::Peripherals::take().unwrap();
    let core = cortex_m::Peripherals::take().unwrap();
    let mut engine = apus_doom::start(p, core, Some(Demo::Timed(regression_spec::DEMO)));
    let hz = u64::from(engine::clock_hz());
    loop {
        let start = engine::cycles();
        let tic = wrap::step(&mut engine);
        let us = (u64::from(engine::cycles().wrapping_sub(start)) * 1_000_000 / hz) as u32;
        interrupt::free(|cs| TIMES.borrow(cs).borrow_mut().add(us));
        if tic.is_multiple_of(100) {
            defmt::info!("tic {=u32} hash {=u32:08x}", tic, wrap::hash());
        }
    }
}

/// Reports the run when the engine quits at the demo's end.
fn finish() -> ! {
    wrap::done();
    defmt::info!("HASH {=u32:08x}", wrap::hash());
    interrupt::free(|cs| {
        let times = TIMES.borrow(cs).borrow();
        defmt::info!(
            "{=u32} tics: mean {=u32} us, median {=u32} us, p99 {=u32} us, max {=u32} us",
            times.count,
            times.sum / times.count.max(1),
            times.quantile(500),
            times.quantile(990),
            times.max,
        );
    });
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::bkpt();
    }
}
