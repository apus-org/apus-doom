//! Reference for apus-doom regression runs: the engine on the host, playing the same demo to its
//! end. With a demo and a zone size, it plays that demo in a zone of that size instead.

use std::ffi::{CStr, CString, c_char, c_int};
use std::ops::Range;
use std::process::exit;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::{env, fs, ptr, slice};

use regression_spec::hash::{self, Call, START};

/// The regression run's zone size.
const REGRESSION_ZONE: usize = 1 << 17;

static ZONE_SIZE: AtomicUsize = AtomicUsize::new(REGRESSION_ZONE);

unsafe extern "C" {
    fn W_SetWad(wad: *const u8);
    fn D_DoomInit(argc: c_int, argv: *const *const c_char);
    fn D_DoomStep();
}

#[repr(C)]
struct DrawColumnVars {
    x: i16,
    yl: i16,
    yh: i16,
    fracstep: u16,
    texturemid: i32,
    source: *const u8,
    colormap: *const u8,
}

/// The WAD's addresses.
static WAD: OnceLock<Range<usize>> = OnceLock::new();
static STEPS: AtomicU32 = AtomicU32::new(0);
static HASH: AtomicU32 = AtomicU32::new(START);

fn record(call: Call, args: &[i32]) {
    let hash = hash::add(HASH.load(Ordering::Relaxed), call, args);
    HASH.store(hash, Ordering::Relaxed);
}

/// `at` as an offset into the WAD.
fn locate(at: *const u8) -> i32 {
    let wad = WAD.get().expect("engine call before the run");
    let at = at.addr();
    assert!(wad.contains(&at), "address {at:#x} outside the WAD");
    (at - wad.start) as i32
}

/// The file's bytes, 4-byte aligned as `W_SetWad` asks.
fn load(path: &str) -> &'static [u8] {
    let bytes = fs::read(path).unwrap_or_else(|error| {
        eprintln!("{path}: {error}");
        exit(1)
    });
    let words = vec![0u32; bytes.len().div_ceil(4)].leak();
    // SAFETY: the words are at least as many bytes as the file and only read as bytes from now on.
    let buffer = unsafe { slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), bytes.len()) };
    buffer.copy_from_slice(&bytes);
    buffer
}

fn addresses(wad: &[u8]) -> Range<usize> {
    let range = wad.as_ptr_range();
    range.start.addr()..range.end.addr()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let (wad, demo) = match args.as_slice() {
        [_, wad] => (wad, regression_spec::DEMO),
        [_, wad, demo, zone] => {
            let Ok(zone) = zone.parse() else {
                eprintln!("{zone}: not a size in bytes");
                exit(2)
            };
            ZONE_SIZE.store(zone, Ordering::Relaxed);
            let Ok(demo) = CString::new(demo.as_str()) else {
                eprintln!("{demo}: not a demo name");
                exit(2)
            };
            (wad, &*Box::leak(demo.into_boxed_c_str()))
        }
        _ => {
            eprintln!("usage: regression-host WAD [DEMO ZONE]");
            exit(2)
        }
    };
    play(wad, demo)
}

