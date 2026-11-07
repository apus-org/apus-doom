//! femto-doom: entry points and platform functions.

#![allow(unsafe_code, non_snake_case)]

use core::cell::RefCell;
use core::ffi::{CStr, c_char, c_int};
use core::ptr;
use core::slice;
use core::sync::atomic::{AtomicU32, Ordering};

use cortex_m::peripheral::SYST;
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::exception;
use static_cell::{ConstStaticCell, StaticCell};

use crate::controls::Controls;
use crate::storage::wads::Wads;
use crate::video::draw;
use crate::video::screen::Screen;

const ZONE_SIZE: usize = 6144;
const TIC_RATE: u32 = 35;

#[repr(C, align(8))]
struct Zone([u8; ZONE_SIZE]);

static ZONE: ConstStaticCell<Zone> = ConstStaticCell::new(Zone([0; ZONE_SIZE]));

static TICS: AtomicU32 = AtomicU32::new(0);
static SYSCLK: AtomicU32 = AtomicU32::new(0);

/// Shared by the platform functions.
pub(crate) struct Platform {
    pub wads: Wads,
    pub screen: Screen,
    controls: Controls,
    pub draw: draw::State,
    /// The palette the engine set last, until it is taken over.
    palette: Option<usize>,
}

struct Shared(RefCell<Option<&'static mut Platform>>);

// SAFETY: only the platform functions reach it, which the engine calls in thread mode; no
// interrupt handler does.
unsafe impl Sync for Shared {}

static PLATFORM: Shared = Shared(RefCell::new(None));
static PLATFORM_CELL: StaticCell<Platform> = StaticCell::new();

pub(crate) fn with<R>(f: impl FnOnce(&mut Platform) -> R) -> R {
    f(PLATFORM
        .0
        .borrow_mut()
        .as_deref_mut()
        .expect("platform function outside the engine"))
}

unsafe extern "C" {
    fn W_SetWads(iwad: *const u8, maps: *const u8);
    fn D_DoomInit(argc: c_int, argv: *const *const c_char);
    fn D_DoomStep();
    fn D_PostEvent(event: *const Event);
}

#[repr(i32)]
enum EventKind {
    KeyDown,
    KeyUp,
}

#[repr(C)]
struct Event {
    kind: EventKind,
    key: i16,
}

/// The game; there is only one, as the engine's state is global.
pub struct Engine {
    _private: (),
}

impl Engine {
    /// Sets the game up on the WADs, drawing on `screen`, played with `controls`, with tics
    /// from `syst` at `sysclk` Hz.
    ///
    /// # Panics
    ///
    /// On a second call.
    pub fn init(
        wads: Wads,
        screen: Screen,
        controls: Controls,
        mut syst: SYST,
        sysclk: u32,
    ) -> Self {
        let (graphics, maps) = wads.addresses();
        let platform = PLATFORM_CELL.init(Platform {
            wads,
            screen,
            controls,
            draw: draw::State::new(),
            palette: None,
        });
        *PLATFORM.0.borrow_mut() = Some(platform);
        SYSCLK.store(sysclk, Ordering::Relaxed);
        syst.set_clock_source(SystClkSource::Core);
        syst.set_reload(sysclk / TIC_RATE - 1);
        syst.clear_current();
        syst.enable_interrupt();
        syst.enable_counter();
        // SAFETY: the addresses are inside the image, which `W_Fetch` reads.
        unsafe {
            W_SetWads(
                ptr::without_provenance(graphics),
                ptr::without_provenance(maps),
            );
            D_DoomInit(0, ptr::null());
        }
        Self { _private: () }
    }

    /// Runs the tics that are due and draws one frame.
    pub fn step(&mut self) {
        with(Platform::take_palette);
        // SAFETY: `init` has set the engine up.
        unsafe { D_DoomStep() }
    }
}

/// Core clock cycles since `Engine::init`, wrapping after 2³² of them.
pub fn cycles() -> u32 {
    let period = SYST::get_reload() + 1;
    loop {
        let tics = TICS.load(Ordering::Relaxed);
        let left = SYST::get_current();
        if TICS.load(Ordering::Relaxed) == tics {
            return tics.wrapping_mul(period).wrapping_add(period - 1 - left);
        }
    }
}

/// The core clock in Hz.
pub fn clock_hz() -> u32 {
    SYSCLK.load(Ordering::Relaxed)
}

/// Posts a key going down (`pressed`) or up to the engine.
pub(crate) fn post_key(key: u8, pressed: bool) {
    let kind = if pressed {
        EventKind::KeyDown
    } else {
        EventKind::KeyUp
    };
    let event = Event {
        kind,
        key: key.into(),
    };
    // SAFETY: the engine copies what it needs from the event.
    unsafe { D_PostEvent(&event) };
}

impl Platform {
    fn take_palette(&mut self) {
        let Some(palette) = self.palette.take() else {
            return;
        };
        let mut rgb = [0; 48];
        for first in (0..256).step_by(rgb.len() / 3) {
            self.wads.fetch(palette + 3 * first, &mut rgb);
            self.screen.set_colors(first, &rgb);
        }
    }
}

#[exception]
fn SysTick() {
    TICS.store(TICS.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
}

fn as_str(message: &CStr) -> &str {
    message.to_str().map_or("(not UTF-8)", str::trim_end)
}

#[unsafe(no_mangle)]
extern "C" fn I_Log(text: *const c_char) {
    // SAFETY: the engine passes a NUL-terminated buffer.
    let text = unsafe { CStr::from_ptr(text) };
    defmt::info!("{=str}", as_str(text));
}

#[unsafe(no_mangle)]
extern "C" fn I_Fatal(message: *const c_char) -> ! {
    // SAFETY: the engine passes a NUL-terminated buffer.
    let message = unsafe { CStr::from_ptr(message) };
    defmt::error!("{=str}", as_str(message));
    panic_probe::hard_fault()
}

#[unsafe(no_mangle)]
extern "C" fn I_ZoneBase(size: *mut u32) -> *mut u8 {
    let zone = ZONE.take();
    // SAFETY: the engine passes its own `uint32_t`.
    unsafe { size.write(ZONE_SIZE as u32) };
    zone.0.as_mut_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn W_Fetch(src: *const u8, dst: *mut u8, len: u16) {
    // SAFETY: the engine passes a buffer of its own of at least `len` bytes.
    let dst = unsafe { slice::from_raw_parts_mut(dst, len.into()) };
    with(|p| p.wads.fetch(src.addr(), dst));
}

#[unsafe(no_mangle)]
extern "C" fn I_Quit() -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}

#[unsafe(no_mangle)]
extern "C" fn I_GetTime() -> i32 {
    TICS.load(Ordering::Relaxed) as i32
}

#[unsafe(no_mangle)]
extern "C" fn I_StartTic() {
    for (key, pressed) in with(|p| p.controls.poll()) {
        post_key(key, pressed);
    }
}

#[unsafe(no_mangle)]
extern "C" fn DMX_Play(_id: c_int) {}

#[unsafe(no_mangle)]
extern "C" fn I_SetPalette(palette: *const u8) {
    with(|p| p.palette = Some(palette.addr()));
}

#[unsafe(no_mangle)]
extern "C" fn I_FinishUpdate() {}

#[unsafe(no_mangle)]
extern "C" fn I_StartWipe() {}

#[unsafe(no_mangle)]
extern "C" fn I_FinishWipe() {}
