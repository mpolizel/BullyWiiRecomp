//! The SDK's AX audio program for the Wii, run at a high level: the program most Wii games load
//! into the DSP.
//!
//! The game builds a command list every 3 ms (96 samples at 32 kHz) and mails its size and
//! address. The list sets the mixing buffers up, runs the chain of voice parameter blocks (each
//! voice reads its samples from main memory through the DSP's accelerator, decoding ADPCM or
//! PCM, converts their rate, applies its volume envelope and filters and adds itself to the main
//! and auxiliary mixes), hands the auxiliary mixes to the game's effects and takes them back,
//! and writes the final stereo mix to a buffer the game then plays through the audio interface.
//!
//! The behaviour follows Dolphin's high-level AX for the Wii
//! (`Source/Core/Core/HW/DSPHLE/UCodes/AXWii.cpp`, `AXVoice.h`, `AXStructs.h` and the accelerator
//! in `Source/Core/Core/DSP/DSPAccelerator.cpp`, GPL-2.0-or-later), ported to Rust. Without the
//! DSP's own ROM, the polyphase rate converter falls back to linear interpolation, as Dolphin's
//! does without that ROM.

use crate::dac::{Mail, Next, DSP_INIT, DSP_SYNC, MAIL_CONTINUE, MAIL_NEW_UCODE, MAIL_RESET, MAIL_RESUME};
use sb4_runtime::Mem;

const DSP_RESUME: u32 = 0xDCD1_0001;
const DSP_YIELD: u32 = 0xDCD1_0002;

/// Samples in one command list: 3 ms at 32 kHz.
const SAMPLES: usize = 96;
/// Wii Remote speaker samples in one list (6 kHz).
const WM_SAMPLES: usize = 18;
/// Milliseconds in one list.
const LIST_MS: usize = 3;
/// The most changes a voice's list of them holds.
const UPDATES: usize = 32;

/// The versions of the program implemented here, by Dolphin's hash of its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    /// 0x4cc52064, 0x347112ba: a biquad filter in each voice.
    New,
    /// 0xd9c4bf34, 0xadbc06bd: a smaller high-pass filter in its place.
    HighPass,
    /// 0xfa450138, 0x7699af32: the first one. As [`Version::HighPass`], but a voice can change in
    /// the middle of a list, once a millisecond, and the list's commands are numbered otherwise.
    Old,
}

impl Version {
    /// The version with this hash.
    fn of(hash: u32) -> Option<Version> {
        match hash {
            0x4cc5_2064 | 0x3471_12ba => Some(Version::New),
            0xd9c4_bf34 | 0xadbc_06bd => Some(Version::HighPass),
            0xfa45_0138 | 0x7699_af32 => Some(Version::Old),
            _ => None,
        }
    }
}

/// The games' AX programs this module runs, by hash.
pub fn identify(hash: u32) -> Option<&'static str> {
    Version::of(hash).map(|version| if version == Version::Old { "AX (Wii, the first)" } else { "AX (Wii)" })
}

/// Word offsets in a voice parameter block (as these versions keep it in memory).
mod pb {
    pub const NEXT: usize = 0;
    pub const SRC_TYPE: usize = 4;
    pub const MIXER_CONTROL: usize = 6;
    pub const RUNNING: usize = 8;
    pub const IS_STREAM: usize = 9;
    /// Twelve (volume, delta) pairs: main, aux A, aux B, aux C left and right, then the four
    /// surround ones.
    pub const MIXER: usize = 10;
    pub const DPOP: usize = 41;
    pub const VOLUME: usize = 53;
    pub const VOLUME_DELTA: usize = 54;
    pub const LOOPING: usize = 55;
    pub const FORMAT: usize = 56;
    pub const LOOP_ADDR: usize = 57;
    pub const END_ADDR: usize = 59;
    pub const CUR_ADDR: usize = 61;
    pub const COEFS: usize = 63;
    pub const GAIN: usize = 79;
    pub const PRED_SCALE: usize = 80;
    pub const YN1: usize = 81;
    pub const YN2: usize = 82;
    pub const RATIO: usize = 83;
    pub const FRAC: usize = 85;
    pub const LAST_SAMPLES: usize = 86;
    pub const LOOP_PRED_SCALE: usize = 90;
    pub const LOOP_YN1: usize = 91;
    pub const LOOP_YN2: usize = 92;
    pub const LPF_ON: usize = 93;
    /// The biquad (10 words) in [`super::Version::New`], the high-pass filter (4) otherwise.
    pub const BIQUAD: usize = 97;
    /// Past the filter: the Wii Remote part, at `REMOTE + shift` (shift −6 without the biquad).
    pub const REMOTE: usize = 107;
    pub const REMOTE_MIXER_CONTROL: usize = 108;
    pub const REMOTE_MIXER: usize = 109;
    pub const REMOTE_DPOP: usize = 125;
    pub const REMOTE_FRAC: usize = 133;
    pub const REMOTE_LAST: usize = 134;
    pub const REMOTE_IIR: usize = 138;
    pub const WORDS: usize = 148;
}

