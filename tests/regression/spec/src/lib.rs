//! What an apus-doom regression run does and what it is compared by: the demo it plays and the
//! hash of the drawing calls.

#![no_std]

use core::ffi::CStr;

pub mod hash;

/// The demo the regression run plays to its end.
pub const DEMO: &CStr = c"demo3";
