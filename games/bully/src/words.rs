//! What Bully says and shows of its controls, for a gamepad or the keyboard: its pictures of the
//! Wii Remote's buttons, and the lines that ask for a thrust of the remote or the Nunchuk.

use sb4_host::prompts::{Action, Face, OwnPicture, Wii};
use std::path::Path;

/// The pictures, all in TXD/HUDElems.txd, and what each asks for.
const PICTURES: [(&str, &[Face]); 22] = [
    ("Wii_A", &[Face::Wii(Wii::A)]),
    ("Wii_B", &[Face::Wii(Wii::B)]),
    ("Wii_C", &[Face::Wii(Wii::C)]),
    ("Wii_z", &[Face::Wii(Wii::Z)]),
    ("Wii_1", &[Face::Wii(Wii::One)]),
    ("Wii_2", &[Face::Wii(Wii::Two)]),
    ("Wii_plus", &[Face::Wii(Wii::Plus)]),
    ("Wii_minus", &[Face::Wii(Wii::Minus)]),
    ("Wii_ctrl_stick", &[Face::Wii(Wii::Stick)]),
    ("Wii_stick_u", &[Face::Wii(Wii::Stick)]),
    ("Wii_pad", &[Face::Wii(Wii::Dpad)]),
    ("Wii_pad_u_d", &[Face::Wii(Wii::Dpad)]),
    ("Wii_pad_u", &[Face::Wii(Wii::DpadUp)]),
    ("Wii_pad_d", &[Face::Wii(Wii::DpadDown)]),
    ("Wii_pad_l", &[Face::Push(Action::DpadLeft)]),
    ("Wii_pad_r", &[Face::Push(Action::DpadRight)]),
    // A thrust of either hand, with B held, and of both.
    ("Wii_wiimote", &[Face::Push(Action::Shake)]),
    ("Wii_nun", &[Face::Push(Action::NunchukShake)]),
    ("Wii_rem_att", &[Face::Wii(Wii::B), Face::Push(Action::Shake)]),
    ("Wii_nun_att", &[Face::Wii(Wii::B), Face::Push(Action::NunchukShake)]),
    ("Wii_nun_remup", &[Face::Push(Action::NunchukShake), Face::Push(Action::Shake)]),
    ("Wii_nunrem_d", &[Face::Push(Action::NunchukShake), Face::Push(Action::Shake)]),
];

/// Its pictures of gestures to do in time, and which hand's button does each (see `GESTURES` in
/// main.rs: any gesture asked for is done by it). A disc with the hand, and arrows round it.
const GESTURES: [(&str, &[Face]); 22] = [
    ("icon_nun_sh_rl", LEFT),
    ("icon_nun_sh_ud", LEFT),
    ("icon_nun_d", LEFT),
    ("icon_nun_l", LEFT),
    ("icon_nun_u", LEFT),
    ("icon_nun_t_r", LEFT),
    ("icon_nun_twi_l", LEFT),
    ("icon_nun_twi_r", LEFT),
    ("icon_rem_sh_rl", RIGHT),
    ("icon_rem_sh_ud", RIGHT),
    ("icon_rem_d", RIGHT),
    ("icon_rem_l", RIGHT),
    ("icon_rem_r", RIGHT),
    ("icon_rem_u", RIGHT),
    ("icon_rem_t_l", RIGHT),
    ("icon_rem_twi_l", RIGHT),
    ("icon_rem_twi_r", RIGHT),
    ("both_shake", &[Face::Push(Action::NunchukShake), Face::Push(Action::Shake)]),
    ("icon_rem_r_ab", &[Face::Wii(Wii::A), Face::Wii(Wii::B)]),
    ("icon_nun_z", &[Face::Wii(Wii::Z)]),
    ("icon_nun_z_mash1", &[Face::Wii(Wii::Z)]),
    // (It blinks between that one and this, an empty disc.)
    ("icon_nun_z_mash2", &[]),
];
const LEFT: &[Face] = &[Face::Push(Action::NunchukShake)];
const RIGHT: &[Face] = &[Face::Push(Action::Shake)];
/// The colour of their disc.
const DISC: [u8; 3] = [176, 222, 242];

/// Where its TPL is in the file is said this far after a picture's name.
const NAME_TO_PLACE: usize = 0x78;

/// The pictures in the game's `files` folder.
pub fn pictures(files: &Path) -> Vec<OwnPicture> {
    let Ok(txd) = std::fs::read(files.join("TXD/HUDElems.txd")) else { return Vec::new() };
    let of = |&(name, faces): &(&str, &[Face])| {
        let mut wanted = name.as_bytes().to_vec();
        wanted.push(0);
        let at = txd.windows(wanted.len()).position(|w| w == wanted)? + NAME_TO_PLACE;
        let place = u32::from_be_bytes(txd.get(at..at + 4)?.try_into().ok()?);
        let mut picture = OwnPicture::from_tpl(txd.get(place as usize..)?, faces.to_vec())?;
        // (The remote alone and the Nunchuk alone are half as wide as tall, and shown square.)
        if matches!(name, "Wii_wiimote" | "Wii_nun") {
            picture.wide = 2.0;
        }
        Some(picture)
    };
    let on_a_disc = |mut picture: OwnPicture| {
        picture.disc = Some(DISC);
        picture
    };
    PICTURES.iter().filter_map(of).chain(GESTURES.iter().filter_map(of).map(on_a_disc)).collect()
}

