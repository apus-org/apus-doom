//! The two WADs in the NOR flash, read through a line cache.

use crc::{CRC_32_ISO_HDLC, Crc};
use static_cell::ConstStaticCell;

use crate::storage::nor::Nor;

const MAGIC: &[u8; 4] = b"WADS";
const VERSION: u32 = 1;
const HEADER: usize = 32;
const CRC: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

/// Where the engine sees the NOR.
pub const BASE: usize = 0x6000_0000;

const LINE: usize = 32;
const WAYS: usize = 4;
const SETS: usize = 4;
/// Longer reads go to the NOR directly, leaving the cache alone.
const BYPASS: usize = WAYS * LINE;

#[derive(Clone, Copy, defmt::Format)]
pub enum Error {
    /// No image in the NOR.
    Missing,
    /// The image's WADs do not match their CRCs.
    Damaged,
}

struct Set {
    /// Line number + 1 per way, 0 for none.
    tags: [u32; WAYS],
    /// When each way was last used, 0 for never.
    used: [u32; WAYS],
    data: [[u8; LINE]; WAYS],
}

impl Set {
    const EMPTY: Self = Self {
        tags: [0; WAYS],
        used: [0; WAYS],
        data: [[0; LINE]; WAYS],
    };
}

static CACHE: ConstStaticCell<[Set; SETS]> = ConstStaticCell::new([Set::EMPTY; SETS]);

pub struct Wads {
    nor: Nor,
    graphics: usize,
    maps: usize,
    end: usize,
    clock: u32,
    sets: &'static mut [Set; SETS],
}

impl Wads {
    /// Finds the image and checks both WADs against their CRCs.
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
        let mut end = 0;
        for at in [8, 20] {
            let (offset, len, crc) = (word(at), word(at + 4), word(at + 8));
            if !offset.is_multiple_of(4) || checksum(&mut nor, offset, len) != crc as u32 {
                return Err(Error::Damaged);
            }
            end = end.max(offset + len);
        }
        Ok(Self {
            nor,
            graphics: BASE + word(8),
            maps: BASE + word(20),
            end,
            clock: 0,
            sets: CACHE.take(),
        })
    }

    /// The engine's addresses of the graphics WAD and the map WAD.
    pub fn addresses(&self) -> (usize, usize) {
        (self.graphics, self.maps)
    }

    /// Fills `buf` from the engine's address `at`.
    ///
    /// # Panics
    ///
    /// If the range is not inside the image.
    pub fn fetch(&mut self, at: usize, buf: &mut [u8]) {
        let offset = at.wrapping_sub(BASE);
        if offset > self.end || buf.len() > self.end - offset {
            outside(at, buf.len());
        }
        if buf.len() > BYPASS {
            read(&mut self.nor, offset, buf);
            return;
        }
        let mut offset = offset;
        let mut rest = buf;
        while !rest.is_empty() {
            let within = offset % LINE;
            let n = (LINE - within).min(rest.len());
            let (head, tail) = rest.split_at_mut(n);
            let src = &self.line(offset / LINE)[within..within + n];
            match head {
                [a] => *a = src[0],
                [a, b] => (*a, *b) = (src[0], src[1]),
                _ => head.copy_from_slice(src),
            }
            rest = tail;
            offset += n;
        }
    }

    fn line(&mut self, number: usize) -> &[u8; LINE] {
        self.clock = self.clock.wrapping_add(1);
        let set = &mut self.sets[number % SETS];
        let tag = number as u32 + 1;
        let way = match set.tags.iter().position(|&t| t == tag) {
            Some(way) => way,
            None => self.fill(number),
        };
        let set = &mut self.sets[number % SETS];
        set.used[way] = self.clock;
        &set.data[way]
    }

    #[inline(never)]
    fn fill(&mut self, number: usize) -> usize {
        let set = &mut self.sets[number % SETS];
        let way = (0..WAYS).min_by_key(|&way| set.used[way]).unwrap_or(0);
        let first = number * LINE;
        let len = (self.end - first).min(LINE);
        read(&mut self.nor, first, &mut set.data[way][..len]);
        set.tags[way] = number as u32 + 1;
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
