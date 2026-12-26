//! Which candidates a worker plans in one go: a full block and the next full one, whose Huffman symbols it then reads in one
//! loop (`crate::joined`), with the tiny blocks between them. Everything else is claimed one at a time.
//!
//! A claim is a range of the pool's queue. Its worker plans all of it, in order, each block published when it is planned, before it
//! asks the pool for anything: so nobody waits for a block that a waiting worker holds.
use crate::joined::LANES;

/// The compressed bits from which a block counts as full. On the files looked at a block has either under 5,000 bits, what a writer
/// that flushes leaves between two full blocks, or over 200,000. The distance to the next candidate stands for the block's length: a
/// false candidate inside a block cuts it short, and makes the whole attempt fail wherever it stands.
const FULL: u64 = 1 << 16;

/// Blocks `first..=last`. Two lanes read `first` and `last` if they differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Claim {
    pub(super) first: usize,
    pub(super) last: usize,
}

/// For each candidate, and for the place after the last, the full blocks from it on. All 0 where the lanes cannot run
pub(super) struct Claims(Vec<u32>);

impl Claims {
    /// `eof`: the input's bits; `on`: whether the lanes can run here
    pub(super) fn new(bits: &[u64], eof: u64, on: bool) -> Self {
        let mut left = vec![0; bits.len() + 1];
        if on {
            let mut end = eof;
            for (i, &bit) in bits.iter().enumerate().rev() {
                left[i] = left[i + 1] + u32::from(end.saturating_sub(bit) >= FULL);
                end = bit;
            }
        }
        Claims(left)
    }

    /// Whether the lanes take candidate `i`
    pub(super) fn full(&self, i: usize) -> bool {
        self.0[i] != self.0[i + 1]
    }

    /// The claim that starts at candidate `next`, within `..end` (`next < end`, and `end` may be past the last), for one of `workers`
    /// workers.
    ///
    /// Two blocks on one worker keep the others from the second for as long as the first's construction takes, which costs nothing while
    /// there is other work. So a pair is claimed only while more than a pair a worker is left; one worker waits for nobody.
    pub(super) fn claim(&self, next: usize, end: usize, workers: usize) -> Claim {
        let alone = Claim {
            first: next,
            last: next,
        };
        let left = self.0[next] as usize;
        if LANES < 2 || !self.full(next) || left < 2 || (workers > 1 && left <= 2 * workers) {
            return alone;
        }
        let end = end.min(self.0.len() - 1);
        match (next + 1..end).find(|&i| self.full(i)) {
            Some(last) => Claim { first: next, last },
            None => alone,
        }
    }
}