/// Its lines about moving the remote and the Nunchuk, and what stands in for them: never longer,
/// since they are written over where they are. `{aim}` is what points, `{move}` what walks. The words between tildes
/// are the game's names for its pictures.
const LINES: [(&str, &str); 27] = [
    ("Launch basic attacks using forward motions on either the ~ATTACK_R~ or ~ATTACK_L~.", "Punch with ~ATTACK_R~ and ~ATTACK_L~."),
    ("Launch basic attacks by quickly thrusting the Wii Remote or Nunchuk forward.", "Press ~ATTACK_R~ or ~ATTACK_L~ to punch your opponent."),
    ("Punch grabbed opponents with forward ~ATTACK_R~ motions.", "Punch grabbed opponents with ~ATTACK_R~."),
    ("Match the motion and button prompts to perform", "Match the button prompts to perform"),
    ("Thrust the Nunchuk forward to throw opponents.", "Press ~ATTACK_L~ to throw opponents."),
    ("Quickly move the Wii Remote forward to throw newspaper.", "Press ~ATTACK_R~ to throw the newspaper."),
    ("Thrust the Wii Remote and Nunchuk down to perform a takedown while grappling.", "Press ~ATTACK_L~ and ~ATTACK_R~ together for a takedown while grappling."),
    ("Thrust the ~ATTACK_R~ and ~ATTACK_L~ up to lift opponent back up.", "Press ~ATTACK_R~ and ~ATTACK_L~ together to lift opponent up."),
    ("Swing the mallet as hard as you can.", "Swing the mallet with ~ATTACK_R~."),
    ("Shake Nunchuk - Reload", "~ATTACK_L~ - Reload"),
    ("Wii Remote - Aim your shot~n~ ~n~Hold  ~", "{aim} - Aim your shot~n~ ~n~Hold ~"),
    ("Use the Wii Remote to aim.", "Aim with the {aim}."),
    ("~ATTACK_R~ - Aim pointer", "{aim} - Aim pointer"),
    ("~ATTACK_R~ - Aim viewfinder", "{aim} - Aim viewfinder"),
    ("~ATTACK_R~ - Aim reticule", "{aim} - Aim reticule"),
    ("~ATTACK_R~ - Aim   ", "{aim} - Aim  "),
    ("Keep the Wii Remote pointed around the vicinity of the Sensor Bar to control your aim.", "Aim with the {aim}."),
    ("Keep the Wii Remote pointed in the vicinity of the Sensor Bar to maintain control of your aim.", "Aim with the {aim}."),
    ("To regain control of your aim, point the Wii Remote at the Sensor Bar.", "Aim with the {aim}."),
    ("To regain control of your aim, point the Wii Remote towards the Sensor Bar.", "Aim with the {aim}."),
    ("Point the Wii Remote at the Sensor Bar to regain control.", "Aim with the {aim}."),
    ("Point the Wii Remote at the Sensor Bar to regain control of your aim.", "Aim with the {aim}."),
    ("Point the Wii Remote at the Sensor Bar to reorient your aim.", "Aim with the {aim}."),
    ("Point the Wii Remote at the Sensor Bar to maintain control of your aim.", "Aim with the {aim}."),
    ("To reorient your aim, point the Wii Remote at the Sensor Bar.", "Aim with the {aim}."),
    ("To maintain control of your aim, point the Wii Remote at the Sensor Bar.", "Aim with the {aim}."),
    ("Control Stick", "{move}"),
];

/// Rewrites the lines in what was read of the game's text, unless it is played with a Wii
/// Remote. (Its English; the other languages keep their words, with the new pictures.)
pub fn reword_read(path: &Path, data: &mut [u8]) {
    use sb4_host::prompts::Prompts;
    let text = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("img")) && path.parent().is_some_and(|p| p.ends_with("Text"));
    if !text {
        return;
    }
    match sb4_host::input::prompts() {
        Prompts::Wii => {}
        Prompts::KeyboardMouse => reword(data, "Mouse", "movement keys"),
        _ => reword(data, "R Stick", "Left Stick"),
    }
}

fn reword(data: &mut [u8], aim: &str, walk: &str) {
    for (line, instead) in LINES {
        let instead = instead.replace("{aim}", aim).replace("{move}", walk);
        let mut from = 0;
        while let Some(at) = data[from..].windows(line.len()).position(|w| w == line.as_bytes()).map(|at| from + at) {
            // The rest of the string closes up, and zeros fill what it leaves.
            let end = data[at..].iter().position(|&b| b == 0).map_or(data.len(), |n| at + n);
            let shorter = line.len() - instead.len();
            if end < data.len() {
                data[at..at + instead.len()].copy_from_slice(instead.as_bytes());
                data.copy_within(at + line.len()..end, at + instead.len());
                data[end - shorter..end].fill(0);
            }
            from = at + 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_reworded_in_its_place() {
        for (line, instead) in LINES {
            for (aim, walk) in [("R Stick", "Left Stick"), ("Mouse", "movement keys")] {
                assert!(instead.replace("{aim}", aim).replace("{move}", walk).len() <= line.len(), "{line}");
            }
        }
        let mut data = b"\xff\xffShake Nunchuk - Reload~n~Rest\0\0\xff\xffNext\0".to_vec();
        let size = data.len();
        reword(&mut data, "Mouse", "movement keys");
        assert_eq!(data.len(), size);
        assert!(data.starts_with(b"\xff\xff~ATTACK_L~ - Reload~n~Rest\0"));
        assert!(data.ends_with(b"\0\xff\xffNext\0"), "the next one is where it was");
    }
}
