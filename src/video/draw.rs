//! The engine's drawing: columns of the 3D view, pictures and automap lines.

#![allow(unsafe_code, non_snake_case, non_upper_case_globals)]

use core::ops::Range;

use static_cell::ConstStaticCell;

use crate::config::{
    SCREEN_HEIGHT, SCREEN_WIDTH, SPRITE_SHIFT, TEXTURE_SHIFT, VIEW_WINDOW_HEIGHT, VIEW_WINDOW_WIDTH,
};
use crate::engine::{self, Platform};
use crate::storage::wads::Wads;

const COLEXTRABITS: u32 = 7;
const COLBITS: usize = 9;
const FRACBITS: u32 = 16;

#[repr(C)]
pub struct DrawColumnVars {
    pub(crate) x: i16,
    pub(crate) yl: i16,
    pub(crate) yh: i16,
    pub(crate) fracstep: u16,
    pub(crate) texturemid: i32,
    pub(crate) source: *const u8,
    pub(crate) colormap: *const u8,
}

unsafe extern "C" {
    static CENTER_Y: i16;
    static fullcolormap: *const u8;
}

/// Drawing state kept between calls.
pub(crate) struct State {
    colormap: Colormap,
    fuzz: usize,
}

static COLORMAP: ConstStaticCell<[u8; 256]> = ConstStaticCell::new([0; 256]);

impl State {
    /// # Panics
    ///
    /// On a second call.
    pub fn new() -> Self {
        Self {
            colormap: Colormap {
                at: 0,
                filled: 0,
                data: COLORMAP.take(),
            },
            fuzz: 0,
        }
    }
}

/// One light level of COLORMAP, fetched 32 entries at a time as columns need them.
struct Colormap {
    at: usize,
    filled: u8,
    data: &'static mut [u8; 256],
}

impl Colormap {
    fn select(&mut self, at: usize) {
        if self.at != at {
            self.at = at;
            self.filled = 0;
        }
    }

    #[inline]
    fn get(&mut self, wads: &mut Wads, index: u8) -> u8 {
        let chunk = index >> 5;
        if self.filled & (1 << chunk) == 0 {
            let start = usize::from(chunk) * 32;
            wads.fetch(self.at + start, &mut self.data[start..start + 32]);
            self.filled |= 1 << chunk;
        }
        self.data[usize::from(index)]
    }
}

type Texels = [u8; 128];

/// Fetches the texels from the first to the last sample of a column, indexed like the column.
fn texels(
    wads: &mut Wads,
    tex: &mut Texels,
    source: usize,
    first: u16,
    step: u16,
    count: usize,
    shift: usize,
) -> Range<usize> {
    let bits = COLBITS + shift;
    let last = u32::from(first) + (count as u32 - 1) * u32::from(step);
    let (lo, hi) = match u16::try_from(last) {
        Ok(last) => (usize::from(first) >> bits, usize::from(last) >> bits),
        Err(_) => (0, usize::from(u16::MAX) >> bits),
    };
    wads.fetch(source + lo, &mut tex[lo..=hi]);
    lo..hi + 1
}

fn texel(tex: &Texels, frac: u16, shift: usize) -> u8 {
    tex[usize::from(frac) >> (COLBITS + shift)]
}

fn first_frac(d: &DrawColumnVars) -> u16 {
    // SAFETY: the engine sets CENTER_Y up before it draws.
    let center = unsafe { CENTER_Y };
    ((d.texturemid >> COLEXTRABITS) + (i32::from(d.yl) - i32::from(center)) * i32::from(d.fracstep))
        as u16
}

fn rows(d: &DrawColumnVars) -> Option<usize> {
    let count = (i32::from(d.yh) - i32::from(d.yl) + 1).min(VIEW_WINDOW_HEIGHT as i32);
    (count > 0).then_some(count as usize)
}

fn draw_column(p: &mut Platform, d: &DrawColumnVars, shift: usize) {
    let Some(count) = rows(d) else {
        return;
    };
    let mut frac = first_frac(d);
    let mut tex = [0; 128];
    let range = texels(
        &mut p.wads,
        &mut tex,
        d.source.addr(),
        frac,
        d.fracstep,
        count,
        shift,
    );
    let map = &mut p.draw.colormap;
    map.select(d.colormap.addr());
    let mut column = [0; VIEW_WINDOW_HEIGHT];
    if range.len() <= count {
        for t in &mut tex[range] {
            *t = map.get(&mut p.wads, *t);
        }
        for pixel in &mut column[..count] {
            *pixel = texel(&tex, frac, shift);
            frac = frac.wrapping_add(d.fracstep);
        }
    } else {
        for pixel in &mut column[..count] {
            *pixel = map.get(&mut p.wads, texel(&tex, frac, shift));
            frac = frac.wrapping_add(d.fracstep);
        }
    }
    p.screen
        .draw_view(d.x.into(), d.yl.into(), &column[..count]);
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnWall(dcvars: *const DrawColumnVars) {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*dcvars };
    engine::with(|p| draw_column(p, d, TEXTURE_SHIFT));
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnSprite(dcvars: *const DrawColumnVars) {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*dcvars };
    engine::with(|p| draw_column(p, d, SPRITE_SHIFT));
}

