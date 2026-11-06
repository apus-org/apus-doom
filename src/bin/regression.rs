//! Regression run: the game on a fixed script, one tic per step. Prints the hash of the
//! drawing calls, to compare with the reference, and the time per tic.

#![no_std]
#![no_main]

use apus::hal::pac;
use apus_doom::engine;
use apus_doom::regression::{self, script::PLAY, script::TICS};
use cortex_m_rt::entry;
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

    /// The upper end of the bin below which `per_mille` ‰ of the tics took; the longest time if
    /// that is the last bin, which holds every longer time too.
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

#[entry]
fn main() -> ! {
    defmt::info!("apus-doom regression run");

    let p = pac::Peripherals::take().unwrap();
    let core = cortex_m::Peripherals::take().unwrap();
    let mut engine = apus_doom::start(p, core);
    let hz = u64::from(engine::clock_hz());
    let mut times = Times {
        bins: [0; BINS],
        count: 0,
        sum: 0,
        max: 0,
    };
    for tic in 1..=TICS {
        let start = engine::cycles();
        regression::step(&mut engine);
        if tic >= PLAY {
            let cycles = u64::from(engine::cycles().wrapping_sub(start));
            times.add((cycles * 1_000_000 / hz) as u32);
        }
        if tic % 100 == 0 {
            defmt::info!("tic {=u32} hash {=u32:08x}", tic, regression::hash());
        }
    }

    defmt::info!("HASH {=u32:08x}", regression::hash());
    defmt::info!(
        "{=u32} tics of play: mean {=u32} us, median {=u32} us, p99 {=u32} us, max {=u32} us",
        times.count,
        times.sum / times.count,
        times.quantile(500),
        times.quantile(990),
        times.max,
    );
    loop {
        cortex_m::asm::bkpt();
    }
}
