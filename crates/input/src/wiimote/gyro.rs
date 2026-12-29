//! The pointer of a remote with a MotionPlus and no sensor bar: where it points comes from how
//! far it has turned since it pointed at the picture's middle.
//!
//! A MotionPlus reads a little off still, and differently from one remote to the next and as it
//! warms: what it reads while the remote lies still is taken as still, again each time it lies
//! still for a moment. Until it has lain still once, it does not point. Turned past the
//! picture's edge, the pointer stays at the edge and the middle comes along, so that turning
//! back moves it at once: wherever the remote is held, a turn to an edge and back puts the
//! pointer where it is aimed.

use super::protocol::Gyro;
use std::time::Instant;

/// How far a turn takes the pointer from the picture's middle to its upper or lower edge at the
/// middle sensitivity, in radians: about nine degrees, the turn of the wrist that points from
/// the middle of a television to its edge from the sofa. Across, the same turn moves the pointer
/// as far on the screen.
const HALF_HEIGHT: f32 = 0.16;
/// The widest picture the same turn goes across.
const WIDEST: f32 = 2.4;
/// How far past the edge the pointer goes before the middle comes along, in half pictures.
const PAST_EDGE: f32 = 1.1;
/// Lying still: no count of its turn strays this far from where the stillness began, for this
/// many reports in a row (half a second or more), and it is at its slow scale.
const STILL_SPREAD: f32 = 24.0;
const STILL_REPORTS: u32 = 48;
/// A turn slower than this, in radians a second, is the sensor's own unsteadiness.
const UNSTEADY: f32 = 0.006;
/// The longest time between two reports that is counted as turning: one longer was a pause.
const LONGEST_STEP: f32 = 0.05;

#[derive(Clone, Copy, Debug)]
pub struct GyroPointer {
    /// What it reads still, once it has lain still once.
    zero: Option<[f32; 3]>,
    /// The stillness being measured: its first counts, their sum and how many.
    still_from: [f32; 3],
    still_sum: [f32; 3],
    still_count: u32,
    /// How far it has turned from the middle, across and down, in radians.
    turned: [f32; 2],
    at: Option<Instant>,
}

impl Default for GyroPointer {
    fn default() -> Self {
        GyroPointer { zero: None, still_from: [8192.0; 3], still_sum: [0.0; 3], still_count: 0, turned: [0.0; 2], at: None }
    }
}

impl GyroPointer {
    /// Takes one report; returns where it points, right and down, -1 to 1 across the picture
    /// (`None` until it has lain still once). `resting` says the accelerometer felt no move.
    pub fn feed(&mut self, gyro: &Gyro, resting: bool, now: Instant, sensitivity: f32, shape: f32) -> Option<[f32; 2]> {
        let raw = gyro.raw.map(f32::from);
        let step = self.at.map_or(0.0, |at| now.duration_since(at).as_secs_f32());
        self.at = Some(now);
        self.measure_stillness(raw, resting && gyro.slow.iter().all(|slow| *slow));
        let zero = self.zero?;
        if step <= LONGEST_STEP {
            let rates = gyro.rates(zero).map(|rate| if rate.abs() < UNSTEADY { 0.0 } else { rate });
            // Turned to its left about its upright (yaw), it points left; its front tipped up
            // about its width (pitch), it points up.
            self.turned[0] -= rates[0] * step;
            self.turned[1] -= rates[2] * step;
        }
        let shape = if shape.is_finite() { shape.clamp(1.0, WIDEST) } else { 16.0 / 9.0 };
        let half = [HALF_HEIGHT * shape / sensitivity.max(0.1), HALF_HEIGHT / sensitivity.max(0.1)];
        for (turned, half) in self.turned.iter_mut().zip(half) {
            let most = half * PAST_EDGE;
            *turned = turned.clamp(-most, most);
        }
        Some([self.turned[0] / half[0], self.turned[1] / half[1]])
    }

    /// Whether it has lain still once, and so points.
    pub fn points(&self) -> bool {
        self.zero.is_some()
    }

