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

/// What the full blocks planned so far have shown of what such a block writes
#[derive(Clone, Copy, Default)]
pub(super) struct Seen {
    blocks: u64,
    writes: u64,
}

impl Seen {
    pub(super) fn add(&mut self, writes: usize) {
        self.blocks += 1;
        self.writes += writes as u64;
    }
}

/// What the pool has in hand when a worker asks for something to plan
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Hand {
    /// the first candidate that nobody has begun to write
    pub(super) front: usize,
    /// second blocks of pairs that are claimed and not yet written
    pub(super) seconds: usize,
    /// the bytes a worker that `small` blocks hold which are planned and wait
    pub(super) held: usize,
    /// `Claims::extra`
    pub(super) extra: usize,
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
    /// the lowest level of any candidate's stream, and the highest
    levels: (u32, u32),
}

impl Claims {
    /// `levels`: of each candidate's stream; `eof`: the input's bits; `on`: whether the lanes can run here; `odd`: whether a block is
    /// not for them
    pub(super) fn new(bits: &[u64], levels: &[u32], eof: u64, on: bool, odd: impl Fn(u64) -> bool) -> Self {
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
        let mut claims = Claims {
            left,
            before: Vec::with_capacity(bits.len() + 1),
            lane,
            levels: levels.iter().fold((9, 1), |(low, high), &l| (low.min(l), high.max(l))),
        };
        // Where a writer flushes there is a tiny block after most full ones, and four candidates a worker are then no more than a
        // pair a worker: whoever is done first would wait until the first in the queue is planned. So some blocks are claimed from
        // beyond the window (`open`), and a tiny one behind a full one is not one of those that count there, as long as such blocks hold
        // little (`FREE`). Everything else counts, for few bits can hold many bytes.
        let mut n = 0;
        for i in 0..=bits.len() {
            claims.before.push(n);
            let free = LANES == 2 && i > 0 && i < bits.len() && claims.full(i - 1) && !long(i);
            n += u32::from(!free);
        }
        claims
    }

    /// How many blocks more may be in hand than there would be without pairs: second blocks of pairs, and as many beyond the window.
    ///
    /// They are what pairs cost in memory, and that is to be a twentieth of what the decoder holds without at the most: at the least the output, and
    /// 6 bytes a worker for each that the smallest block may hold. An extra block is charged with 2.5 bytes for each that the largest may
    /// hold. That is a little more than it cost at the most over sixteen kinds of block with 1 to 20 workers; a block by itself can hold more.
    /// What a block writes is known when one has been planned, and until then there are no pairs.
    ///
    /// The tests are of small files, and so are those that `--cfg join_pairs` is for: there a whole window more is given.
    pub(super) fn extra(&self, seen: &Seen, workers: usize) -> usize {
        if LANES < 2 {
            0
        } else if cfg!(any(test, join_pairs)) {
            super::WINDOW_PER_WORKER * workers
        } else {
            self.budget(seen, workers)
        }
    }

    /// `extra` where nothing is being tested
    pub(super) fn budget(&self, seen: &Seen, workers: usize) -> usize {
        if seen.blocks == 0 {
            return 0;
        }
        let (low, high) = (u64::from(self.levels.0), u64::from(self.levels.1));
        let writes = (seen.writes / seen.blocks).min(low * 100_000);
        let holds = u64::from(self.left[0]) * writes + workers as u64 * 600_000 * low;
        (holds / 20 / (250_000 * high)) as usize
    }

    /// Whether a lane reads candidate `i`: a full block, or a tiny one in a file with full ones. Else the shipped reader does
    pub(super) fn lane(&self, i: usize) -> bool {
        self.lane[i]
    }

    /// Whether candidate `i` is a full block for the lanes: such are paired, and the dense front takes them
    pub(super) fn full(&self, i: usize) -> bool {
        self.left[i] != self.left[i + 1]
    }

    /// Whether candidate `i` is one of the tiny blocks that do not count beyond the window. Those have buffers of their own: from one heap all
    /// of them would grow to a full block's size
    pub(super) fn small(&self, i: usize) -> bool {
        self.before[i] == self.before[i + 1]
    }

    /// Whether candidate `i` may be planned now: one of `window` from the front on, or beyond that one of the next `extra`. Among those a
    /// `small` block does not count while such blocks hold little; when they hold more, nothing is planned beyond the window
    pub(super) fn open(&self, hand: &Hand, window: usize, i: usize) -> bool {
        let edge = hand.front + window;
        i < edge || hand.held <= FREE && ((self.before[i] - self.before[edge]) as usize) < hand.extra
    }

    /// The claim that starts at candidate `next`, which is `open` as all of it then is, for one of `workers` workers
    ///
    /// Two blocks on one worker keep the others from the second for as long as the first's construction takes, which costs nothing while
    /// there is other work. So a pair is claimed only while more than a pair a worker is left; one worker waits for nobody. For the same reason
    /// nothing but a `small` block may lie between the two: a full-size block that no lane reads, or a row of tiny ones, which may have
    /// as many rows as full ones, is work for the others.
    pub(super) fn claim(&self, hand: &Hand, next: usize, window: usize, workers: usize) -> Claim {
        let alone = Claim {
            first: next,
            last: next,
        };
        let left = self.left[next] as usize;
        let few = left < 2 || workers > 1 && left <= 2 * workers;
        if LANES < 2 || hand.seconds >= hand.extra || !self.full(next) || few {
            return alone;
        }
        let mut near = (next + 1..self.left.len() - 1)
            .take_while(|&i| self.open(hand, window, i) && (self.full(i) || self.small(i)));
        match near.find(|&i| self.full(i)) {
            Some(last) => Claim { first: next, last },
            None => alone,
        }
    }
}
