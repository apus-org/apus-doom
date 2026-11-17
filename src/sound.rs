//! Doom's PC speaker sounds on the buzzer: TIM3 channel 4 on PC9 counts at the rate of the PC's
//! timer, so Doom's divisors are its periods. Sounds play over the music's drums, the drums over
//! its tones, which go on beneath them. The potentiometer and a sound's volume set the duty cycle, from silent to half, squared
//! so that the tone gets quieter evenly.

#![allow(unsafe_code)]

use core::cell::RefCell;
use core::sync::atomic::{AtomicU8, Ordering};

use apus::bsp::potentiometer::{self, Potentiometer};
use apus::hal::adc::Adc;
use apus::hal::gpio::gpioc::{PC4, PC9};
use apus::hal::gpio::{Floating, Input};
use apus::hal::pac::{self, TIM3};
use apus::hal::pwm::{self, C4, PwmChannels};
use apus::hal::rcc::Rcc;
use apus::hal::time::Hertz;
use cortex_m::interrupt::Mutex;

use crate::packet::Region;
use crate::storage::wads::Wads;

/// Tones per second.
pub const RATE: u32 = 140;
/// The PC's timer clock in Hz.
const PIT: u32 = 1_193_182;
/// Tones of the longest sound.
const LONGEST: usize = 146;
/// Song pairs read ahead.
const QUEUE: usize = 32;
/// The first pair of the song queue in the speaker's memory, after the tones of a sound.
const QUEUE_AT: usize = LONGEST.div_ceil(2);
/// Volume steps above silence.
const LEVELS: u32 = 16;
/// The engine's volume of a sound close by, and of the music.
const LOUDEST: u8 = 120;
/// The knob's travel per volume step, in mV.
const STEP: u16 = potentiometer::MAX_VALUE / LEVELS as u16;

/// A song's drums from this value on: kick, snare, hi-hat or cymbal, other.
const DRUM: u8 = 128;

/// Tones per drum, one per tick.
const CLICKS: [&[u8]; 4] = [&[1, 3], &[70, 95], &[120], &[100]];

/// Doom's divisor of the PC's timer per tone, 0 for silence.
const DIVISORS: [u16; 128] = [
    0, 6818, 6628, 6449, 6279, 6087, 5906, 5736, 5575, 5423, 5279, 5120, 4971, 4830, 4697, 4554,
    4435, 4307, 4186, 4058, 3950, 3836, 3728, 3615, 3519, 3418, 3323, 3224, 3131, 3043, 2960, 2875,
    2794, 2711, 2633, 2560, 2485, 2415, 2348, 2281, 2213, 2153, 2089, 2032, 1975, 1918, 1864, 1810,
    1757, 1709, 1659, 1612, 1565, 1521, 1478, 1435, 1395, 1355, 1316, 1280, 1242, 1207, 1173, 1140,
    1107, 1075, 1045, 1015, 986, 959, 931, 905, 879, 854, 829, 806, 783, 760, 739, 718, 697, 677,
    658, 640, 621, 604, 586, 570, 553, 538, 522, 507, 493, 479, 465, 452, 439, 427, 415, 403, 391,
    380, 369, 359, 348, 339, 329, 319, 310, 302, 293, 285, 276, 269, 261, 253, 246, 239, 232, 226,
    219, 213, 207, 201, 195, 190, 184, 179,
];

static SPEAKER: Mutex<RefCell<Option<Speaker>>> = Mutex::new(RefCell::new(None));
static LEVEL: AtomicU8 = AtomicU8::new(0);

struct Sound {
    count: u8,
    next: u8,
    volume: u8,
}

struct Speaker {
    _channel: PwmChannels<TIM3, C4>,
    sound: Sound,
    /// The tones of the sound, then song pairs of a tone and its ticks, from `first` on.
    memory: Region<256>,
    first: u8,
    queued: u8,
    /// The song's tone and its ticks left.
    note: [u8; 2],
    /// The tones of the drum playing, from the next one on.
    click: &'static [u8],
    tone: u8,
    /// The knob's level times the volume.
    loudness: u16,
}

