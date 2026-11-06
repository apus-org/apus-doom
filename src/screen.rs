//! The engine's two layers on the panel: the screen 1:1 at the top, the 3D view stretched over
//! the screen above the status bar.

use core::iter;
use core::ops::Range;

use apus::bsp::display::{ApusDisplay, DISPLAY_WIDTH};
use embedded_graphics_core::pixelcolor::{Rgb565, RgbColor};

use crate::config::{
    SCREEN_HEIGHT, SCREEN_WIDTH, ST_HEIGHT, VIEW_WINDOW_HEIGHT, VIEW_WINDOW_WIDTH,
};

const _: () = assert!(SCREEN_WIDTH <= DISPLAY_WIDTH as usize);

/// Where each view column and row starts on the panel, and where the last one ends.
const VIEW_X: [u16; VIEW_WINDOW_WIDTH + 1] = stretch(SCREEN_WIDTH);
const VIEW_Y: [u16; VIEW_WINDOW_HEIGHT + 1] = stretch(SCREEN_HEIGHT - ST_HEIGHT);

const fn stretch<const N: usize>(span: usize) -> [u16; N] {
    let mut at = [0; N];
    let mut i = 0;
    while i < N {
        at[i] = (i * span / (N - 1)) as u16;
        i += 1;
    }
    at
}

fn span(at: &[u16], i: usize) -> usize {
    usize::from(at[i + 1] - at[i])
}

#[derive(Clone, Copy)]
pub enum Layer {
    Screen,
    View,
}

impl Layer {
    fn size(self) -> (usize, usize) {
        match self {
            Self::Screen => (SCREEN_WIDTH, SCREEN_HEIGHT),
            Self::View => (VIEW_WINDOW_WIDTH, VIEW_WINDOW_HEIGHT),
        }
    }

    /// The part of the `width` × `height` rectangle at `x`, `y` that is on the layer.
    fn clip(
        self,
        x: i32,
        y: i32,
        width: usize,
        height: usize,
    ) -> Option<(Range<usize>, Range<usize>)> {
        let (right, bottom) = self.size();
        let cut = |at: i32, len: usize, end: usize| {
            let start = at.max(0) as usize;
            let stop = (i64::from(at) + len as i64).clamp(0, end as i64) as usize;
            (start < stop).then_some(start..stop)
        };
        Some((cut(x, width, right)?, cut(y, height, bottom)?))
    }

    /// The panel window that shows `columns` × `rows` of the layer.
    fn window(self, columns: &Range<usize>, rows: &Range<usize>) -> (u16, u16, u16, u16) {
        match self {
            Self::Screen => (
                columns.start as u16,
                rows.start as u16,
                columns.end as u16 - 1,
                rows.end as u16 - 1,
            ),
            Self::View => (
                VIEW_X[columns.start],
                VIEW_Y[rows.start],
                VIEW_X[columns.end] - 1,
                VIEW_Y[rows.end] - 1,
            ),
        }
    }
}

pub struct Screen {
    display: ApusDisplay,
    colors: [Rgb565; 256],
}

impl Screen {
    pub fn new(display: ApusDisplay) -> Self {
        Self {
            display,
            colors: [Rgb565::BLACK; 256],
        }
    }

    /// Sets the palette from color `first` on, from RGB triples.
    pub fn set_colors(&mut self, first: usize, rgb: &[u8]) {
        let (triples, _) = rgb.as_chunks::<3>();
        for (color, &[r, g, b]) in self.colors[first..].iter_mut().zip(triples) {
            *color = Rgb565::new(r >> 3, g >> 2, b >> 3);
        }
    }

    /// Draws `pixels`, rows `width` long, with the top left one at `x`, `y`.
    pub fn draw(&mut self, layer: Layer, x: i32, y: i32, width: usize, pixels: &[u8]) {
        if width == 0 {
            return;
        }
        let Some((columns, rows)) = layer.clip(x, y, width, pixels.len() / width) else {
            return;
        };
        let (sx, sy, ex, ey) = layer.window(&columns, &rows);
        let colors = &self.colors;
        let color = move |column: usize, row: usize| {
            colors[usize::from(
                pixels[(row as i32 - y) as usize * width + (column as i32 - x) as usize],
            )]
        };
        let Ok(()) = match layer {
            Layer::Screen => self.display.set_pixels(
                sx,
                sy,
                ex,
                ey,
                rows.flat_map(|row| columns.clone().map(move |column| color(column, row))),
            ),
            Layer::View => self.display.set_pixels(
                sx,
                sy,
                ex,
                ey,
                rows.flat_map(|row| iter::repeat_n(row, span(&VIEW_Y, row)))
                    .flat_map(|row| {
                        columns.clone().flat_map(move |column| {
                            iter::repeat_n(color(column, row), span(&VIEW_X, column))
                        })
                    }),
            ),
        };
    }

    /// Fills the `width` × `height` rectangle at `x`, `y` with palette index `index`.
    pub fn fill(&mut self, layer: Layer, x: i32, y: i32, width: usize, height: usize, index: u8) {
        let Some((columns, rows)) = layer.clip(x, y, width, height) else {
            return;
        };
        let (sx, sy, ex, ey) = layer.window(&columns, &rows);
        let area = usize::from(ex - sx + 1) * usize::from(ey - sy + 1);
        let Ok(()) = self.display.set_pixels(
            sx,
            sy,
            ex,
            ey,
            iter::repeat_n(self.colors[usize::from(index)], area),
        );
    }
}
