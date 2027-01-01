//! The Game page of the settings screen: how the game is played on a PC (what it does in the
//! background, its language, fast-forward). Its rows are the same in the launcher and in the
//! game.

use crate::page;
use crate::settings::{CaptureKind, Host, Pages};
use crate::ui::widgets::{self, BindState, Rows};
use crate::ui::{Cx, Sfx, color};
use egui::{Id, Rect, Ui, vec2};
use sb4_settings::{FAST_FORWARD_SPEEDS, InBackground, Language, Region, TextSpeed};

impl Pages<'_> {
    pub fn game(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let offers = crate::settings::offers();
        let play = &mut self.settings.play;

        rows.heading(ui, cx, "Window");
        let choices = InBackground::ALL;
        let labels: Vec<&str> = choices.iter().map(|c| c.label()).collect();
        let current = choices.iter().position(|c| *c == play.in_background);
        if let Some(i) = page::choice_row(ui, cx, rows, "In the background", "in_background", &labels, current, true) {
            play.in_background = choices[i];
        }
        let note = match play.in_background {
            InBackground::KeepRunning => "The game goes on, with its sound, while another window is in use.",
            InBackground::Pause => "The game holds still while another window is in use.",
            InBackground::Mute => "The game goes on without its sound while another window is in use.",
        };
        rows.note(ui, cx, note, color::FAINT());

        if offers.language {
            rows.space(8.0);
            rows.heading(ui, cx, "Language");
            // The languages the version has, after Automatic. A version with one says so, and is no
            // choice; and a choice made for another version is not written over: it comes back with
            // that version (meanwhile the one played in is shown).
            let region = host.region;
            let languages = region.languages();
            if languages.is_empty() {
                let name = match region {
                    Region::Asia => "Traditional Chinese",
                    _ => "Japanese",
                };
                page::choice_row(ui, cx, rows, "Game language", "language", &[name], Some(0), false);
                rows.note(ui, cx, "This version of the game has one language.", color::FAINT());
            } else {
                let languages: Vec<Language> = std::iter::once(Language::Automatic).chain(languages.iter().copied()).collect();
                // Automatic says which it comes to here: "Automatic (Español)".
                let automatic = format!("Automatic ({})", region.language(Language::Automatic).label);
                let items: Vec<String> = languages.iter().map(|l| if *l == Language::Automatic { automatic.clone() } else { l.label().to_string() }).collect();
                let played = region.language(play.language);
                let current = languages.iter().position(|l| *l == play.language).or_else(|| languages.iter().skip(1).position(|l| region.language(*l) == played).map(|i| i + 1));
                // A list: Europe's six do not fit side by side on a small window.
                let control = rows.labeled(ui, cx, "Game language", true);
                let keys = rows.keys();
                let label = current.and_then(|i| items.get(i)).cloned().unwrap_or_default();
                if let Some(i) = page::dropdown(self.popup, self.picked, ui, cx, control, Id::new("language"), &label, items, current, keys) {
                    play.language = languages[i];
                }
                let language = play.language;
                host.next_start(ui, cx, rows, |r| region.language(r.play.language) != region.language(language), "The language changes the next time the game starts.");
            }
        }

        if crate::settings::INTRO_SKIPPABLE.load(std::sync::atomic::Ordering::Relaxed) {
            rows.space(8.0);
            rows.heading(ui, cx, "Start");
            page::switch_row(ui, cx, rows, "Skip opening warnings", "skip_intro", &mut play.skip_intro);
            rows.note(ui, cx, "The game starts past the Wii Remote strap reminder and its other warnings.", color::FAINT());
            let skip = play.skip_intro;
            host.next_start(ui, cx, rows, |r| r.play.skip_intro != skip, "This changes the next time the game starts.");
        }

        if offers.text_speed {
            rows.space(8.0);
            rows.heading(ui, cx, "Text");
            let speeds = TextSpeed::ALL;
            let labels: Vec<&str> = speeds.iter().map(|t| t.label()).collect();
            let current = speeds.iter().position(|t| *t == play.text_speed);
            if let Some(i) = page::choice_row(ui, cx, rows, "Text speed", "text_speed", &labels, current, true) {
                play.text_speed = speeds[i];
            }
            rows.note(ui, cx, "How fast the words appear when someone talks.", color::FAINT());
        }

        if offers.discord {
            rows.space(8.0);
            rows.heading(ui, cx, "Discord");
            page::switch_row(ui, cx, rows, "Discord status", "discord_status", &mut play.discord_status);
            if sb4_presence::Presence::available() {
                rows.note(ui, cx, "Your Discord shows the level you are in, your stars and your lives, while the game runs.", color::FAINT());
            } else {
                rows.note(ui, cx, "This build has no Discord application yet, so nothing is shown on Discord.", color::FAINT());
            }
        }

        rows.space(8.0);
        rows.heading(ui, cx, "Fast-forward");
        let names: Vec<String> = FAST_FORWARD_SPEEDS.iter().map(|n| format!("{n}x")).collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let current = FAST_FORWARD_SPEEDS.iter().position(|n| *n == play.fast_forward_speed);
        if let Some(i) = page::choice_row(ui, cx, rows, "Speed", "fast_forward_speed", &labels, current, true) {
            play.fast_forward_speed = FAST_FORWARD_SPEEDS[i];
        }
        self.fast_forward_input(ui, cx, rows, host, CaptureKind::Keyboard);
        self.fast_forward_input(ui, cx, rows, host, CaptureKind::Gamepad);
        rows.note(ui, cx, "Held, the game runs that much faster: through cutscenes, text and anything else.", color::FAINT());
        rows.note(ui, cx, "In a headset, hold the left controller's stick down.", color::FAINT());
    }

    /// A row with the fast-forward input of one device: a click (or Select) asks for another,
    /// a right click clears it.
    fn fast_forward_input(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host, device: CaptureKind) {
        let s = cx.s;
        let input = &self.settings.input;
        let (name, id, label, held) = match device {
            CaptureKind::Keyboard => {
                let bind = input.fast_forward_key.0;
                ("Hold on the keyboard", "fast_forward_key", bind.map(|b| b.label()).unwrap_or_default(), bind.is_some_and(|b| host.held.contains(&b)))
            }
            CaptureKind::Gamepad => {
                let bind = input.fast_forward_button.0;
                let held = bind.is_some_and(|b| host.pad.is_held(b, input.trigger_threshold));
                ("Hold on the gamepad", "fast_forward_button", bind.map(|b| b.label_for(host.pad.kind())).unwrap_or_default(), held)
            }
        };
        let control = rows.labeled(ui, cx, name, true);
        let pressed = rows.keys().is_some_and(|k| k.select);
        let listening = self.capture.as_ref().is_some_and(|c| c.fast_forward && c.kind == device);
        let state = if listening {
            BindState::Listening
        } else if held {
            BindState::Held
        } else {
            BindState::Idle
        };
        let rect = Rect::from_min_size(control.min, vec2(control.width().min(260.0 * s), control.height()));
        let (clicked, cleared) = widgets::bind_button(ui, cx, rect, Id::new(id), &label, "Not bound", state);
        if clicked || pressed {
            if pressed {
                cx.sfx(Sfx::Select);
            }
            self.start_fast_forward_capture(device, cx.time);
        } else if cleared {
            match device {
                CaptureKind::Keyboard => self.settings.input.fast_forward_key.0 = None,
                CaptureKind::Gamepad => self.settings.input.fast_forward_button.0 = None,
            }
        }
    }
}
