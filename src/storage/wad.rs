//! The WAD in the NOR flash, read through a two-way line cache.

use crc::{CRC_32_ISO_HDLC, Crc};
use static_cell::ConstStaticCell;

use crate::storage::nor::Nor;

const MAGIC: &[u8; 4] = b"WADS";
const VERSION: u32 = 2;
const HEADER: usize = 20;
const CRC: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

/// Where the engine sees the NOR.
pub const BASE: usize = 0x6000_0000;

const LINE: usize = 8;
const SETS: usize = 8;
const WAYS: usize = 2;
/// Longer reads go to the NOR directly, leaving the cache alone.
const BYPASS: usize = LINE;

#[derive(Clone, Copy, defmt::Format)]
pub enum Error {
    /// No image in the NOR.
    Missing,
    /// The image's WAD does not match its CRC.
    Damaged,
}

struct Line {
    /// Line number + 1, 0 for none.
    tag: u32,
    data: [u8; LINE],
}

impl Line {
    const EMPTY: Self = Self {
        tag: 0,
        data: [0; LINE],
    };
}

static CACHE: ConstStaticCell<[[Line; WAYS]; SETS]> =
    ConstStaticCell::new([const { [Line::EMPTY; WAYS] }; SETS]);

pub struct Wad {
    nor: Nor,
    start: usize,
    end: usize,
    lines: &'static mut [[Line; WAYS]; SETS],
    /// Per set, the way to fill next: the one used longer ago.
    older: u8,
}

impl Wad {
    /// Finds the image and checks the WAD against its CRC.
    ///
    /// # Panics
    ///
    /// On a second call.
    pub fn open(mut nor: Nor) -> Result<Self, Error> {
        let mut header = [0; HEADER];
        read(&mut nor, 0, &mut header);
        let word = |i: usize| {
            u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]) as usize
        };
        if &header[..4] != MAGIC || word(4) != VERSION as usize {
            return Err(Error::Missing);
        }
        let (offset, len, crc) = (word(8), word(12), word(16));
        if !offset.is_multiple_of(4) || checksum(&mut nor, offset, len) != crc as u32 {
            return Err(Error::Damaged);
        }
        Ok(Self {
            nor,
            start: BASE + offset,
            end: offset + len,
            lines: CACHE.take(),
            older: 0,
        })
    }

    /// The engine's address of the WAD.
    pub fn address(&self) -> usize {
        self.start
    }

    /// Fills `buf` from the engine's address `at`.
    ///
    /// # Panics
    ///
    /// If the range is not inside the image.
    #[cfg_attr(feature = "stats", track_caller)]
    pub fn fetch(&mut self, at: usize, buf: &mut [u8]) {
        let offset = at.wrapping_sub(BASE);
        if offset > self.end || buf.len() > self.end - offset {
            outside(at, buf.len());
        }
        if buf.len() > BYPASS {
            #[cfg(feature = "stats")]
            stats::add(core::panic::Location::caller(), 1, buf.len());
            read(&mut self.nor, offset, buf);
            return;
        }
        #[cfg(feature = "stats")]
        let mut fills: u32 = 0;
        let mut offset = offset;
        let mut rest = buf;
        while !rest.is_empty() {
            let within = offset % LINE;
            let n = (LINE - within).min(rest.len());
            let (head, tail) = rest.split_at_mut(n);
            #[cfg(feature = "stats")]
            if self.way(offset / LINE).is_none() {
                fills += 1;
            }
            let src = &self.line(offset / LINE)[within..within + n];
            match head {
                [a] => *a = src[0],
                [a, b] => (*a, *b) = (src[0], src[1]),
                _ => head.copy_from_slice(src),
            }
            rest = tail;
            offset += n;
        }
        #[cfg(feature = "stats")]
        stats::add(
            core::panic::Location::caller(),
            fills,
            fills as usize * LINE,
        );
    }

    /// The way that holds line `number`, if one does.
    #[inline]
    fn way(&self, number: usize) -> Option<usize> {
        let tag = number as u32 + 1;
        self.lines[number % SETS]
            .iter()
            .position(|line| line.tag == tag)
    }

    fn line(&mut self, number: usize) -> &[u8; LINE] {
        let set = number % SETS;
        let way = match self.way(number) {
            Some(way) => way,
            None => self.fill(number),
        };
        if way == 0 {
            self.older |= 1 << set;
        } else {
            self.older &= !(1 << set);
        }
        &self.lines[set][way].data
    }

    /// Reads line `number` into the way of its set used longer ago; returns that way.
    #[inline(never)]
    fn fill(&mut self, number: usize) -> usize {
        let set = number % SETS;
        let way = usize::from(self.older >> set & 1);
        let line = &mut self.lines[set][way];
        let first = number * LINE;
        let len = (self.end - first).min(LINE);
        read(&mut self.nor, first, &mut line.data[..len]);
        line.tag = number as u32 + 1;
        way
    }
}

#[cold]
#[inline(never)]
fn outside(at: usize, len: usize) -> ! {
    defmt::panic!("W_Fetch of {=usize} bytes at {=usize:#x}", len, at);
}

fn read(nor: &mut Nor, offset: usize, buf: &mut [u8]) {
    if nor.read(offset as u32, buf).is_err() {
        defmt::panic!(
            "NOR read of {=usize} bytes at {=usize:#x}",
            buf.len(),
            offset
        );
    }
}

fn checksum(nor: &mut Nor, offset: usize, len: usize) -> u32 {
    let mut digest = CRC.digest();
    let mut buf = [0; 256];
    for at in (offset..offset + len).step_by(buf.len()) {
        let chunk = &mut buf[..(offset + len - at).min(256)];
        read(nor, at, chunk);
        digest.update(chunk);
    }
    digest.finalize()
}

/// NOR reads by the call site of [`Wad::fetch`], for the bench.
#[cfg(feature = "stats")]
pub mod stats {
    use core::cell::RefCell;
    use core::panic::Location;

    use cortex_m::interrupt::{self, Mutex};

    /// The read command and the address before the data of each read.
    const COMMAND: u32 = 4;
    const SITES: usize = 16;

    /// The reads that one call site caused.
    #[derive(Clone, Copy)]
    pub struct Site {
        pub location: Option<&'static Location<'static>>,
        pub calls: u32,
        pub reads: u32,
        /// Bytes on the SPI bus, the read commands included.
        pub bytes: u32,
    }

    const NONE: Site = Site {
        location: None,
        calls: 0,
        reads: 0,
        bytes: 0,
    };

    static SITES_SEEN: Mutex<RefCell<[Site; SITES]>> = Mutex::new(RefCell::new([NONE; SITES]));

    /// Counts a call from `location` that caused `reads` reads of `data` bytes in all.
    pub(super) fn add(location: &'static Location<'static>, reads: u32, data: usize) {
        interrupt::free(|cs| {
            let mut sites = SITES_SEEN.borrow(cs).borrow_mut();
            let slot = sites
                .iter()
                .position(|s| s.location.is_none_or(|l| core::ptr::eq(l, location)));
            let Some(slot) = slot else {
                return;
            };
            let site = &mut sites[slot];
            site.location = Some(location);
            site.calls += 1;
            site.reads += reads;
            site.bytes += data as u32 + reads * COMMAND;
        });
    }

    /// Hands every call site seen to `each`.
    pub fn report(mut each: impl FnMut(&Site)) {
        interrupt::free(|cs| {
            for site in SITES_SEEN
                .borrow(cs)
                .borrow()
                .iter()
                .take_while(|s| s.location.is_some())
            {
                each(site);
            }
        });
    }
}
