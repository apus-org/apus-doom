//! The engine's two layers on the panel: the screen 1:1 at the top, the 3D view stretched over
//! the screen above the status bar.

use core::ops::Range;

use apus::bsp::display::data_bus::DataBus;
use apus::bsp::display::{ApusDisplay, DISPLAY_WIDTH};
use apus::hal::gpio::gpiof::PF10;
use apus::hal::gpio::{Output, PushPull};
use mipidsi::interface::Interface;
use static_cell::ConstStaticCell;

use crate::config::{
    SCREEN_HEIGHT, SCREEN_WIDTH, ST_HEIGHT, VIEW_WINDOW_HEIGHT, VIEW_WINDOW_WIDTH,
};

const _: () = assert!(SCREEN_WIDTH <= DISPLAY_WIDTH as usize);

const CASET: u8 = 0x2a;
const RASET: u8 = 0x2b;
const RAMWR: u8 = 0x2c;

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

fn span(at: &[u16], i: usize) -> u32 {
    u32::from(at[i + 1] - at[i])
}

/// RGB565 per palette index, as the panel takes it.
type Colors = [[u8; 2]; 256];

static COLORS: ConstStaticCell<Colors> = ConstStaticCell::new([[0; 2]; 256]);

#[derive(Clone, Copy)]
enum Layer {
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
            let stop = at.saturating_add(len as i32).clamp(0, end as i32) as usize;
            (start < stop).then_some(start..stop)
        };
        Some((cut(x, width, right)?, cut(y, height, bottom)?))
    }

    /// The panel window that shows `columns` × `rows` of the layer, ends included.
    fn window(self, columns: &Range<usize>, rows: &Range<usize>) -> [u16; 4] {
        match self {
            Self::Screen => [
                columns.start as u16,
                rows.start as u16,
                columns.end as u16 - 1,
                rows.end as u16 - 1,
            ],
            Self::View => [
                VIEW_X[columns.start],
                VIEW_Y[rows.start],
                VIEW_X[columns.end] - 1,
                VIEW_Y[rows.end] - 1,
            ],
        }
    }
}

pub struct Screen {
    bus: DataBus,
    _reset: Option<PF10<Output<PushPull>>>,
    colors: &'static mut Colors,
}

impl Screen {
    /// Takes the display over from its driver, which has set it up.
    ///
    /// # Panics
    ///
    /// On a second call.
    pub fn new(display: ApusDisplay) -> Self {
        let (bus, _, reset) = display.release();
        Self {
            bus,
            _reset: reset,
            colors: COLORS.take(),
        }
    }

    /// Sets the palette from color `first` on, from RGB triples.
    pub fn set_colors(&mut self, first: usize, rgb: &[u8]) {
        let (triples, _) = rgb.as_chunks::<3>();
        for (color, &[r, g, b]) in self.colors[first..].iter_mut().zip(triples) {
            *color = (u16::from(r >> 3) << 11 | u16::from(g >> 2) << 5 | u16::from(b >> 3))
                .to_be_bytes();
        }
    }

    /// Draws `pixels` on the screen, rows `width` long, with the top left one at `x`, `y`.
    pub fn draw_screen(&mut self, x: i32, y: i32, width: usize, pixels: &[u8]) {
        if width == 0 {
            return;
        }
        let Some((columns, rows)) = Layer::Screen.clip(x, y, width, pixels.len() / width) else {
            return;
        };
        self.start(Layer::Screen.window(&columns, &rows));
        let colors = &*self.colors;
        let first = (rows.start as i32 - y) as usize * width + (columns.start as i32 - x) as usize;
        for start in (first..).step_by(width).take(rows.len()) {
            let line = &pixels[start..start + columns.len()];
            let Ok(()) = self
                .bus
                .send_pixels(line.iter().map(|&index| colors[usize::from(index)]));
        }
    }

    /// Draws `pixels` down view column `x`, the top one at row `y`.
    pub fn draw_view(&mut self, x: i32, y: i32, pixels: &[u8]) {
        let Some((columns, rows)) = Layer::View.clip(x, y, 1, pixels.len()) else {
            return;
        };
        self.start(Layer::View.window(&columns, &rows));
        let wide = span(&VIEW_X, columns.start);
        let first = (rows.start as i32 - y) as usize;
        let mut top = rows.start;
        for run in pixels[first..first + rows.len()].chunk_by(|a, b| a == b) {
            let bottom = top + run.len();
            let tall = u32::from(VIEW_Y[bottom] - VIEW_Y[top]);
            let Ok(()) = self
                .bus
                .send_repeated_pixel(self.colors[usize::from(run[0])], wide * tall);
            top = bottom;
        }
    }

    /// Fills the `width` × `height` rectangle at `x`, `y` of the view with palette index `index`.
    pub fn fill_view(&mut self, x: i32, y: i32, width: usize, height: usize, index: u8) {
        let Some((columns, rows)) = Layer::View.clip(x, y, width, height) else {
            return;
        };
        self.fill(
            Layer::View.window(&columns, &rows),
            self.colors[usize::from(index)],
        );
    }

    /// Fills the panel window `[sx, sy, ex, ey]` with RGB565 `color`.
    pub fn fill_panel(&mut self, window: [u16; 4], color: u16) {
        self.fill(window, color.to_be_bytes());
    }

    fn fill(&mut self, [sx, sy, ex, ey]: [u16; 4], color: [u8; 2]) {
        self.start([sx, sy, ex, ey]);
        let area = u32::from(ex - sx + 1) * u32::from(ey - sy + 1);
        let Ok(()) = self.bus.send_repeated_pixel(color, area);
    }

    /// Starts a write to the window `[sx, sy, ex, ey]`; pixels follow row by row.
    fn start(&mut self, [sx, sy, ex, ey]: [u16; 4]) {
        let [sx, sy, ex, ey] = [
            sx.to_be_bytes(),
            sy.to_be_bytes(),
            ex.to_be_bytes(),
            ey.to_be_bytes(),
        ];
        let Ok(()) = self.bus.send_command(CASET, &[sx[0], sx[1], ex[0], ex[1]]);
        let Ok(()) = self.bus.send_command(RASET, &[sy[0], sy[1], ey[0], ey[1]]);
        let Ok(()) = self.bus.send_command(RAMWR, &[]);
    }
}
