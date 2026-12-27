//! Huffman lanes that end a selector run without a tail loop: a block's symbols from its first bit, for one block, or
//! for two or three in one loop. A block that is not sound goes to the shipped stage, from its first bit.
pub mod check;
mod head;
mod lanes;
pub mod price;
pub mod tree;

pub use head::{Head, GROUP};
pub use lanes::Exits;

use lanes::{run, End, Lane, Room};
use mibz2::cfe::{mark, Stage, Syms};
use tree::{Build, Plain};

/// A block's symbols, buffers kept between blocks
#[derive(Default)]
pub struct Block {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
    pub head: Option<Head>,
    /// the bit after the end of block
    pub end: u64,
    /// the shipped stage's answer, where it was asked
    pub shipped: Option<(Option<Result<Syms, String>>, u64)>,
    pub exits: Exits,
}

/// The most lanes in one loop
pub const LANES: usize = lanes::MOST;

#[derive(Default)]
pub struct Decoder<B: Build = Plain> {
    rooms: Vec<Room>,
    stage: Stage,
    build: B,
}

/// Whether this machine has what the lanes and the reader use
pub fn able() -> bool {
    std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi1") && std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("lzcnt") && std::is_x86_feature_detected!("popcnt")
}

impl<B: Build> Decoder<B> {
    /// Every block that `jobs` gives (its input and first bit), as many at once as `blocks` has room for (1 to `LANES`). A lane whose block
    /// ends takes the next one at once. `done` gets each block, with its number in `jobs`, when it ends, so not in order;
    /// the buffers are used again after it returns.
    pub fn each<'d>(&mut self, level: u32, blocks: &mut [Block], jobs: impl IntoIterator<Item = (&'d [u8], u64)>, mut done: impl FnMut(usize, &mut Block)) {
        assert!(able() && (1..=LANES).contains(&blocks.len()));
        let mut jobs = jobs.into_iter().enumerate();
        let mut free: Vec<usize> = (0..blocks.len()).rev().collect();
        self.rooms.resize_with(self.rooms.len().max(blocks.len()), Room::default);
        let mut live: Vec<Lane> = Vec::with_capacity(LANES);
        // of each lane: the block's number, place in `blocks`, and first bit
        let mut tags: Vec<(usize, usize, u64)> = Vec::with_capacity(LANES);
        loop {
            while let Some(&slot) = free.last() {
                let Some((job, (d, bit))) = jobs.next() else { break };
                let o = &mut blocks[slot];
                *o = Block { bytes: std::mem::take(&mut o.bytes), pos256: std::mem::take(&mut o.pos256), ..Block::default() };
                o.bytes.clear();
                o.pos256.clear();
                mark(1);
                let mut room = self.rooms.pop().unwrap();
                // SAFETY: `able`
                o.head = unsafe { head::read(d, bit, level, (&mut room.list[..]).try_into().unwrap(), (&mut room.trees[..]).try_into().unwrap(), &mut self.build) };
                if let Some(h) = &o.head {
                    mark(6);
                    // SAFETY: `able`; `h` and `room` are as `read` has just made them of `d`
                    live.push(unsafe { Lane::new(d, h, room, std::mem::take(&mut o.bytes), std::mem::take(&mut o.pos256)) });
                    tags.push((job, slot, bit));
                    free.pop();
                } else {
                    self.rooms.push(room);
                    self.ask(d, bit, level, o);
                    done(job, o);
                }
            }
            if live.is_empty() {
                return;
            }
            mark(6);
            // SAFETY: made above, and nobody but `run` has touched them since
            unsafe { run(&mut live) };
            mark(1);
            for k in (0..live.len()).rev() {
                let Some(end) = live[k].end else { continue };
                let (l, (job, slot, bit)) = (live.swap_remove(k), tags.swap_remove(k));
                let o = &mut blocks[slot];
                (o.bytes, o.pos256, o.exits) = (l.out, l.pos256, l.exits);
                self.rooms.push(l.room);
                match end {
                    End::Whole(at) => o.end = at,
                    End::Bad => self.ask(l.d, bit, level, o),
                }
                free.push(slot);
                done(job, o);
            }
        }
    }

    /// The shipped stage's answer for a block that the lanes would not take
    fn ask(&mut self, d: &[u8], bit: u64, level: u32, o: &mut Block) {
        let s = self.stage.read(d, bit, level);
        (o.head, o.end) = (None, s.1);
        o.shipped = Some(s);
    }

    /// The block at `bit`
    pub fn one(&mut self, d: &[u8], bit: u64, level: u32, out: &mut Block) {
        self.each(level, std::slice::from_mut(out), [(d, bit)], |_, _| {});
    }
}

/// First difference between a block and the shipped stage's answer for it, in words
pub fn differ(o: &Block, want: &(Option<Result<Syms, String>>, u64)) -> Option<String> {
    if let Some(got) = &o.shipped {
        // (the shipped stage itself was asked: the same but for a sound block it should not have needed)
        return match (&got.0, &want.0) {
            (None, None) => (got.1 != want.1).then(|| "end mark's bit".into()),
            (Some(Err(a)), Some(Err(b))) => (a != b || got.1 != want.1).then(|| format!("{a} {} {b} {}", got.1, want.1)),
            (Some(Ok(a)), Some(Ok(b))) => (a.bytes() != b.bytes() || a.pos256() != b.pos256() || got.1 != want.1).then(|| "shipped differs from itself".into()),
            _ => Some("kinds differ".into()),
        };
    }
    let h = o.head.as_ref().unwrap();
    match &want.0 {
        Some(Ok(b)) => {
            if o.bytes != b.bytes() {
                let k = o.bytes.iter().zip(b.bytes()).position(|(x, y)| x != y);
                return Some(format!("symbols {} {} first at {k:?}", o.bytes.len(), b.bytes().len()));
            }
            let fields = (h.crc, h.orig_ptr, h.max_len, h.alpha - 1, o.end) != (b.crc(), b.orig_ptr(), b.max_len(), usize::from(b.eob()), want.1);
            if o.pos256 != b.pos256() || h.seq != *b.seq() || fields {
                return Some(format!("fields: end {} {}, 256s {} {}", o.end, want.1, o.pos256.len(), b.pos256().len()));
            }
            None
        }
        x => Some(format!("taken, where the shipped stage says {:?} at {}", x.as_ref().map(|x| x.as_ref().err()), want.1)),
    }
}