/// A voice parameter block read from memory.
struct Pb {
    w: [u16; pb::WORDS],
    /// [`Version::Old`] only: how many changes each millisecond makes to the voice, and where they
    /// are (two words). In memory these come before the volume envelope.
    updates: [u16; LIST_MS + 2],
    version: Version,
}

impl Pb {
    /// Words a block takes in memory.
    fn words(version: Version) -> usize {
        match version {
            Version::New => pb::WORDS,
            Version::HighPass => pb::WORDS - 6,
            Version::Old => pb::WORDS - 6 + LIST_MS + 2,
        }
    }

    /// Where word `i` of a block in memory is kept.
    fn word(&mut self, i: usize) -> &mut u16 {
        let updates = if self.version == Version::Old { self.updates.len() } else { 0 };
        if (pb::VOLUME..pb::VOLUME + updates).contains(&i) {
            return &mut self.updates[i - pb::VOLUME];
        }
        let field = if i < pb::VOLUME { i } else { i - updates };
        // The high-pass filter is six words smaller than the biquad.
        let gap = if self.version != Version::New && field >= pb::BIQUAD + 4 { 6 } else { 0 };
        &mut self.w[field + gap]
    }

    fn read(mem: Mem, addr: u32, version: Version) -> Pb {
        let mut pb = Pb { w: [0; pb::WORDS], updates: [0; LIST_MS + 2], version };
        for i in 0..Pb::words(version) {
            *pb.word(i) = mem.r16(addr + 2 * i as u32);
        }
        pb
    }

    fn write(&mut self, mem: Mem, addr: u32) {
        for i in 0..Pb::words(self.version) {
            mem.w16(addr + 2 * i as u32, *self.word(i));
        }
    }

    /// Makes the changes asked for at millisecond `ms`: pairs of a word's place in the block and
    /// its new value.
    fn update(&mut self, mem: Mem, ms: usize) {
        let first: usize = self.updates[..ms].iter().map(|&n| n as usize).sum();
        let end = first + self.updates[ms] as usize;
        if end > UPDATES {
            return;
        }
        let at = (self.updates[LIST_MS] as u32) << 16 | self.updates[LIST_MS + 1] as u32;
        for i in first..end {
            let place = mem.r16(at + 4 * i as u32) as usize;
            if place < Pb::words(self.version) {
                *self.word(place) = mem.r16(at + 4 * i as u32 + 2);
            }
        }
    }

    fn get32(&self, at: usize) -> u32 {
        (self.w[at] as u32) << 16 | self.w[at + 1] as u32
    }

    fn set32(&mut self, at: usize, v: u32) {
        self.w[at] = (v >> 16) as u16;
        self.w[at + 1] = v as u16;
    }

    fn s(&self, at: usize) -> i16 {
        self.w[at] as i16
    }
}

fn clamp16(v: i64) -> i16 {
    v.clamp(-0x8000, 0x7FFF) as i16
}

/// An address the accelerator reads: main memory, MEM2 where bit 28 is set.
fn aram_byte(mem: Mem, address: u32) -> u8 {
    let phys = if address & 0x1000_0000 != 0 { 0x1000_0000 | (address & 0x03FF_FFFF) } else { address & 0x01FF_FFFF };
    mem.r8(phys)
}

/// The DSP's accelerator, which reads and decodes a voice's samples.
struct Accelerator {
    start: u32,
    end: u32,
    cur: u32,
    format: u16,
    yn1: i16,
    yn2: i16,
    gain: u16,
    pred_scale: u16,
    stopped: bool,
}

impl Accelerator {
    fn setup(pb: &Pb) -> Accelerator {
        Accelerator {
            start: pb.get32(pb::LOOP_ADDR),
            end: pb.get32(pb::END_ADDR),
            cur: pb.get32(pb::CUR_ADDR),
            format: pb.w[pb::FORMAT],
            yn1: pb.s(pb::YN1),
            yn2: pb.s(pb::YN2),
            gain: pb.w[pb::GAIN],
            pred_scale: pb.w[pb::PRED_SCALE],
            stopped: false,
        }
    }

    fn store(&self, pb: &mut Pb) {
        pb.set32(pb::CUR_ADDR, self.cur);
        pb.w[pb::YN1] = self.yn1 as u16;
        pb.w[pb::YN2] = self.yn2 as u16;
        pb.w[pb::PRED_SCALE] = self.pred_scale;
    }