fn with_speaker<R>(f: impl FnOnce(&mut Speaker) -> R) -> Option<R> {
    cortex_m::interrupt::free(|cs| SPEAKER.borrow(cs).borrow_mut().as_mut().map(f))
}

impl Speaker {
    fn timer(&self) -> &pac::tim3::RegisterBlock {
        // SAFETY: the speaker owns TIM3 through its channel.
        unsafe { &*TIM3::ptr() }
    }

    fn push(&mut self, pairs: &[[u8; 2]]) {
        for &pair in pairs {
            let at = (usize::from(self.first) + usize::from(self.queued)) % QUEUE;
            self.memory.set_pair(QUEUE_AT + at, pair);
            self.queued += 1;
        }
    }

    fn song_tone(&mut self) -> u8 {
        let mut drummed = false;
        while self.note[1] == 0 && self.queued > 0 {
            let pair = self.memory.pair(QUEUE_AT + usize::from(self.first));
            self.first = ((usize::from(self.first) + 1) % QUEUE) as u8;
            self.queued -= 1;
            if pair[0] < DRUM {
                self.note = pair;
            } else if !drummed {
                self.click = CLICKS[usize::from(pair[0] - DRUM) % CLICKS.len()];
                drummed = true;
            }
        }
        if self.note[1] == 0 {
            return 0;
        }
        self.note[1] -= 1;
        self.note[0]
    }

    fn tick(&mut self) {
        let mut song = self.song_tone();
        if let [first, rest @ ..] = self.click {
            song = *first;
            self.click = rest;
        }
        let sound = &mut self.sound;
        let (tone, volume) = if sound.next < sound.count {
            sound.next += 1;
            (self.memory.byte(usize::from(sound.next - 1)), sound.volume)
        } else {
            (song, LOUDEST)
        };
        let loudness = u16::from(LEVEL.load(Ordering::Relaxed)) * u16::from(volume);
        if (tone, loudness) == (self.tone, self.loudness) {
            return;
        }
        let divisor = u32::from(DIVISORS.get(usize::from(tone)).copied().unwrap_or(0));
        let timer = self.timer();
        if divisor != 0 && tone != self.tone {
            // SAFETY: any period is valid.
            timer.arr.write(|w| unsafe { w.bits(divisor - 1) });
        }
        let loudest = LEVELS * u32::from(LOUDEST);
        let duty = divisor * u32::from(loudness) / loudest * u32::from(loudness) / loudest / 2;
        // SAFETY: any compare value is valid.
        timer.ccr4().write(|w| unsafe { w.bits(duty) });
        if tone != self.tone {
            timer.egr.write(|w| w.ug().set_bit());
        }
        (self.tone, self.loudness) = (tone, loudness);
    }
}

/// Takes TIM3, the buzzer's pin and `memory` for sounds and songs; silent until `play`.
pub fn init(tim: TIM3, pin: PC9<Input<Floating>>, memory: Region<256>, rcc: &mut Rcc) {
    let pin = cortex_m::interrupt::free(|cs| pin.into_alternate_af0(cs));
    let clock = rcc.clocks.pclk().0;
    let channel = pwm::tim3(tim, pin, rcc, Hertz(PIT));
    let speaker = Speaker {
        _channel: channel,
        sound: Sound {
            count: 0,
            next: 0,
            volume: 0,
        },
        memory,
        first: 0,
        queued: 0,
        note: [0; 2],
        click: &[],
        tone: 0,
        loudness: 0,
    };
    let timer = speaker.timer();
    let prescaler = (clock + PIT / 2) / PIT - 1;
    timer.psc.write(|w| w.psc().bits(prescaler as u16));
    timer.ccr4().reset();
    timer
        .ccer
        .modify(|_, w| w.cc4p().set_bit().cc4e().set_bit());
    timer.egr.write(|w| w.ug().set_bit());
    cortex_m::interrupt::free(|cs| SPEAKER.borrow(cs).replace(Some(speaker)));
}

