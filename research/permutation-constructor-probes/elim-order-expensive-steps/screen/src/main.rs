//! elim-order-expensive-steps: copied-kernel screen of exact elimination schedules.
//!
//!   eox-screen prices DUMP ROUNDS        per-block time of the copied V6b and BM8 kernels on the
//!                                        shipped arena, with per-block step-class counts
//!   eox-screen orders DUMP ROUNDS ARMS   permuted-block schedules: exactness against the shipped
//!                                        order, counts, kernel time and relink (construction) time
#![allow(clippy::all, dead_code, unused_unsafe)]
mod kernel_copy;
mod sched;
mod fronts;
mod prepass;

pub const FLAT_SPACE: usize = 1 << 19;
pub const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
pub const FLAT_ESC: usize = 8191;
pub const INLINE: usize = 16;
pub const NARROW_NODES: usize = 1 << 16;

pub trait Links {
    const STRIDE: usize;
    const BOTTOM: usize;
}
pub struct Narrow;
impl Links for Narrow {
    const STRIDE: usize = 4;
    const BOTTOM: usize = 1;
}
#[derive(Clone, Copy)]
pub struct NarrowArena(pub *mut u32);
pub struct FlatSlice<'a> {
    pub v: &'a mut [u8],
    pub limit: usize,
    pub stop: usize,
    pub failed: bool,
}
pub struct FlatSliceElim<'a, 'b, L: Links> {
    pub a: &'a mut [u32],
    pub tape: FlatSlice<'b>,
    pub nodes: u32,
    pub _links: std::marker::PhantomData<L>,
}

pub struct Block {
    pub nodes: u32,
    pub n: u32,
    pub m: u32,
    pub a: Vec<u32>,
}

pub fn load(path: &str) -> Vec<Block> {
    let d = std::fs::read(path).unwrap();
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let mut o = 0;
    let mut v = Vec::new();
    while o < d.len() {
        let (stride, nodes, n, m) = (u(o), u(o + 4), u(o + 8), u(o + 12));
        o += 20;
        assert_eq!(stride, 4);
        let a = (0..4 * nodes as usize).map(|i| u(o + 4 * i)).collect();
        o += 16 * nodes as usize;
        v.push(Block { nodes, n, m, a });
    }
    v
}

pub const TAPE: usize = FLAT_SPACE + 64;

pub fn fresh_tape(t: &mut Vec<u8>) {
    t.resize(TAPE, 0);
    for (x, b) in t[..256].iter_mut().enumerate() {
        *b = x as u8;
    }
}

/// Run one copied kernel (`v6b` = eliminate_narrow, `bm8` = eliminate_narrow_bm8_avx2).
pub fn kernel(bm8: bool, a: &mut [u32], nodes: u32, n: u32, tape: &mut [u8]) -> (usize, usize, bool) {
    let limit = tape.len().saturating_sub(32).min(FLAT_SPACE);
    let mut e = FlatSliceElim::<Narrow> {
        a,
        tape: FlatSlice { v: tape, limit, stop: 256, failed: false },
        nodes,
        _links: std::marker::PhantomData,
    };
    let (mut rem, mut steps) = (n, 0usize);
    unsafe {
        if bm8 {
            e.eliminate_narrow_bm8_avx2(&mut rem, &mut steps)
        } else {
            e.eliminate_narrow(&mut rem, &mut steps)
        }
    }
    assert!(rem == 0 || e.tape.failed, "rows left {rem}");
    (steps, e.tape.stop, e.tape.failed)
}

pub fn prev(a: &[u32], id: u32, side: usize) -> u32 {
    a[id as usize * 4 + side] & 0xFFFF
}
pub fn next(a: &[u32], id: u32, side: usize) -> u32 {
    a[id as usize * 4 + side] >> 16
}
pub fn width(a: &[u32], id: u32) -> u32 {
    a[id as usize * 4 + 2]
}
pub fn word(a: &[u32], id: u32) -> u32 {
    a[id as usize * 4 + 3]
}

pub fn seq(a: &[u32], side: usize) -> Vec<u32> {
    let mut s = Vec::new();
    let mut x = next(a, 0, side);
    while x != 0 {
        s.push(x);
        x = next(a, x, side);
    }
    s
}

pub fn word_bytes(tape: &[u8], w: u32) -> Vec<u8> {
    if w == 0 {
        return Vec::new();
    }
    let p = (w & FLAT_MASK) as usize;
    let mut n = (w >> 19) as usize;
    if n >= FLAT_ESC {
        n = u32::from_le_bytes(tape[p - 4..p].try_into().unwrap()) as usize;
    }
    tape[p..p + n].to_vec()
}

/// The deliverable of an elimination: the final bottom list (row order of the retained
/// prefix) with each piece's width and word bytes, and the top list as positions in it.
pub fn signature(a: &[u32], tape: &[u8]) -> (Vec<(u32, Vec<u8>)>, Vec<u32>) {
    let bot = seq(a, 1);
    let top = seq(a, 0);
    let mut pos = std::collections::HashMap::new();
    for (i, &x) in bot.iter().enumerate() {
        pos.insert(x, i as u32);
    }
    (
        bot.iter().map(|&x| (width(a, x), word_bytes(tape, word(a, x)))).collect(),
        top.iter().map(|x| pos[x]).collect(),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "prices" => sched::prices(&args[2], args[3].parse().unwrap()),
        "orders" => sched::orders(&args[2], args[3].parse().unwrap(), &args[4]),
        "prepass" => sched::prepass_mode(&args[2], args[3].parse().unwrap()),
        "one" => sched::one(&args[2], &args[3]),
        "fronts" => sched::fronts_mode(&args[2], args[3].parse().unwrap()),
        _ => panic!("mode"),
    }
}