    fn current_sample(&self, mem: Mem) -> i16 {
        match self.format & 3 {
            0 => {
                let byte = aram_byte(mem, self.cur >> 1);
                (if self.cur & 1 != 0 { byte & 0xF } else { byte >> 4 }) as i16
            }
            1 => aram_byte(mem, self.cur) as i8 as i16,
            _ => i16::from_be_bytes([aram_byte(mem, self.cur.wrapping_mul(2)), aram_byte(mem, self.cur.wrapping_mul(2).wrapping_add(1))]),
        }
    }

    fn read_sample(&mut self, mem: Mem, pb: &mut Pb) -> i16 {
        if self.stopped {
            return 0;
        }
        let raw = self.current_sample(mem);
        let coef = ((self.pred_scale >> 4) & 7) as usize;
        let c1 = pb.s(pb::COEFS + coef * 2) as i32;
        let c2 = pb.s(pb::COEFS + coef * 2 + 1) as i32;
        let (yn1, yn2) = (self.yn1 as i32, self.yn2 as i32);
        let val;
        let mut step: u32 = 2;
        match (self.format >> 2) & 3 {
            0 => {
                let mut nibble = (raw & 0xF) as i32;
                if nibble >= 8 {
                    nibble -= 16;
                }
                let scale = 1i32 << (self.pred_scale & 0xF);
                val = clamp16((scale * nibble + ((0x400 + c1 * yn1 + c2 * yn2) >> 11)) as i64);
                self.yn2 = self.yn1;
                self.yn1 = val;
                self.cur = self.cur.wrapping_add(1);
                if self.end & 0xF == 0 && self.cur == self.end {
                    self.cur = self.start.wrapping_add(1);
                } else if self.end & 0xF == 1 && self.cur == self.end.wrapping_sub(1) {
                    self.cur = self.start;
                } else if self.cur & 15 == 0 {
                    self.pred_scale = aram_byte(mem, (self.cur & !15) >> 1) as u16;
                    self.cur = self.cur.wrapping_add(2);
                    step += 2;
                }
            }
            decode => {
                let shift = match (self.format >> 4) & 3 {
                    1 => 0,
                    2 => 16,
                    _ => 11,
                };
                let v = ((self.gain as i32 * raw as i32) >> shift) + ((c1 * yn1) >> shift) + ((c2 * yn2) >> shift);
                val = v as i16;
                self.yn2 = self.yn1;
                self.yn1 = val;
                if decode != 1 {
                    self.cur = self.cur.wrapping_add(1);
                }
            }
        }
        if self.cur == self.end.wrapping_add(step).wrapping_sub(1) {
            self.cur = self.start;
            self.stopped = true;
            if pb.w[pb::LOOPING] != 0 {
                self.pred_scale = pb.w[pb::LOOP_PRED_SCALE];
                if pb.w[pb::IS_STREAM] != 1 {
                    self.yn1 = pb.s(pb::LOOP_YN1);
                    self.yn2 = pb.s(pb::LOOP_YN2);
                }
                // Setting the history again resumes the reads.
                self.stopped = false;
            } else {
                pb.w[pb::RUNNING] = 0;
            }
        }
        val
    }
}

/// Converts `output.len()` samples from `input` at `ratio` (16.16 fixed point, input samples per
/// output sample), starting at the fraction `pos` with the four samples before in `last`.
/// Polyphase conversion is done as linear (the DSP ROM's coefficients are not available).
/// Returns the fraction to start the next block at.
fn resample(mut input: impl FnMut() -> i16, output: &mut [i16], last: &mut [i16; 4], mut pos: u32, ratio: u32, src_type: u16) -> u32 {
    if src_type == 2 {
        for out in output.iter_mut() {
            *out = input();
        }
        let n = output.len();
        if n >= 4 {
            last.copy_from_slice(&output[n - 4..]);
        }
        return pos;
    }
    let mut temp = *last;
    let mut idx: usize = 4;
    for out in output.iter_mut() {
        pos = pos.wrapping_add(ratio);
        while pos >= 0x10000 {
            temp[idx & 3] = input();
            idx += 1;
            pos -= 0x10000;
        }
        let frac = pos & 0xFFFF;
        *out = if frac != 0 {
            let s0 = temp[idx & 3] as i32;
            let s1 = temp[(idx + 1) & 3] as i32;
            let inv = (0x10000 - frac) & 0xFFFF;
            ((s0 * inv as i32 + s1 * frac as i32) >> 16) as i16
        } else {
            temp[idx & 3]
        };
    }
    for k in 0..4 {
        last[k] = temp[(idx + k) & 3];
    }
    pos
}

