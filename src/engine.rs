//! femto-doom: entry points and platform functions.

#![allow(unsafe_code, non_snake_case)]

use core::cell::{RefCell, UnsafeCell};
use core::ffi::{CStr, c_char, c_int};
use core::ptr;
use core::slice;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use cortex_m::peripheral::SYST;
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{ExceptionFrame, exception};
use static_cell::StaticCell;

use crate::controls::Controls;
use crate::sound;
use crate::storage::wad::Wad;
use crate::video::draw;
use crate::video::screen::Screen;

const ZONE_SIZE: usize = 8128;
const TIC_RATE: u32 = 35;

#[repr(C, align(8))]
struct Zone(UnsafeCell<[u8; ZONE_SIZE]>);

// SAFETY: only reached through the pointer that `I_ZoneBase` hands out once, in thread mode.
unsafe impl Sync for Zone {}

/// The zone alone, so that its symbol's size is the zone size.
#[unsafe(no_mangle)]
static ZONE: Zone = Zone(UnsafeCell::new([0; ZONE_SIZE]));
static ZONE_TAKEN: AtomicBool = AtomicBool::new(false);

static TICKS: AtomicU32 = AtomicU32::new(0);
static SYSCLK: AtomicU32 = AtomicU32::new(0);

/// Shared by the platform functions.
pub(crate) struct Platform {
    pub wad: Wad,
    pub screen: Screen,
    controls: Controls,
    knob: sound::Knob,
    music: sound::Music,
    pub draw: draw::State,
    /// The palette the engine set last, until it is taken over.
    palette: Option<usize>,
}

