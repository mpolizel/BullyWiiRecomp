//! The music and effects volumes of the settings, put in effect in the sound library of the game:
//! by the time its sound reaches the DSP nothing says which voice is music (see
//! [`sb4_audio::volumes`]). A game hooks the routine its library works out a sound's volume in,
//! and calls the one here for that library.

pub use sb4_audio::volumes::Class;
use sb4_audio::volumes::ClassVolumes;
use sb4_runtime::{Cpu, Ps};
use std::time::Instant;

/// The volumes the settings have, which the host keeps up to date.
pub static VOLUMES: ClassVolumes = ClassVolumes::new();

/// JAudio2's per-sound mix (`JAISoundParams::mixOutAll`), run every frame for every playing
/// sound: `(the sound's parameters, its kind's, the result)` with the sound's fade level in `f1`,
/// which only the resulting volume is multiplied by. The fade is scaled by the volume of
/// the sound's class; at full volume nothing is changed.
pub fn jaudio_mix(c: &mut Cpu, class: Option<Class>, original: fn(&mut Cpu)) {
    if let Some(class) = class {
        let gain = VOLUMES.gain(class, Instant::now());
        if gain != 1.0 {
            c.f[1] = Ps::s(c.f[1].0 * gain as f64);
        }
    }
    original(c);
}

/// Where the sounds of NintendoWare's library (`nw4r::snd`) keep what tells music from effects, in
/// a game's version of it.
pub struct Nw4r {
    /// `StrmSound`'s virtual table: the recorded tracks read from the disc, all of them music.
    pub stream: u32,
    /// Where a sound keeps its number in the game's sound archive.
    pub number: u32,
    /// Where a sound keeps the volume it was started with, which all of its sound is multiplied by.
    pub volume: u32,
    /// The numbers of the sounds of other kinds that are music (the archive has their names, and
    /// names the players they are played by), as first and last.
    pub music: &'static [(u32, u32)],
}

impl Nw4r {
    fn class(&self, table: u32, number: u32) -> Class {
        let listed = self.music.iter().any(|&(first, last)| (first..=last).contains(&number));
        if table == self.stream || listed { Class::Music } else { Class::Effects }
    }

    /// `BasicSound::UpdateParam(this)`, run for every playing sound each time the library's
    /// thread comes round: the volume it was started with is scaled by the volume of its class
    /// while the routine works out the sound's volume from it, and put back.
    pub fn update(&self, c: &mut Cpu, original: fn(&mut Cpu)) {
        let sound = c.r[3];
        let gain = VOLUMES.gain(self.class(c.mem.r32(sound), c.mem.r32(sound + self.number)), Instant::now());
        if gain == 1.0 {
            return original(c);
        }
        let at = sound + self.volume;
        let own = c.mem.r32(at);
        let scaled = (f32::from_bits(own) * gain).to_bits();
        c.mem.w32(at, scaled);
        original(c);
        // Unless the game set another meanwhile.
        if c.mem.r32(at) == scaled {
            c.mem.w32(at, own);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_and_the_sounds_listed_are_music() {
        const LIB: Nw4r = Nw4r { stream: 0x8034_f218, number: 0x9c, volume: 0xb0, music: &[(0xaf, 0xaf), (0x78e, 0x7af)] };
        for (table, number, class) in [
            (LIB.stream, 5, Class::Music),
            (0x8034_0000, 0xaf, Class::Music),
            (0x8034_0000, 0x78e, Class::Music),
            (0x8034_0000, 0x7af, Class::Music),
            (0x8034_0000, 0x7b0, Class::Effects),
            (0x8034_0000, 5, Class::Effects),
        ] {
            assert_eq!(LIB.class(table, number), class, "{table:#x} {number:#x}");
        }
    }
}