/// Adds `input`, scaled by the voice's volume for this mix (ramped if asked), to `out`, and
/// leaves the last sample in `dpop`.
fn mix_add(out: &mut [i32], input: &[i16], pb: &mut Pb, mixer: usize, dpop: usize, ramp: bool) {
    let mut volume = pb.w[mixer];
    let delta = if ramp { pb.w[mixer + 1] } else { 0 };
    for (o, &s) in out.iter_mut().zip(input) {
        let s16 = clamp16((s as i64 * volume as i64) >> 15);
        *o += s16 as i32;
        volume = volume.wrapping_add(delta);
        pb.w[dpop] = s16 as u16;
    }
    pb.w[mixer] = volume;
}

fn low_pass(samples: &mut [i16], pb: &mut Pb, at: usize) {
    let (a0, b0) = (pb.w[at + 2] as i32, pb.s(at + 3) as i32);
    let mut yn1 = pb.s(at + 1);
    for s in samples.iter_mut() {
        yn1 = clamp16(((a0 * *s as i32 + b0 * yn1 as i32) >> 15) as i64);
        *s = yn1;
    }
    pb.w[at + 1] = yn1 as u16;
}

fn biquad(samples: &mut [i16], pb: &mut Pb, at: usize) {
    let c = |i: usize| pb.s(at + i) as i64;
    let (b0, b1, b2, a1, a2) = (c(5), c(6), c(7), c(8), c(9));
    let (mut xn1, mut xn2, mut yn1, mut yn2) = (c(1), c(2), c(3), c(4));
    for s in samples.iter_mut() {
        let xn0 = *s as i64;
        let mut tmp = (b0 * xn0 + b1 * xn1 + b2 * xn2 + a1 * yn1 + a2 * yn2) << 2;
        tmp += if tmp & 0x10000 != 0 { 0x8000 } else { 0x7FFF };
        let yn0 = clamp16(tmp >> 16) as i64;
        xn2 = xn1;
        yn2 = yn1;
        xn1 = xn0;
        yn1 = yn0;
        *s = yn0 as i16;
    }
    for (i, v) in [(1, xn1), (2, xn2), (3, yn1), (4, yn2)] {
        pb.w[at + i] = v as i16 as u16;
    }
}

fn volume_ramp(from: u16, to: u16) -> [u16; SAMPLES] {
    let mut out = [0; SAMPLES];
    let mut curr = from as f32;
    let step = (to as f32 - from as f32) / SAMPLES as f32;
    for o in out.iter_mut() {
        curr += step;
        *o = curr as u16;
    }
    out
}

/// The program's state between command lists.
pub struct Ax {
    version: Version,
    /// A command-list mail came with this size: the next mail is its address.
    list_size: Option<u16>,
    /// After MAIL_NEW_UCODE: the next program's description, ten mails.
    upload: Option<Vec<u32>>,
    /// Main, aux A, aux B and aux C mixes, each left, right and surround.
    mix: [[[i32; SAMPLES]; 3]; 4],
    /// The Wii Remote mixes: main and aux for each of the four remotes.
    wm: [[i32; WM_SAMPLES]; 8],
    last_main_volume: u16,
    last_aux_volumes: [u16; 3],
    pub lists: u64,
}

impl Ax {
    /// The program, for the version with this hash (see [`identify`]).
    pub fn new(hash: u32) -> Ax {
        let version = Version::of(hash).unwrap_or(Version::New);
        Ax {
            version,
            list_size: None,
            upload: None,
            mix: [[[0; SAMPLES]; 3]; 4],
            wm: [[0; WM_SAMPLES]; 8],
            last_main_volume: 0x8000,
            last_aux_volumes: [0x8000; 3],
            lists: 0,
        }
    }

    pub fn start(&mut self, out: &mut Vec<Mail>) {
        out.push((DSP_INIT, true));
    }

    pub fn handle_mail(&mut self, mail: u32, mem: Mem, out: &mut Vec<Mail>) -> Next {
        if let Some(upload) = self.upload.as_mut() {
            upload.push(mail);
            if upload.len() < 10 {
                return Next::Stay;
            }
            let (address, length) = (upload[3], upload[4] & 0xFFFF);
            self.upload = None;
            return Next::Switch { address, length };
        }
        if let Some(size) = self.list_size.take() {
            let words: Vec<u16> = (0..size as u32).map(|i| mem.r16(mail.wrapping_add(2 * i))).collect();
            self.lists += 1;
            self.run_list(&words, mem, out);
            out.push((DSP_YIELD, true));
            return Next::Stay;
        }
        match mail {
            m if m >> 16 == 0xBABE => self.list_size = Some(m as u16),
            MAIL_RESUME => out.push((DSP_RESUME, true)),
            MAIL_NEW_UCODE => self.upload = Some(Vec::new()),
            MAIL_RESET => return Next::Reset,
            MAIL_CONTINUE => {}
            _ => {}
        }
        Next::Stay
    }