#[unsafe(no_mangle)]
extern "C" fn R_DrawColumnFlat(color: u8, dcvars: *const DrawColumnVars) {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*dcvars };
    if let Some(count) = rows(d) {
        engine::with(|p| p.screen.fill_view(d.x.into(), d.yl.into(), 1, count, color));
    }
}

/// The light level of COLORMAP that shades fuzz columns.
const FUZZ_LIGHT: usize = 6;

/// Rows of a fuzz column drawn shaded (1) and left alone (-1).
const FUZZ: [i8; 50] = [
    1, -1, 1, -1, 1, 1, -1, 1, 1, -1, 1, 1, 1, -1, 1, 1, 1, -1, -1, -1, -1, 1, -1, -1, 1, 1, 1, 1,
    -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, -1, -1, -1, 1, 1, 1, 1, -1, 1, 1, -1, 1,
];

#[unsafe(no_mangle)]
extern "C" fn R_DrawFuzzColumn(dcvars: *const DrawColumnVars) {
    // SAFETY: the engine passes its own column.
    let d = unsafe { &*dcvars };
    let yl = i32::from(d.yl).max(1);
    let yh = i32::from(d.yh).min(VIEW_WINDOW_HEIGHT as i32 - 2);
    if yh < yl {
        return;
    }
    // SAFETY: the engine sets fullcolormap up before it draws.
    let shade = unsafe { fullcolormap }.addr() + FUZZ_LIGHT * 256;
    engine::with(|p| {
        let first =
            first_frac(d).wrapping_add(((yl - i32::from(d.yl)) * i32::from(d.fracstep)) as u16);
        let mut tex = [0; 128];
        texels(
            &mut p.wads,
            &mut tex,
            d.source.addr(),
            first,
            d.fracstep,
            (yh - yl + 1) as usize,
            SPRITE_SHIFT,
        );
        p.draw.colormap.select(shade);
        let mut frac = first;
        let mut run = [0; VIEW_WINDOW_HEIGHT];
        let (mut start, mut len) = (yl, 0);
        for y in yl..=yh {
            if FUZZ[p.draw.fuzz] > 0 {
                if len == 0 {
                    start = y;
                }
                run[len] = p
                    .draw
                    .colormap
                    .get(&mut p.wads, texel(&tex, frac, SPRITE_SHIFT));
                len += 1;
            } else if len > 0 {
                p.screen.draw_view(d.x.into(), start, &run[..len]);
                len = 0;
            }
            frac = frac.wrapping_add(d.fracstep);
            p.draw.fuzz = (p.draw.fuzz + 1) % FUZZ.len();
        }
        if len > 0 {
            p.screen.draw_view(d.x.into(), start, &run[..len]);
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn V_ClearViewWindow() {
    engine::with(|p| {
        p.screen
            .fill_view(0, 0, VIEW_WINDOW_WIDTH, VIEW_WINDOW_HEIGHT, 0)
    });
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawLine(x0: i16, y0: i16, x1: i16, y1: i16, color: u8) {
    let (mut x, mut y) = (i32::from(x0), i32::from(y0));
    let (x1, y1) = (i32::from(x1), i32::from(y1));
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
    let mut err = dx + dy;
    engine::with(|p| {
        loop {
            p.screen.fill_view(x, y, 1, 1, color);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    });
}

struct Patch {
    at: usize,
    width: i16,
    height: i16,
    left: i16,
    top: i16,
}

impl Patch {
    fn new(wads: &mut Wads, at: usize) -> Self {
        let mut raw = [0; 8];
        wads.fetch(at, &mut raw);
        let field = |i: usize| i16::from_le_bytes([raw[i], raw[i + 1]]);
        Self {
            at,
            width: field(0),
            height: field(2),
            left: field(4),
            top: field(6),
        }
    }

    /// The first post of column `column`.
    fn column(&self, wads: &mut Wads, column: usize) -> usize {
        let mut offset = [0; 2];
        wads.fetch(self.at + 8 + 4 * column, &mut offset);
        self.at + usize::from(u16::from_le_bytes(offset))
    }
}

/// A post's top row and length, or `None` at the column's end.
fn post(wads: &mut Wads, at: usize) -> Option<(i32, usize)> {
    let mut head = [0; 2];
    wads.fetch(at, &mut head);
    (head[0] != 0xff).then_some((head[0].into(), head[1].into()))
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchNotScaled(x: i16, y: i16, patch: *const u8) {
    engine::with(|p| {
        let patch = Patch::new(&mut p.wads, patch.addr());
        let x = i32::from(x) - i32::from(patch.left);
        let y = i32::from(y) - i32::from(patch.top);
        let mut pixels = [0; 256];
        for column in 0..patch.width.max(0) as usize {
            let mut at = patch.column(&mut p.wads, column);
            while let Some((top, len)) = post(&mut p.wads, at) {
                p.wads.fetch(at + 3, &mut pixels[..len]);
                p.screen
                    .draw_screen(x + column as i32, y + top, 1, &pixels[..len]);
                at += len + 4;
            }
        }
    });
}

const W: i32 = SCREEN_WIDTH as i32;
const H: i32 = SCREEN_HEIGHT as i32;
const VGA_W: i32 = 320;
const VGA_H: i32 = 200;
const DX: i32 = (W << FRACBITS) / VGA_W;
const DXI: u16 = (((VGA_W << FRACBITS) / W) >> 8) as u16;
const DY: i32 = ((H << FRACBITS) + (1 << FRACBITS) - 1) / VGA_H;
const DYI: u16 = (((VGA_H << FRACBITS) / H) >> 8) as u16;

#[unsafe(no_mangle)]
extern "C" fn V_DrawPatchScaled(x: i16, y: i16, patch: *const u8) {
    engine::with(|p| {
        let patch = Patch::new(&mut p.wads, patch.addr());
        let x = i32::from(x) - i32::from(patch.left);
        let y = i32::from(y) - i32::from(patch.top);
        let left = (x * DX) >> FRACBITS;
        let right = ((x + i32::from(patch.width)) * DX) >> FRACBITS;
        let bottom = ((y + i32::from(patch.height)) * DY) >> FRACBITS;

        let mut column = [0; SCREEN_HEIGHT];
        let mut pixels = [0; 256];
        let mut frac: u16 = 0;
        for dc_x in left..right {
            let source = frac;
            frac = frac.wrapping_add(DXI);
            if dc_x < 0 {
                continue;
            }
            if dc_x >= W {
                break;
            }
            let mut at = patch.column(&mut p.wads, usize::from(source >> 8));
            while let Some((top, len)) = post(&mut p.wads, at) {
                let yl = ((y + top) * DY) >> FRACBITS;
                if yl >= H || yl > bottom {
                    break;
                }
                let yh = ((y + top + len as i32) * DY) >> FRACBITS;
                let count = (yh - yl).clamp(0, H) as usize;
                let reach = ((count.saturating_sub(1) * usize::from(DYI)) >> 8) + 1;
                let source = &mut pixels[..len.max(reach).min(256)];
                p.wads.fetch(at + 3, source);
                let mut step: u16 = 0;
                for pixel in &mut column[..count] {
                    *pixel = source[usize::from(step >> 8)];
                    step = step.wrapping_add(DYI);
                }
                p.screen.draw_screen(dc_x, yl, 1, &column[..count]);
                at += len + 4;
            }
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawBackground(tile: *const u8) {
    engine::with(|p| {
        let mut source = [0; 64];
        let mut row = [0; SCREEN_WIDTH];
        for y in 0..SCREEN_HEIGHT {
            p.wads.fetch(tile.addr() + (y % 64) * 64, &mut source);
            for chunk in row.chunks_mut(64) {
                chunk.copy_from_slice(&source[..chunk.len()]);
            }
            p.screen.draw_screen(0, y as i32, SCREEN_WIDTH, &row);
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRaw(offset: u32, pixels: *const u8, length: u32) {
    engine::with(|p| {
        let mut row = [0; SCREEN_WIDTH];
        let (mut at, end) = (offset as usize, (offset + length) as usize);
        let mut source = pixels.addr();
        while at < end {
            let x = at % SCREEN_WIDTH;
            let n = (SCREEN_WIDTH - x).min(end - at);
            p.wads.fetch(source, &mut row[..n]);
            p.screen
                .draw_screen(x as i32, (at / SCREEN_WIDTH) as i32, n, &row[..n]);
            source += n;
            at += n;
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn V_DrawRawRect(pixels: *const u8, x: i16, y: i16, w: i16, h: i16) {
    engine::with(|p| {
        let mut row = [0; SCREEN_WIDTH];
        let w = (w.max(0) as usize).min(SCREEN_WIDTH);
        for dy in 0..h.max(0) as usize {
            p.wads
                .fetch(pixels.addr() + dy * SCREEN_WIDTH, &mut row[..w]);
            p.screen
                .draw_screen(x.into(), i32::from(y) + dy as i32, w, &row[..w]);
        }
    });
}
