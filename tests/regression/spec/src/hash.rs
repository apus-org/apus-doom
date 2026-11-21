//! Hash of the engine's drawing calls.

/// Marks an offset into the map WAD; other offsets are into the graphics WAD.
pub const MAPS: u32 = 1 << 31;

/// The hash before the first call.
pub const START: u32 = 0x811c_9dc5;

/// The platform functions that draw, and `I_SetPalette`.
#[derive(Clone, Copy)]
pub enum Call {
    ColumnWall,
    ColumnSprite,
    FuzzColumn,
    ColumnFlat,
    ClearViewWindow,
    PatchScaled,
    PatchNotScaled,
    Background,
    Raw,
    RawRect,
    Line,
    Palette,
}

/// `hash` with a call added: FNV-1a over 32-bit words, pointers as WAD offsets.
pub fn add(hash: u32, call: Call, args: &[i32]) -> u32 {
    args.iter()
        .fold(word(hash, call as u32), |hash, &arg| word(hash, arg as u32))
}

fn word(hash: u32, word: u32) -> u32 {
    (hash ^ word).wrapping_mul(0x0100_0193)
}