    fn run_list(&mut self, list: &[u16], mem: Mem, out: &mut Vec<Mail>) {
        let old = self.version == Version::Old;
        let end = if old { 0x0F } else { 0x0E };
        let mut voices = 0;
        let mut i = 0;
        let mut next = || {
            let w = list.get(i).copied().unwrap_or(end);
            i += 1;
            w
        };
        loop {
            let mut cmd = next();
            // The first version gives the voices' address in a command of its own (4), and those
            // from there on are the later versions' one further.
            if old && cmd == 4 {
                voices = (next() as u32) << 16 | next() as u32;
                continue;
            }
            if old && cmd > 4 {
                cmd -= 1;
            }
            let mut addr = || (next() as u32) << 16 | next() as u32;
            match cmd {
                0x00 => {
                    let a = addr();
                    self.setup(mem, a);
                }
                0x01..=0x03 => {
                    let a = addr();
                    self.add_to_lr(mem, cmd, a);
                }
                0x04 => {
                    let a = if old { voices } else { addr() };
                    self.process_voices(mem, a);
                }
                0x05..=0x07 => {
                    let volume = next();
                    let (write, read) = ((next() as u32) << 16 | next() as u32, (next() as u32) << 16 | next() as u32);
                    self.mix_aux(mem, (cmd - 5) as usize, write, read, volume);
                }
                0x08 | 0x09 => {
                    let volume = next();
                    let mut a = [0u32; 6];
                    for x in a.iter_mut() {
                        *x = (next() as u32) << 16 | next() as u32;
                    }
                    self.upload_aux_mix_lrsc(mem, (cmd - 8) as usize, &a, volume);
                }
                // The compressor: not run.
                0x0A => {
                    for _ in 0..4 {
                        next();
                    }
                }
                0x0B | 0x0C => {
                    let volume = if old { 0x8000 } else { next() };
                    let (surround, lr) = ((next() as u32) << 16 | next() as u32, (next() as u32) << 16 | next() as u32);
                    self.output(mem, lr, surround, volume, cmd == 0x0C);
                    out.push((DSP_SYNC, true));
                }
                0x0D => {
                    let mut a = [0u32; 4];
                    for x in a.iter_mut() {
                        *x = (next() as u32) << 16 | next() as u32;
                    }
                    self.output_wm(mem, &a);
                }
                _ => break,
            }
        }
    }

    /// Fills the mixes from the list's initial values: per buffer a 32-bit start and a delta.
    fn setup(&mut self, mem: Mem, at: u32) {
        let mut k = 0u32;
        let mut take = |mem: Mem| {
            let v = (mem.r16(at + 2 * k) as u32) << 16 | mem.r16(at + 2 * k + 2) as u32;
            let d = mem.r16(at + 2 * k + 4) as i16 as i32;
            k += 3;
            (v as i32, d)
        };
        for bus in self.mix.iter_mut() {
            for buf in bus.iter_mut() {
                let (mut v, d) = take(mem);
                for s in buf.iter_mut() {
                    *s = v;
                    v = v.wrapping_add(d);
                }
            }
        }
        for buf in self.wm.iter_mut() {
            let (mut v, d) = take(mem);
            for s in buf.iter_mut() {
                *s = v;
                v = v.wrapping_add(d);
            }
        }
    }

    fn add_to_lr(&mut self, mem: Mem, cmd: u16, at: u32) {
        let r = |i: u32| mem.r32(at + 4 * i) as i32;
        let [l, rr, _] = &mut self.mix[0];
        for i in 0..SAMPLES {
            match cmd {
                1 => {
                    let v = r(i as u32);
                    l[i] += v;
                    rr[i] += v;
                }
                2 => {
                    let v = r(i as u32);
                    l[i] -= v;
                    rr[i] += v;
                }
                _ => {
                    l[i] += r(i as u32);
                    rr[i] -= r((SAMPLES + i) as u32);
                }
            }
        }
    }

    fn process_voices(&mut self, mem: Mem, mut at: u32) {
        let mut guard = 0;
        while at != 0 && guard < 512 {
            let mut pb = Pb::read(mem, at, self.version);
            if pb.updates[..LIST_MS].iter().any(|&n| n != 0) {
                for ms in 0..LIST_MS {
                    pb.update(mem, ms);
                    self.process_voice(mem, &mut pb, ms, 1);
                }
            } else {
                self.process_voice(mem, &mut pb, 0, LIST_MS);
            }
            pb.write(mem, at);
            at = pb.get32(pb::NEXT);
            guard += 1;
        }
    }