/// Plays the demo, one tic per step, until the engine quits at its end.
fn play(wad: &str, demo: &'static CStr) -> ! {
    let wad = load(wad);
    WAD.set(addresses(wad)).unwrap();
    let argv: &[*const c_char] = [c"doom", c"-timedemo", demo]
        .map(CStr::as_ptr)
        .to_vec()
        .leak();
    // SAFETY: the WAD and the command line live until the end, the WAD is 4-byte aligned.
    unsafe {
        W_SetWad(wad.as_ptr());
        D_DoomInit(argv.len() as c_int, argv.as_ptr());
    }
    loop {
        let tic = STEPS.load(Ordering::Relaxed) + 1;
        STEPS.store(tic, Ordering::Relaxed);
        // SAFETY: the engine is set up.
        unsafe { D_DoomStep() };
        if tic.is_multiple_of(100) {
            println!("tic {tic} hash {:08x}", HASH.load(Ordering::Relaxed));
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn I_ZoneBase(size: *mut u32) -> *mut u8 {
    let bytes = ZONE_SIZE.load(Ordering::Relaxed);
    let zone = vec![0u128; bytes.div_ceil(16)].leak();
    // SAFETY: the engine passes its own `uint32_t`.
    unsafe { size.write(bytes as u32) };
    zone.as_mut_ptr().cast()
}

#[unsafe(no_mangle)]
extern "C" fn I_GetTime() -> i32 {
    STEPS.load(Ordering::Relaxed) as i32
}

#[unsafe(no_mangle)]
extern "C" fn I_StartTic() {}

#[unsafe(no_mangle)]
extern "C" fn I_Quit() -> ! {
    println!("HASH {:08x}", HASH.load(Ordering::Relaxed));
    exit(0)
}

#[unsafe(no_mangle)]
extern "C" fn I_Log(text: *const c_char) {
    // SAFETY: the engine passes a NUL-terminated buffer.
    eprint!("{}", unsafe { CStr::from_ptr(text) }.to_string_lossy());
}

#[unsafe(no_mangle)]
extern "C" fn I_Fatal(message: *const c_char) -> ! {
    // SAFETY: the engine passes a NUL-terminated buffer.
    eprintln!("{}", unsafe { CStr::from_ptr(message) }.to_string_lossy());
    exit(1)
}

#[unsafe(no_mangle)]
extern "C" fn W_Fetch(src: *const u8, dst: *mut u8, len: u16) {
    locate(src);
    locate(src.wrapping_add(usize::from(len).saturating_sub(1)));
    // SAFETY: the source is inside the WAD, the destination is the engine's own buffer.
    unsafe { ptr::copy_nonoverlapping(src, dst, len.into()) };
}

#[unsafe(no_mangle)]
extern "C" fn DMX_PlaySound(_sound: *const u8, _volume: u8) {}

#[unsafe(no_mangle)]
extern "C" fn DMX_PlaySong(_song: *const u8, _looping: c_int) {}

#[unsafe(no_mangle)]
extern "C" fn I_FinishUpdate() {}

#[unsafe(no_mangle)]
extern "C" fn I_StartWipe() {}

#[unsafe(no_mangle)]
extern "C" fn I_FinishWipe() {}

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

#[unsafe(no_mangle)]
extern "C" fn I_SetPalette(palette: *const u8) {
    record(Call::Palette, &[locate(palette)]);
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnWall(d: *const DrawColumnVars) {
    record(Call::ColumnWall, &textured(d));
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnSprite(d: *const DrawColumnVars) {
    record(Call::ColumnSprite, &textured(d));
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawFuzzColumn(d: *const DrawColumnVars) {
    record(Call::FuzzColumn, &column(d));
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnFlat(color: u8, d: *const DrawColumnVars) {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*d };
    let args = [color.into(), d.x.into(), d.yl.into(), d.yh.into()];
    record(Call::ColumnFlat, &args);
}

#[unsafe(no_mangle)]
extern "C" fn V_ClearViewWindow() {
    record(Call::ClearViewWindow, &[]);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchScaled(x: i16, y: i16, patch: *const u8) {
    record(Call::PatchScaled, &[x.into(), y.into(), locate(patch)]);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchNotScaled(x: i16, y: i16, patch: *const u8) {
    record(Call::PatchNotScaled, &[x.into(), y.into(), locate(patch)]);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawBackground(tile: *const u8) {
    record(Call::Background, &[locate(tile)]);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRaw(offset: u32, pixels: *const u8, length: u32) {
    record(Call::Raw, &[offset as i32, locate(pixels), length as i32]);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRawRect(pixels: *const u8, x: i16, y: i16, w: i16, h: i16) {
    let args = [locate(pixels), x.into(), y.into(), w.into(), h.into()];
    record(Call::RawRect, &args);
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawLine(x0: i16, y0: i16, x1: i16, y1: i16, color: u8) {
    let args = [x0.into(), y0.into(), x1.into(), y1.into(), color.into()];
    record(Call::Line, &args);
}
