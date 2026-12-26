//! Huffman lanes that end a selector run without a tail loop: a block's symbols from its first bit, for one block, or
//! for two or three in one loop. A block that is not sound goes to the shipped stage, from its first bit.
pub mod check;
mod head;
mod lanes;
pub mod price;
pub mod tree;

pub use head::{Head, GROUP};
pub use lanes::Exits;

use head::{RUNS, TABLES};
use lanes::{End, Lane};
use mibz2::cfe::{mark, Stage, Syms};
use tree::{Build, Plain, Tree};

/// One block's tables and runs, kept between blocks
struct Room {
    /// the block's tables, and last the one without codes
    trees: Box<[Tree; TABLES + 1]>,
    list: Box<[u64; RUNS]>,
}

impl Default for Room {
    fn default() -> Room {
        let trees: Vec<Tree> = (0..=TABLES).map(|_| Tree::default()).collect();
        Room { trees: trees.into_boxed_slice().try_into().ok().unwrap(), list: vec![0; RUNS].into_boxed_slice().try_into().unwrap() }
    }
}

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

#[derive(Default)]
pub struct Decoder<B: Build = Plain> {
    rooms: [Room; 3],
    stage: Stage,
    build: B,
}

/// Whether this machine has what the lanes and the reader use
pub fn able() -> bool {
    std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi1") && std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("lzcnt") && std::is_x86_feature_detected!("popcnt")
}

impl<B: Build> Decoder<B> {
    /// The block at `bit`
    #[inline(never)]
    pub fn one(&mut self, d: &[u8], bit: u64, level: u32, out: &mut Block) {
        assert!(able());
        let [room, ..] = &mut self.rooms;
        out.shipped = None;
        // SAFETY: `able`
        out.head = unsafe { head::read(d, bit, level, &mut room.list, &mut room.trees, &mut self.build) };
        let mut end = End::Bad;
        if let Some(h) = &out.head {
            mark(6);
            let mut a = Lane::new(d, h, &room.trees[..], &mut room.list, &mut out.bytes, &mut out.pos256);
            lanes::one(&mut a);
            mark(1);
            (end, out.exits) = (a.end.unwrap(), a.exits);
        }
        self.finish(d, bit, level, out, end);
    }

    /// Two blocks together, each at a bit of its own input
    #[inline(never)]
    pub fn two(&mut self, d: [&[u8]; 2], bits: [u64; 2], level: u32, out: &mut [Block; 2]) {
        assert!(able());
        let [r0, r1, _] = &mut self.rooms;
        let [o0, o1] = out;
        (o0.shipped, o1.shipped) = (None, None);
        // SAFETY: `able`
        (o0.head, o1.head) = unsafe { (head::read(d[0], bits[0], level, &mut r0.list, &mut r0.trees, &mut self.build), head::read(d[1], bits[1], level, &mut r1.list, &mut r1.trees, &mut self.build)) };
        let mut ends = [End::Bad; 2];
        mark(6);
        let mut a = o0.head.as_ref().map(|h| Lane::new(d[0], h, &r0.trees[..], &mut r0.list, &mut o0.bytes, &mut o0.pos256));
        let mut b = o1.head.as_ref().map(|h| Lane::new(d[1], h, &r1.trees[..], &mut r1.list, &mut o1.bytes, &mut o1.pos256));
        match (&mut a, &mut b) {
            (Some(a), Some(b)) => lanes::two(a, b),
            (Some(a), None) | (None, Some(a)) => lanes::one(a),
            _ => {}
        }
        mark(1);
        if let Some(a) = a {
            (ends[0], o0.exits) = (a.end.unwrap(), a.exits);
        }
        if let Some(b) = b {
            (ends[1], o1.exits) = (b.end.unwrap(), b.exits);
        }
        for (k, o) in out.iter_mut().enumerate() {
            self.finish(d[k], bits[k], level, o, ends[k]);
        }
    }

    /// Three blocks together
    #[inline(never)]
    pub fn three(&mut self, d: [&[u8]; 3], bits: [u64; 3], level: u32, out: &mut [Block; 3]) {
        assert!(able());
        let mut ends = [End::Bad; 3];
        for ((o, r), k) in out.iter_mut().zip(&mut self.rooms).zip(0..) {
            o.shipped = None;
            // SAFETY: `able`
            o.head = unsafe { head::read(d[k], bits[k], level, &mut r.list, &mut r.trees, &mut self.build) };
        }
        mark(6);
        let mut l: Vec<(usize, Lane)> = out
            .iter_mut()
            .zip(&mut self.rooms)
            .enumerate()
            .filter_map(|(k, (o, r))| o.head.as_ref().map(|h| (k, Lane::new(d[k], h, &r.trees[..], &mut r.list, &mut o.bytes, &mut o.pos256))))
            .collect();
        match &mut l[..] {
            [a, b, c] => lanes::three([&mut a.1, &mut b.1, &mut c.1]),
            [a, b] => lanes::two(&mut a.1, &mut b.1),
            [a] => lanes::one(&mut a.1),
            _ => {}
        }
        mark(1);
        l.iter().for_each(|(k, l)| ends[*k] = l.end.unwrap());
        for (k, o) in out.iter_mut().enumerate() {
            self.finish(d[k], bits[k], level, o, ends[k]);
        }
    }

    fn finish(&mut self, d: &[u8], bit: u64, level: u32, o: &mut Block, end: End) {
        match end {
            End::Whole(at) => o.end = at,
            End::Bad => o.shipped = Some(self.stage.read(d, bit, level)),
        }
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
