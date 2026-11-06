#![no_std]

pub mod controls;
pub mod draw;
pub mod engine;
pub mod nor;
pub mod screen;
pub mod spi2;
pub mod wads;

/// The engine's build options that take a number, as build.rs passes them.
pub mod config {
    include!(concat!(env!("OUT_DIR"), "/config.rs"));

    /// The status bar's rows at the bottom of the screen.
    pub const ST_HEIGHT: usize = if SCREEN_HEIGHT > 200 {
        (32 * SCREEN_HEIGHT + 100) / 200
    } else {
        32
    };
}
