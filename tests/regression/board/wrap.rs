//! The linker wraps the platform functions, so the engine takes one tic per step and its keys
//! from the script, and every drawing call goes into the hash.

#![allow(unsafe_code, non_snake_case)]

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use apus_doom::engine::{self, Engine};
use apus_doom::video::draw::DrawColumnVars;
use regression_spec::hash::{self, Call, MAPS, START};
use regression_spec::script;

#[unsafe(export_name = "REGRESSION_STEPS")]
static STEPS: AtomicU32 = AtomicU32::new(0);
#[unsafe(export_name = "REGRESSION_HASH")]
static HASH: AtomicU32 = AtomicU32::new(START);
#[unsafe(export_name = "REGRESSION_DONE")]
static DONE: AtomicBool = AtomicBool::new(false);

/// Runs one tic and draws it.
pub fn step(engine: &mut Engine) {
    STEPS.store(STEPS.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    engine.step();
}

/// The hash of the drawing calls so far.
pub fn hash() -> u32 {
    HASH.load(Ordering::Relaxed)
}

/// Marks the run as finished, for a simulator to read.
pub fn done() {
    DONE.store(true, Ordering::Relaxed);
}

fn record(call: Call, args: &[i32]) {
    let hash = hash::add(HASH.load(Ordering::Relaxed), call, args);
    HASH.store(hash, Ordering::Relaxed);
}

/// The engine's address `at` as an offset into its WAD, marked with `MAPS` in the map WAD.
#[inline(never)]
fn locate(at: *const u8) -> i32 {
    let (graphics, maps) = engine::wad_addresses();
    let at = at.addr();
    let in_maps = if maps > graphics {
        at >= maps
    } else {
        at < graphics
    };
    if in_maps {
        (MAPS | (at - maps) as u32) as i32
    } else {
        (at - graphics) as i32
    }
}

/// A column's fields that every column drawer reads.
fn column(d: *const DrawColumnVars) -> [i32; 6] {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*d };
    [
        d.x.into(),
        d.yl.into(),
        d.yh.into(),
        d.fracstep.into(),
        d.texturemid,
        locate(d.source),
    ]
}

/// A wall or sprite column's fields, with its colormap.
fn textured(d: *const DrawColumnVars) -> [i32; 7] {
    let [x, yl, yh, fracstep, texturemid, source] = column(d);
    // SAFETY: the engine passes its own column.
    let colormap = locate(unsafe { &*d }.colormap);
    [x, yl, yh, fracstep, texturemid, source, colormap]
}

fn flat(color: u8, d: *const DrawColumnVars) -> [i32; 4] {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*d };
    [color.into(), d.x.into(), d.yl.into(), d.yh.into()]
}

/// `wrap!(wrapper => real(arguments), call, values)` defines `wrapper`, which adds `call` with
/// `values` to the hash, then calls the platform function `real`.
macro_rules! wrap {
    ($wrap:ident => $real:ident($($arg:ident: $ty:ty),*), $call:ident, $args:expr) => {
        unsafe extern "C" {
            fn $real($($arg: $ty),*);
        }

        #[unsafe(no_mangle)]
        extern "C" fn $wrap($($arg: $ty),*) {
            record(Call::$call, &$args);
            // SAFETY: the wrapped platform function, with the engine's arguments.
            unsafe { $real($($arg),*) }
        }
    };
}

wrap!(__wrap_R_DrawColumnWall => __real_R_DrawColumnWall(d: *const DrawColumnVars), ColumnWall, textured(d));
wrap!(__wrap_R_DrawColumnSprite => __real_R_DrawColumnSprite(d: *const DrawColumnVars), ColumnSprite, textured(d));
wrap!(__wrap_R_DrawFuzzColumn => __real_R_DrawFuzzColumn(d: *const DrawColumnVars), FuzzColumn, column(d));
wrap!(__wrap_R_DrawColumnFlat => __real_R_DrawColumnFlat(color: u8, d: *const DrawColumnVars), ColumnFlat, flat(color, d));
wrap!(__wrap_V_ClearViewWindow => __real_V_ClearViewWindow(), ClearViewWindow, []);
wrap!(__wrap_V_DrawPatchScaled => __real_V_DrawPatchScaled(x: i16, y: i16, patch: *const u8), PatchScaled, [x.into(), y.into(), locate(patch)]);
wrap!(__wrap_V_DrawPatchNotScaled => __real_V_DrawPatchNotScaled(x: i16, y: i16, patch: *const u8), PatchNotScaled, [x.into(), y.into(), locate(patch)]);
wrap!(__wrap_V_DrawBackground => __real_V_DrawBackground(tile: *const u8), Background, [locate(tile)]);
wrap!(__wrap_V_DrawRaw => __real_V_DrawRaw(offset: u32, pixels: *const u8, length: u32), Raw, [offset as i32, locate(pixels), length as i32]);
wrap!(__wrap_V_DrawRawRect => __real_V_DrawRawRect(pixels: *const u8, x: i16, y: i16, w: i16, h: i16), RawRect, [locate(pixels), x.into(), y.into(), w.into(), h.into()]);
wrap!(__wrap_V_DrawLine => __real_V_DrawLine(x0: i16, y0: i16, x1: i16, y1: i16, color: u8), Line, [x0.into(), y0.into(), x1.into(), y1.into(), color.into()]);
wrap!(__wrap_I_SetPalette => __real_I_SetPalette(palette: *const u8), Palette, [locate(palette)]);

#[unsafe(no_mangle)]
extern "C" fn __wrap_I_GetTime() -> i32 {
    STEPS.load(Ordering::Relaxed) as i32
}

#[unsafe(no_mangle)]
extern "C" fn __wrap_I_StartTic() {
    for (key, pressed) in script::keys(STEPS.load(Ordering::Relaxed)) {
        engine::post_key(key, pressed);
    }
}
