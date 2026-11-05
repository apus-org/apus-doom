//! femto-doom: entry points and platform functions.

#![allow(unsafe_code, non_snake_case)]

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr;

use static_cell::ConstStaticCell;

const ZONE_SIZE: usize = 6808;

#[repr(C, align(8))]
struct Zone([u8; ZONE_SIZE]);

static ZONE: ConstStaticCell<Zone> = ConstStaticCell::new(Zone([0; ZONE_SIZE]));

#[repr(C)]
pub struct DrawColumnVars {
    pub x: i16,
    pub yl: i16,
    pub yh: i16,
    pub fracstep: u16,
    pub texturemid: i32,
    pub source: *const u8,
    pub colormap: *const u8,
}

#[repr(C)]
pub struct Patch {
    pub width: i16,
    pub height: i16,
    pub leftoffset: i16,
    pub topoffset: i16,
}

unsafe extern "C" {
    fn W_SetWads(iwad: *const u8, maps: *const u8);
    fn D_DoomInit(argc: c_int, argv: *const *const c_char);
    fn D_DoomStep();
}

/// The game; there is only one, as the engine's state is global.
pub struct Engine {
    _private: (),
}

impl Engine {
    /// Sets the game up on the graphics WAD and the map WAD.
    ///
    /// # Panics
    ///
    /// If a WAD is not 4-byte aligned, or on a second call.
    pub fn init(graphics: &'static [u8], maps: &'static [u8]) -> Self {
        assert!((graphics.as_ptr() as usize).is_multiple_of(4));
        assert!((maps.as_ptr() as usize).is_multiple_of(4));
        // SAFETY: both WADs live forever; a second call panics in `I_ZoneBase`, before the
        // engine reads them.
        unsafe {
            W_SetWads(graphics.as_ptr(), maps.as_ptr());
            D_DoomInit(0, ptr::null());
        }
        Self { _private: () }
    }

    /// Runs the tics that are due and draws one frame.
    pub fn step(&mut self) {
        // SAFETY: `init` has set the engine up.
        unsafe { D_DoomStep() }
    }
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
    // SAFETY: the engine reads only inside the WADs, which live forever, into a buffer of its
    // own of at least `len` bytes.
    unsafe { ptr::copy_nonoverlapping(src, dst, len.into()) };
}

#[unsafe(no_mangle)]
extern "C" fn I_Quit() -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}

#[unsafe(no_mangle)]
extern "C" fn I_GetTime() -> i32 {
    0
}

#[unsafe(no_mangle)]
extern "C" fn I_StartTic() {}

#[unsafe(no_mangle)]
extern "C" fn DMX_Play(_id: c_int) {}

#[unsafe(no_mangle)]
extern "C" fn I_SetPalette(_palette: *const u8) {}

#[unsafe(no_mangle)]
extern "C" fn I_FinishUpdate() {}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnWall(_dcvars: *const DrawColumnVars) {}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnSprite(_dcvars: *const DrawColumnVars) {}

#[unsafe(no_mangle)]
extern "C" fn R_DrawFuzzColumn(_dcvars: *const DrawColumnVars) {}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnFlat(_color: u8, _dcvars: *const DrawColumnVars) {}

#[unsafe(no_mangle)]
extern "C" fn V_ClearViewWindow() {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchScaled(_x: i16, _y: i16, _patch: *const Patch) {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchNotScaled(_x: i16, _y: i16, _patch: *const Patch) {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawBackground(_tile: *const u8) {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRaw(_offset: u32, _pixels: *const u8, _length: u32) {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRawRect(_pixels: *const u8, _x: i16, _y: i16, _w: i16, _h: i16) {}

#[unsafe(no_mangle)]
extern "C" fn V_DrawLine(_x0: i16, _y0: i16, _x1: i16, _y1: i16, _color: u8) {}

#[unsafe(no_mangle)]
extern "C" fn wipe_StartScreen() {}

#[unsafe(no_mangle)]
extern "C" fn D_Wipe() {
    I_FinishUpdate();
}

const _: () = assert!(size_of::<*const c_void>() == 4);