    fn measure_stillness(&mut self, raw: [f32; 3], resting: bool) {
        let strays = (0..3).any(|axis| (raw[axis] - self.still_from[axis]).abs() > STILL_SPREAD);
        if !resting || strays || self.still_count == 0 {
            self.still_from = raw;
            self.still_sum = [0.0; 3];
            self.still_count = 0;
            if !resting {
                return;
            }
        }
        for (sum, raw) in self.still_sum.iter_mut().zip(raw) {
            *sum += raw;
        }
        self.still_count += 1;
        if self.still_count >= STILL_REPORTS {
            let count = self.still_count as f32;
            let first = self.zero.is_none();
            self.zero = Some(self.still_sum.map(|sum| sum / count));
            if first {
                // The first time, it points at the middle from where it lies.
                self.turned = [0.0; 2];
            }
            self.still_from = raw;
            self.still_sum = [0.0; 3];
            self.still_count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiimote::protocol::GYRO_SLOW;
    use std::time::Duration;

    fn gyro(yaw: f32, pitch: f32) -> Gyro {
        let count = |rate: f32| (8192.0 + 40.0 + rate * GYRO_SLOW).round() as u16;
        Gyro { raw: [count(yaw), 8192 + 40, count(pitch)], slow: [true; 3], plugged: false }
    }

    #[test]
    fn it_points_once_it_has_lain_still_and_follows_its_turns_from_the_middle() {
        let mut pointer = GyroPointer::default();
        let mut now = Instant::now();
        let tick = Duration::from_millis(10);
        // Moving from the start, it does not point.
        for _ in 0..100 {
            assert_eq!(pointer.feed(&gyro(0.5, 0.0), false, now, 1.0, 16.0 / 9.0), None);
            now += tick;
        }
        // Lying still (reading 40 counts over the usual still), it comes to point at the middle.
        let mut last = None;
        for _ in 0..60 {
            last = pointer.feed(&gyro(0.0, 0.0), true, now, 1.0, 16.0 / 9.0);
            now += tick;
        }
        assert_eq!(last, Some([0.0, 0.0]));
        // Turned left by half of HALF_HEIGHT over a second: left by a quarter of a half picture
        // across (it is 16:9) and nothing up or down.
        for _ in 0..100 {
            last = pointer.feed(&gyro(HALF_HEIGHT / 2.0, 0.0), false, now, 1.0, 16.0 / 9.0);
            now += tick;
        }
        let [x, y] = last.unwrap();
        assert!((x + 0.5 / (16.0 / 9.0)).abs() < 0.02 && y.abs() < 1e-3, "{x} {y}");
        // Tipped up as far: up by half a half picture.
        for _ in 0..100 {
            last = pointer.feed(&gyro(0.0, HALF_HEIGHT / 2.0), false, now, 1.0, 16.0 / 9.0);
            now += tick;
        }
        assert!((last.unwrap()[1] + 0.5).abs() < 0.02, "{last:?}");
        // Turned far past the right edge, it stays a little past it and comes back at once.
        for _ in 0..100 {
            last = pointer.feed(&gyro(-2.0, 0.0), false, now, 1.0, 16.0 / 9.0);
            now += tick;
        }
        assert!((last.unwrap()[0] - PAST_EDGE).abs() < 1e-4);
        last = pointer.feed(&gyro(1.0, 0.0), false, now, 1.0, 16.0 / 9.0);
        assert!(last.unwrap()[0] < PAST_EDGE);
    }

    #[test]
    fn a_pause_between_reports_is_not_counted_as_turning() {
        let mut pointer = GyroPointer::default();
        let mut now = Instant::now();
        for _ in 0..60 {
            pointer.feed(&gyro(0.0, 0.0), true, now, 1.0, 1.0);
            now += Duration::from_millis(10);
        }
        now += Duration::from_secs(2);
        let at = pointer.feed(&gyro(1.0, 0.0), false, now, 1.0, 1.0);
        assert_eq!(at, Some([0.0, 0.0]));
    }
}
