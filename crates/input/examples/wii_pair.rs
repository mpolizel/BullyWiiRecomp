//! Looks for a Wii Remote to pair for some seconds (`wii_pair [seconds]`, 60 at most), as the
//! menu's "Pair a Wii Remote" does, and says how it goes. Forgets no earlier pairing.

use sb4_input::wiimote::pair;
use std::time::{Duration, Instant};

fn main() {
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    pair::start(false);
    let (since, mut last) = (Instant::now(), None);
    while since.elapsed() < Duration::from_secs(seconds) {
        let state = pair::state();
        if state != last {
            println!("{:5.1} s: {state:?}", since.elapsed().as_secs_f32());
            last = state;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    pair::cancel();
}