struct Shared(RefCell<Option<&'static mut Platform>>);

// SAFETY: only the platform functions reach it, which the engine calls in thread mode; no
// interrupt handler does.
unsafe impl Sync for Shared {}

static PLATFORM: Shared = Shared(RefCell::new(None));

/// Doom's command line, which the engine keeps.
struct Argv([*const c_char; 3]);

// SAFETY: the pointers lead to static strings, which are only read.
unsafe impl Send for Argv {}

static ARGV: StaticCell<Argv> = StaticCell::new();
static PLATFORM_CELL: StaticCell<Platform> = StaticCell::new();

pub(crate) fn with<R>(f: impl FnOnce(&mut Platform) -> R) -> R {
    f(PLATFORM
        .0
        .borrow_mut()
        .as_deref_mut()
        .expect("platform function outside the engine"))
}

unsafe extern "C" {
    fn W_SetWad(wad: *const u8);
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

/// A demo for the game to play once, by its lump name.
#[derive(Clone, Copy)]
pub enum Demo {
    /// One tic per step, as fast as the board goes.
    Timed(&'static CStr),
    /// In real time, as a player sees it.
    RealTime(&'static CStr),
}

/// The game; there is only one.
pub struct Engine {
    _private: (),
}

impl Engine {
    /// Sets the game up on the WAD, drawing on `screen` with `draw`, played with `controls`,
    /// its volume set with `knob`, with tics from `syst` at `sysclk` Hz. With `demo`, the game
    /// plays that demo once and quits at its end.
    ///
    /// # Panics
    ///
    /// On a second call.
    #[expect(clippy::too_many_arguments, reason = "the board's parts the game uses")]
    pub fn init(
        wad: Wad,
        screen: Screen,
        draw: draw::State,
        controls: Controls,
        knob: sound::Knob,
        mut syst: SYST,
        sysclk: u32,
        demo: Option<Demo>,
    ) -> Self {
        let address = wad.address();
        let platform = PLATFORM_CELL.init(Platform {
            wad,
            screen,
            controls,
            knob,
            music: sound::Music::default(),
            draw,
            palette: None,
        });
        *PLATFORM.0.borrow_mut() = Some(platform);
        SYSCLK.store(sysclk, Ordering::Relaxed);
        syst.set_clock_source(SystClkSource::Core);
        syst.set_reload(sysclk / sound::RATE - 1);
        syst.clear_current();
        syst.enable_interrupt();
        syst.enable_counter();
        let argv = ARGV.init(Argv(match demo {
            Some(Demo::Timed(name)) => [c"doom".as_ptr(), c"-timedemo".as_ptr(), name.as_ptr()],
            Some(Demo::RealTime(name)) => [c"doom".as_ptr(), c"-playdemo".as_ptr(), name.as_ptr()],
            None => [c"doom".as_ptr(), ptr::null(), ptr::null()],
        }));
        // SAFETY: the address is inside the image, which `W_Fetch` reads; the command line is
        // static.
        unsafe {
            W_SetWad(ptr::without_provenance(address));
            D_DoomInit(if demo.is_some() { 3 } else { 1 }, argv.0.as_ptr());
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
        let ticks = TICKS.load(Ordering::Relaxed);
        let left = SYST::get_current();
        if TICKS.load(Ordering::Relaxed) == ticks {
            return ticks.wrapping_mul(period).wrapping_add(period - 1 - left);
        }
    }
}

/// Where the WAD starts, as the engine sees it.
pub fn wad_address() -> usize {
    with(|p| p.wad.address())
}

/// The core clock in Hz.
pub fn clock_hz() -> u32 {
    SYSCLK.load(Ordering::Relaxed)
}

/// Posts a key going down (`pressed`) or up to the engine.
fn post_key(key: u8, pressed: bool) {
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
            self.wad.fetch(palette + 3 * first, &mut rgb);
            self.screen.set_colors(first, &rgb);
        }
    }
}

/// Errors and panics end here.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! {
    // SAFETY: a hard fault stops everything else.
    unsafe { sound::silence() };
    loop {
        cortex_m::asm::nop();
    }
}

#[exception]
fn SysTick() {
    TICKS.store(TICKS.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    sound::tick();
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
    assert!(!ZONE_TAKEN.load(Ordering::Relaxed), "zone taken twice");
    ZONE_TAKEN.store(true, Ordering::Relaxed);
    // SAFETY: the engine passes its own `uint32_t`.
    unsafe { size.write(ZONE_SIZE as u32) };
    ZONE.0.get().cast()
}

#[unsafe(no_mangle)]
extern "C" fn W_Fetch(src: *const u8, dst: *mut u8, len: u16) {
    // SAFETY: the engine passes a buffer of its own of at least `len` bytes.
    let dst = unsafe { slice::from_raw_parts_mut(dst, len.into()) };
    with(|p| p.wad.fetch(src.addr(), dst));
}

#[unsafe(no_mangle)]
extern "C" fn I_Quit() -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}

#[unsafe(no_mangle)]
extern "C" fn I_GetTime() -> i32 {
    (TICKS.load(Ordering::Relaxed) / (sound::RATE / TIC_RATE)) as i32
}

#[unsafe(no_mangle)]
extern "C" fn I_StartTic() {
    with(|p| p.knob.poll());
    for (key, pressed) in with(|p| p.controls.poll()) {
        post_key(key, pressed);
    }
}

#[unsafe(no_mangle)]
extern "C" fn DMX_PlaySound(sound: *const u8, volume: u8) {
    with(|p| sound::play(&mut p.wad, sound.addr(), volume));
}

#[unsafe(no_mangle)]
extern "C" fn DMX_PlaySong(song: *const u8, looping: c_int) {
    let song = (!song.is_null()).then(|| song.addr());
    with(|p| p.music.play(&mut p.wad, song, looping != 0));
}

#[unsafe(no_mangle)]
extern "C" fn I_SetPalette(palette: *const u8) {
    with(|p| p.palette = Some(palette.addr()));
}

#[unsafe(no_mangle)]
extern "C" fn I_FinishUpdate() {
    with(|p| p.music.read_ahead(&mut p.wad));
}

#[unsafe(no_mangle)]
extern "C" fn I_StartWipe() {}

#[unsafe(no_mangle)]
extern "C" fn I_FinishWipe() {}