    /// Adds `count` milliseconds of the voice to the mixes, from the list's millisecond `first`.
    fn process_voice(&mut self, mem: Mem, pb: &mut Pb, first: usize, count: usize) {
        if pb.w[pb::RUNNING] != 1 {
            return;
        }
        let place = first * SAMPLES / LIST_MS..(first + count) * SAMPLES / LIST_MS;
        let wm_place = first * WM_SAMPLES / LIST_MS..(first + count) * WM_SAMPLES / LIST_MS;
        let mut samples = [0i16; SAMPLES];
        let samples = &mut samples[..place.len()];
        let mut acc = Accelerator::setup(pb);
        let mut last = [0i16; 4];
        for (k, l) in last.iter_mut().enumerate() {
            *l = pb.s(pb::LAST_SAMPLES + k);
        }
        let (frac, ratio, src_type) = (pb.w[pb::FRAC] as u32, pb.get32(pb::RATIO), pb.w[pb::SRC_TYPE]);
        let pos = resample(|| acc.read_sample(mem, pb), samples, &mut last, frac, ratio, src_type);
        pb.w[pb::FRAC] = pos as u16;
        for (k, l) in last.iter().enumerate() {
            pb.w[pb::LAST_SAMPLES + k] = *l as u16;
        }
        acc.store(pb);

        // The volume envelope (unsigned on the Wii).
        let mut volume = pb.w[pb::VOLUME];
        let delta = pb.w[pb::VOLUME_DELTA];
        for s in samples.iter_mut() {
            *s = clamp16((*s as i64 * volume as i64) >> 15);
            volume = volume.wrapping_add(delta);
        }
        pb.w[pb::VOLUME] = volume;

        if pb.w[pb::LPF_ON] != 0 {
            low_pass(samples, pb, pb::LPF_ON);
        }
        if self.version == Version::New && pb.w[pb::BIQUAD] != 0 {
            biquad(samples, pb, pb::BIQUAD);
        }
        for w in &mut pb.w[pb::DPOP..pb::DPOP + 12] {
            *w = 0;
        }
        for w in &mut pb.w[pb::REMOTE_DPOP..pb::REMOTE_DPOP + 8] {
            *w = 0;
        }

        let control = pb.get32(pb::MIXER_CONTROL);
        for (bus, base) in [0u32, 16, 21, 26].into_iter().enumerate() {
            let bit = |n: u32| control >> (base + n) & 1 != 0;
            for side in 0..3 {
                let (on, ramp) = if side < 2 { (bit(side as u32) || bit(2), bit(2)) } else { (bit(3) || bit(4), bit(4)) };
                if !on {
                    continue;
                }
                let mixer = pb::MIXER + 2 * if side < 2 { 2 * bus + side } else { 8 + bus };
                let dpop = pb::DPOP + side * 4 + bus;
                mix_add(&mut self.mix[bus][side][place.clone()], samples, pb, mixer, dpop, ramp);
            }
        }

        if pb.w[pb::REMOTE] != 0 {
            let iir = pb::REMOTE_IIR;
            match pb.w[iir] {
                0 => {}
                2 if self.version == Version::New => biquad(samples, pb, iir),
                2 => {}
                _ if self.version == Version::New => low_pass(samples, pb, iir),
                _ => {}
            }
            let mut wm = [0i16; WM_SAMPLES];
            let wm = &mut wm[..wm_place.len()];
            let mut last = [0i16; 4];
            for (k, l) in last.iter_mut().enumerate() {
                *l = pb.s(pb::REMOTE_LAST + k);
            }
            let mut n = 0;
            let pos = resample(
                || {
                    let s = samples.get(n).copied().unwrap_or(0);
                    n += 1;
                    s
                },
                wm,
                &mut last,
                pb.w[pb::REMOTE_FRAC] as u32,
                0x55555,
                0,
            );
            pb.w[pb::REMOTE_FRAC] = pos as u16;
            for (k, l) in last.iter().enumerate() {
                pb.w[pb::REMOTE_LAST + k] = *l as u16;
            }
            let control = pb.w[pb::REMOTE_MIXER_CONTROL];
            // Channels in the mixer order main0, aux0, main1, aux1, ...; buffers likewise.
            let dpop_of = [0usize, 4, 1, 5, 2, 6, 3, 7];
            for ch in 0..8 {
                let bits = control >> (2 * ch) & 3;
                if bits != 0 {
                    mix_add(&mut self.wm[ch][wm_place.clone()], wm, pb, pb::REMOTE_MIXER + 2 * ch, pb::REMOTE_DPOP + dpop_of[ch], bits & 2 != 0);
                }
            }
        }
    }

