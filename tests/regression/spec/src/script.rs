//! Input of the regression run: a new game, then walking, turning, firing and using.

/// Tics in the run.
pub const TICS: u32 = 1320;

/// The first tic of play; timings count from here.
pub const PLAY: u32 = 150;

const A: u8 = 0;
const B: u8 = 1;
const UP: u8 = 4;
const RIGHT: u8 = 7;

/// The keys that go down (`true`) or up at `tic`, as femto-doom numbers them.
pub fn keys(tic: u32) -> impl Iterator<Item = (u8, bool)> {
    let play = tic > PLAY;
    [
        ([50, 70, 90].contains(&tic), (A, true)),
        ([51, 71, 91].contains(&tic), (A, false)),
        (tic == PLAY, (UP, true)),
        (play && tic.is_multiple_of(80), (RIGHT, true)),
        (play && tic % 80 == 12, (RIGHT, false)),
        (play && tic.is_multiple_of(30), (B, true)),
        (play && tic % 30 == 3, (B, false)),
        (play && tic % 400 == 200, (A, true)),
        (play && tic % 400 == 201, (A, false)),
    ]
    .into_iter()
    .filter_map(|(now, key)| now.then_some(key))
}