/// Starts the PC speaker lump at `at` in the WADs at `volume` (up to 120), in place of the sound
/// playing.
pub fn play(wads: &mut Wads, at: usize, volume: u8) {
    let mut header = [0; 4];
    wads.fetch(at, &mut header);
    let count = usize::from(u16::from_le_bytes([header[2], header[3]])).min(LONGEST);
    let mut tones = [0; LONGEST];
    wads.fetch(at + header.len(), &mut tones[..count]);
    let sound = Sound {
        count: count as u8,
        next: 0,
        volume: volume.min(LOUDEST),
    };
    with_speaker(|speaker| {
        speaker.memory.set_pairs(0, &tones[..count]);
        speaker.sound = sound;
    });
}

/// The song playing, read ahead into the speaker's queue.
#[derive(Default)]
pub struct Music {
    /// Where its pairs start.
    at: usize,
    count: u16,
    next: u16,
    looping: bool,
}

impl Music {
    /// Starts the song at `at` in the WADs, or stops the music for `None`.
    pub fn play(&mut self, wads: &mut Wads, song: Option<usize>, looping: bool) {
        *self = Self::default();
        if let Some(at) = song {
            let mut count = [0; 2];
            wads.fetch(at, &mut count);
            *self = Self {
                at: at + count.len(),
                count: u16::from_le_bytes(count),
                next: 0,
                looping,
            };
        }
        with_speaker(|speaker| (speaker.queued, speaker.note, speaker.click) = (0, [0; 2], &[]));
        self.read_ahead(wads);
    }

    /// Tops the queue up once half of it has played.
    pub fn read_ahead(&mut self, wads: &mut Wads) {
        if self.next == self.count {
            return;
        }
        let free = with_speaker(|speaker| QUEUE - usize::from(speaker.queued)).unwrap_or(0);
        if free < QUEUE / 2 {
            return;
        }
        let count = free.min(usize::from(self.count - self.next));
        let mut pairs = [[0; 2]; QUEUE];
        wads.fetch(
            self.at + 2 * usize::from(self.next),
            pairs[..count].as_flattened_mut(),
        );
        with_speaker(|speaker| speaker.push(&pairs[..count]));
        self.next += count as u16;
        if self.next == self.count && self.looping {
            self.next = 0;
        }
    }
}

/// The potentiometer as the volume control.
pub struct Knob {
    adc: Adc,
    potentiometer: Potentiometer,
    /// The reading the volume follows.
    mv: u16,
}

impl Knob {
    /// Takes the ADC and the potentiometer's pin, and sets the volume from it.
    pub fn new(adc: pac::ADC, pin: PC4<Input<Floating>>, rcc: &mut Rcc) -> Self {
        let mut knob = Self {
            adc: Adc::new(adc, rcc),
            potentiometer: Potentiometer::new(pin),
            mv: u16::MAX,
        };
        knob.poll();
        knob
    }

    /// Sets the volume from the potentiometer once it has moved by half a step.
    pub fn poll(&mut self) {
        let mv = self.potentiometer.read(&mut self.adc);
        if mv.abs_diff(self.mv) < STEP / 2 {
            return;
        }
        self.mv = mv;
        let level = (u32::from(mv) * LEVELS + u32::from(potentiometer::MAX_VALUE) / 2)
            / u32::from(potentiometer::MAX_VALUE);
        LEVEL.store(level.min(LEVELS) as u8, Ordering::Relaxed);
    }
}

/// Stops the buzzer for good, which TIM3 would otherwise keep sounding.
///
/// # Safety
///
/// Only once nothing else runs any more.
pub unsafe fn silence() {
    // SAFETY: the caller guarantees that nothing else uses TIM3.
    let timer = unsafe { &*TIM3::ptr() };
    timer
        .ccmr2_output()
        .modify(|_, w| w.oc4m().force_inactive());
}

/// Moves on to the next tone; `RATE` times a second.
pub fn tick() {
    with_speaker(Speaker::tick);
}