    fn mix_aux(&mut self, mem: Mem, aux: usize, mut write: u32, read: u32, volume: u16) {
        let ramp = volume_ramp(self.last_aux_volumes[aux], volume);
        self.last_aux_volumes[aux] = volume;
        if write != 0 {
            for side in 0..3 {
                for &s in &self.mix[aux + 1][side] {
                    mem.w32(write, s as u32);
                    write += 4;
                }
            }
        }
        let mut at = read;
        for side in 0..3 {
            for j in 0..SAMPLES {
                let s = mem.r32(at) as i32 as i64;
                at += 4;
                self.mix[0][side][j] += ((s * ramp[j] as i64) >> 15) as i32;
            }
        }
    }

    fn upload_aux_mix_lrsc(&mut self, mem: Mem, aux: usize, a: &[u32; 6], volume: u16) {
        let write = |at: u32, buf: &[i32; SAMPLES]| {
            for (i, &s) in buf.iter().enumerate() {
                mem.w32(at + 4 * i as u32, s as u32);
            }
        };
        let bus = aux + 1;
        for side in 0..3 {
            write(a[0] + (side * SAMPLES * 4) as u32, &self.mix[bus][side]);
        }
        write(a[1], &self.mix[3][if aux == 0 { 1 } else { 2 }]);
        let ramp = volume_ramp(self.last_aux_volumes[aux], volume);
        self.last_aux_volumes[aux] = volume;
        let dests = [(0, 0), (0, 1), (0, 2), (3, 0)];
        for (k, &(b, s)) in dests.iter().enumerate() {
            for j in 0..SAMPLES {
                let v = mem.r32(a[2 + k] + 4 * j as u32) as i32 as i64;
                self.mix[b][s][j] += ((v * ramp[j] as i64) >> 15) as i32;
            }
        }
    }

    fn output(&mut self, mem: Mem, lr: u32, surround: u32, volume: u16, upload_auxc: bool) {
        let ramp = volume_ramp(self.last_main_volume, volume);
        self.last_main_volume = volume;
        for (i, &s) in self.mix[0][2].iter().enumerate() {
            mem.w32(surround + 4 * i as u32, s as u32);
        }
        if upload_auxc {
            for (i, &s) in self.mix[3][0].iter().enumerate() {
                mem.w32(surround + (SAMPLES * 4) as u32 + 4 * i as u32, s as u32);
            }
        }
        for i in 0..SAMPLES {
            let l = clamp16((self.mix[0][0][i] as i64 * ramp[i] as i64) >> 15);
            let r = clamp16((self.mix[0][1][i] as i64 * ramp[i] as i64) >> 15);
            self.mix[0][0][i] = l as i32;
            self.mix[0][1][i] = r as i32;
            // Right channel first.
            mem.w16(lr + 4 * i as u32, r as u16);
            mem.w16(lr + 4 * i as u32 + 2, l as u16);
        }
    }

