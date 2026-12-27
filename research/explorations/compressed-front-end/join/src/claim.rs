//! Which candidates a worker plans in one go: a full block and the next full one, whose Huffman symbols it then reads in one
//! loop (`crate::joined`), with the tiny block that may lie between them. Everything else is claimed one at a time.
//!
//! A claim is a range of the pool's queue, three blocks at most. Its worker plans all of it, in order, each block published when it is
//! planned, before it asks the pool for anything: so nobody waits for a block that a waiting worker holds.
use crate::joined::LANES;

/// The compressed bits from which a block counts as full. On the files looked at a block has either under 5,000 bits, what a writer
/// that flushes leaves between two full blocks, or over 200,000. The distance to the next candidate stands for the block's length: a
/// false candidate inside a block cuts it short, and makes the whole attempt fail wherever it stands.
const FULL: u64 = 1 << 16;

/// What planned `small` blocks may hold, in bytes a worker, while they wait and are not counted for the window. On Wikidata and h06
/// they held under 2,000 in every run that was counted, with one worker to ten. A block of a few hundred bits can hold three million.
pub(super) const FREE: usize = 256 << 10;

/// From how many full blocks on a file's blocks are planned in pairs, by so many workers.
///
/// A pair holds more than a block: the second one's symbols and tables, and the first one's plan until the second is made. That is some
/// megabytes a worker, whatever the file, so a small file is planned a block at a time and holds what it did without pairs. The
/// numbers are from a sweep of files of blocks that hold the most. `--cfg join_pairs` and the tests pair in every file.
pub(super) fn enough(workers: usize) -> usize {
    if cfg!(any(test, join_pairs)) {
        2
    } else {
        pairs_from(workers)
    }
}

/// `enough` where nothing is being tested
pub(super) fn pairs_from(workers: usize) -> usize {
    64 + 12 * workers
}

/// Blocks `first..=last`. Two lanes read `first` and `last` if they differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Claim {
    pub(super) first: usize,
    pub(super) last: usize,
}

/// What claims are made by, for each candidate and for the place after the last
pub(super) struct Claims {
    /// the full blocks from it on. All 0 where the lanes cannot run
    left: Vec<u32>,
    /// what the candidates before it count for the pool's window
    before: Vec<u32>,
    /// whether a lane reads it, full or not
    lane: Vec<bool>,
    /// whether blocks are planned in pairs
    pairs: bool,
}

impl Claims {
    /// `eof`: the input's bits; `on`: whether the lanes can run here; `enough`: the full blocks from which on blocks are paired; `odd`:
    /// whether a block is not for the lanes
    pub(super) fn new(bits: &[u64], eof: u64, on: bool, enough: usize, odd: impl Fn(u64) -> bool) -> Self {
        let mut left = vec![0; bits.len() + 1];
        let long = |i: usize| bits.get(i + 1).unwrap_or(&eof).saturating_sub(bits[i]) >= FULL;
        let mut lane: Vec<bool> = bits.iter().map(|&bit| on && !odd(bit)).collect();
        for i in (0..bits.len()).rev() {
            left[i] = left[i + 1] + u32::from(lane[i] && long(i));
        }
        // (what the lanes need is made for full blocks; without one the shipped reader is the cheaper)
        if left[0] == 0 {
            lane.fill(false);
        }
        let pairs = LANES == 2 && left[0] as usize >= enough;
        let mut claims = Claims {
            left,
            before: Vec::with_capacity(bits.len() + 1),
            lane,
            pairs,
        };
        // Where a writer flushes there is a tiny block after most full ones, and four candidates a worker are then no more than a
        // pair a worker: whoever is done first would wait until the first in the queue is planned. So a tiny block behind a full one
        // does not count, and the window is as many full blocks as it is where nobody flushes, as long as such blocks hold little
        // (`FREE`). Everything else counts as ever, for few bits can hold many bytes; and all of it where nothing is paired.
        let mut n = 0;
        for i in 0..=bits.len() {
            claims.before.push(n);
            let free = pairs && i > 0 && i < bits.len() && claims.full(i - 1) && !long(i);
            n += u32::from(!free);
        }
        claims
    }

    /// Whether a lane reads candidate `i`: a full block, or a tiny one in a file with full ones. Else the shipped reader does
    pub(super) fn lane(&self, i: usize) -> bool {
        self.lane[i]
    }

    /// Whether candidate `i` is a full block for the lanes: such are paired, and the dense front takes them
    pub(super) fn full(&self, i: usize) -> bool {
        self.left[i] != self.left[i + 1]
    }

    /// Whether candidate `i` is one of the tiny blocks that the window does not count. Those have buffers of their own: from one heap all
    /// of them would grow to a full block's size
    pub(super) fn small(&self, i: usize) -> bool {
        self.before[i] == self.before[i + 1]
    }

    /// How far candidate `i` is past candidate `front`, as the window counts it: at most `i - front`. `held`: the bytes a worker that `small`
    /// blocks hold which are planned and wait. While they are few those blocks do not count; else every block does
    pub(super) fn ahead(&self, front: usize, i: usize, held: usize) -> usize {
        if held <= FREE {
            (self.before[i] - self.before[front]) as usize
        } else {
            i - front
        }
    }

    /// The claim that starts at candidate `next`, all of it less than `window` ahead of `front`, for one of `workers` workers; `held` as
    /// for `ahead`
    ///
    /// Two blocks on one worker keep the others from the second for as long as the first's construction takes, which costs nothing while
    /// there is other work. So a pair is claimed only while more than a pair a worker is left; one worker waits for nobody. For the same reason
    /// nothing but a `small` block may lie between the two: a full-size block that no lane reads, or a row of tiny ones, which may have
    /// as many rows as full ones, is work for the others.
    pub(super) fn claim(&self, front: usize, next: usize, window: usize, workers: usize, held: usize) -> Claim {
        let alone = Claim {
            first: next,
            last: next,
        };
        let left = self.left[next] as usize;
        if !self.pairs || !self.full(next) || left < 2 || (workers > 1 && left <= 2 * workers) {
            return alone;
        }
        let mut near = (next + 1..self.left.len() - 1)
            .take_while(|&i| self.ahead(front, i, held) < window && (self.full(i) || self.small(i)));
        match near.find(|&i| self.full(i)) {
            Some(last) => Claim { first: next, last },
            None => alone,
        }
    }
}
