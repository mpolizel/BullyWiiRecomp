//! Keeps one dispatch of the card short. Programs that draw on the same card (the launcher's
//! window, the desktop, a game) get their turn between dispatches and not in them: a
//! convolution over a whole tile of the larger networks is a single dispatch of 20 to 50
//! milliseconds, and a window that wants a frame in that time waits for all of it. Cutting
//! the layers into pieces that each take a few milliseconds leaves the card's work and its
//! numbers as they were (each output texel and each token is its own sum, and the pieces
//! take the very rows the whole would: drawn on a test picture, all three networks give the
//! same values to the bit, in full and in half precision; PLAN.md, "HD texture pack") and
//! makes the networks a little quicker besides, as the card's large dispatches ran below its
//! speed.

use std::ops::Range;
use std::sync::OnceLock;

/// The multiply-adds one dispatch may hold: about 5 milliseconds in the slowest layers of the
/// networks on a Radeon RX 7900 XT (a few hundred billion a second there), and a half of that
/// where the card is quicker.
pub const DISPATCH_MACS: usize = 1_700_000_000;

/// `SB4_HD_DISPATCH_MACS` sets another limit (0 leaves the layers whole), for trying cards out.
fn limit() -> usize {
    static LIMIT: OnceLock<usize> = OnceLock::new();
    *LIMIT.get_or_init(|| std::env::var("SB4_HD_DISPATCH_MACS").ok().and_then(|v| v.parse().ok()).unwrap_or(DISPATCH_MACS))
}

/// The pieces a layer of `macs` multiply-adds over `len` rows is cut into: ranges of rows that
/// cover `0..len`, each of about [`DISPATCH_MACS`], and one where it need not be cut.
pub fn rows(macs: usize, len: usize) -> Vec<Range<usize>> {
    spans(macs, len, limit())
}

fn spans(macs: usize, len: usize, limit: usize) -> Vec<Range<usize>> {
    let parts = if limit == 0 { 1 } else { macs.div_ceil(limit).clamp(1, len.max(1)) };
    let step = len.div_ceil(parts).max(1);
    (0..len.max(1)).step_by(step).map(|from| from..(from + step).min(len)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_layers_stay_whole_and_large_ones_are_cut_into_even_pieces_that_cover_every_row() {
        assert_eq!(spans(1_000, 160, 1_700), vec![0..160]);
        assert_eq!(spans(7_460_000_000, 160, DISPATCH_MACS).len(), 5);
        for (macs, len) in [(7_460_000_000usize, 160usize), (47_000_000_000, 321), (1_700_000_001, 7), (10_000_000_000, 3)] {
            let pieces = spans(macs, len, DISPATCH_MACS);
            assert_eq!(pieces.first().map(|p| p.start), Some(0));
            assert_eq!(pieces.last().map(|p| p.end), Some(len));
            assert!(pieces.windows(2).all(|w| w[0].end == w[1].start), "{pieces:?}");
            assert!(pieces.iter().all(|p| !p.is_empty()), "{pieces:?}");
        }
        // Never more pieces than rows, and none cut where the limit is 0.
        assert_eq!(spans(10_000_000_000, 3, DISPATCH_MACS).len(), 3);
        assert_eq!(spans(10_000_000_000, 160, 0), vec![0..160]);
    }
}