    fn output_wm(&mut self, mem: Mem, a: &[u32; 4]) {
        for (remote, &at) in a.iter().enumerate() {
            for (j, &s) in self.wm[2 * remote].iter().enumerate() {
                mem.w16(at + 2 * j as u32, clamp16(s as i64) as u16);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: u32 = 0x8010_0000;
    const INIT: u32 = 0x8010_1000;
    const PB: u32 = 0x8010_2000;
    const LR: u32 = 0x8010_3000;
    const SURROUND: u32 = 0x8010_4000;
    const SAMPLES_AT: u32 = 0x8020_0000;

    fn list(mem: Mem, words: &[u16]) -> u32 {
        for (i, &w) in words.iter().enumerate() {
            mem.w16(LIST + 2 * i as u32, w);
        }
        words.len() as u32
    }

    fn run(ax: &mut Ax, mem: Mem) -> Vec<Mail> {
        let n = list(
            mem,
            &[0x00, (INIT >> 16) as u16, INIT as u16, 0x04, (PB >> 16) as u16, PB as u16, 0x0B, 0x8000, (SURROUND >> 16) as u16, SURROUND as u16, (LR >> 16) as u16, LR as u16, 0x0E],
        );
        let mut out = Vec::new();
        ax.handle_mail(0xBABE_0000 | n, mem, &mut out);
        ax.handle_mail(LIST, mem, &mut out);
        out
    }

    /// A looping PCM16 voice at full volume on main left and right, at the output rate.
    fn voice(mem: Mem) {
        for i in 0..pb::WORDS {
            mem.w16(PB + 2 * i as u32, 0);
        }
        let w = |at: usize, v: u16| mem.w16(PB + 2 * at as u32, v);
        let w32 = |at: usize, v: u32| {
            w(at, (v >> 16) as u16);
            w(at + 1, v as u16);
        };
        w(pb::SRC_TYPE, 1);
        w32(pb::MIXER_CONTROL, 0x3);
        w(pb::RUNNING, 1);
        w(pb::MIXER, 0x8000);
        w(pb::MIXER + 2, 0x8000);
        w(pb::VOLUME, 0x8000);
        w(pb::LOOPING, 1);
        w(pb::FORMAT, 0x0A);
        w(pb::GAIN, 0x0800);
        let start = (SAMPLES_AT & 0x01FF_FFFF) / 2;
        w32(pb::LOOP_ADDR, start);
        w32(pb::END_ADDR, start + 63);
        w32(pb::CUR_ADDR, start);
        w32(pb::RATIO, 0x10000);
        for i in 0..64u32 {
            mem.w16(SAMPLES_AT + 2 * i, (i as u16) * 100);
        }
    }

    #[test]
    fn a_looping_pcm_voice_reaches_the_output() {
        let mem = Mem::new();
        voice(mem);
        let mut ax = Ax::new(0x4cc5_2064);
        let out = run(&mut ax, mem);
        assert_eq!(out, vec![(DSP_SYNC, true), (DSP_YIELD, true)]);
        // Output sample i is the voice's sample i - 3 (the converter interpolates between the
        // oldest of the four samples it keeps, as the DSP does), on both channels.
        let right = |i: u32| mem.r16(LR + 4 * i) as i16;
        let left = |i: u32| mem.r16(LR + 4 * i + 2) as i16;
        for i in 3..96u32 {
            let want = (((i - 3) % 64) * 100) as i16;
            assert_eq!((left(i), right(i)), (want, want), "sample {i}");
        }
        // The voice looped and still runs.
        assert_eq!(mem.r16(PB + 2 * pb::RUNNING as u32), 1);
    }

    #[test]
    fn a_one_shot_voice_stops_at_its_end() {
        let mem = Mem::new();
        voice(mem);
        mem.w16(PB + 2 * pb::LOOPING as u32, 0);
        let mut ax = Ax::new(0x4cc5_2064);
        run(&mut ax, mem);
        assert_eq!(mem.r16(PB + 2 * pb::RUNNING as u32), 0);
        assert_eq!(mem.r16(LR + 4 * 90 + 2), 0);
    }

    /// The first version: its own command numbers, no volume at the output, and a voice whose
    /// main left volume falls to nothing at the list's second millisecond.
    #[test]
    fn the_first_version_changes_a_voice_within_a_list() {
        const CHANGES: u32 = 0x8010_5000;
        let mem = Mem::new();
        voice(mem);
        // Its blocks have five words more before the volume envelope.
        for i in (pb::VOLUME as u32..120).rev() {
            mem.w16(PB + 2 * (i + 5), mem.r16(PB + 2 * i));
        }
        let head = [0, 1, 0, (CHANGES >> 16) as u16, CHANGES as u16];
        for (i, &w) in head.iter().enumerate() {
            mem.w16(PB + 2 * (pb::VOLUME + i) as u32, w);
        }
        mem.w16(CHANGES, pb::MIXER as u16);
        mem.w16(CHANGES + 2, 0);
        let hi = |a: u32| (a >> 16) as u16;
        let n = list(
            mem,
            &[0, hi(INIT), INIT as u16, 4, hi(PB), PB as u16, 5, 0x0C, hi(SURROUND), SURROUND as u16, hi(LR), LR as u16, 0x0F],
        );
        let mut ax = Ax::new(0xfa45_0138);
        let mut out = Vec::new();
        ax.handle_mail(0xBABE_0000 | n, mem, &mut out);
        ax.handle_mail(LIST, mem, &mut out);
        assert_eq!(out, vec![(DSP_SYNC, true), (DSP_YIELD, true)]);
        for i in 3..96u32 {
            let want = (((i - 3) % 64) * 100) as i16;
            let (right, left) = (mem.r16(LR + 4 * i) as i16, mem.r16(LR + 4 * i + 2) as i16);
            assert_eq!((left, right), (if i < 32 { want } else { 0 }, want), "sample {i}");
        }
        // The changes are still in their place in the block, and the volume after them.
        assert_eq!(mem.r16(PB + 2 * (pb::VOLUME as u32 + 1)), 1);
        assert_eq!(mem.r16(PB + 2 * (pb::VOLUME as u32 + 5)), 0x8000);
    }
}
