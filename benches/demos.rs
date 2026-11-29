//! Bench: the game plays a shareware demo to its end and prints each step's time in µs: a tic and
//! its frame, or with `BENCH_REALTIME` set at build time, a frame in real time with the tics due.
//! `BENCH_DEMO` at build time picks DEMO1, DEMO2 or DEMO3 (1, 2 or 3; 1 if unset).

#![no_std]
#![no_main]

use core::ffi::CStr;

use apus::hal::pac;
use apus_doom::engine::{self, Demo};
use cortex_m_rt::entry;
use cortex_m_semihosting::debug;
use defmt_rtt as _;
use panic_probe as _;

const NAME: &CStr = match option_env!("BENCH_DEMO") {
    Some(number) => match number.as_bytes() {
        [b'2'] => c"demo2",
        [b'3'] => c"demo3",
        _ => c"demo1",
    },
    None => c"demo1",
};

const DEMO: Demo = if option_env!("BENCH_REALTIME").is_some() {
    Demo::RealTime(NAME)
} else {
    Demo::Timed(NAME)
};

#[entry]
fn main() -> ! {
    defmt::info!("BENCH {=str}", NAME.to_str().unwrap_or("?"));
    let p = pac::Peripherals::take().unwrap();
    let core = cortex_m::Peripherals::take().unwrap();
    let mut engine = apus_doom::start(p, core, Some(DEMO));
    let hz = u64::from(engine::clock_hz());
    loop {
        let start = engine::cycles();
        engine.step();
        let us = u64::from(engine::cycles().wrapping_sub(start)) * 1_000_000 / hz;
        defmt::info!("STEP {=u64}", us);
    }
}

/// Ends the run when the engine quits at the demo's end.
#[allow(unsafe_code, non_snake_case)]
#[unsafe(no_mangle)]
extern "C" fn __wrap_I_Quit() -> ! {
    #[cfg(feature = "stats")]
    apus_doom::storage::wad::stats::report(|site| {
        let location = site.location.map_or(("?", 0), |l| (l.file(), l.line()));
        defmt::info!(
            "NOR flash {=str}:{=u32} calls {=u32} reads {=u32} bytes {=u32}",
            location.0,
            location.1,
            site.calls,
            site.reads,
            site.bytes,
        );
    });
    defmt::info!("END");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::bkpt();
    }
}
