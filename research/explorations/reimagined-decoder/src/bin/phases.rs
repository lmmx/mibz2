//! The cheapest settling experiment for P (places first): on the same 233 Open blocks and
//! the same machine, time today's consumer shape (T: chase writing one code per visit,
//! spell in tour order into an 8 KiB tile, settle the tile into the destination with CRC)
//! against P (chase storing each row's text offset, emit words in row order straight to
//! the destination, then one CRC pass over the destination). Both arms run the identical
//! single-lane chase, the same word copy and the same CRC; RLE1 is omitted from both.
//! phases: per-phase split of the price.rs arms (same kernels, timed phase by phase).
//! Round 2 adds P2, which keeps the settle copy a real decoder needs (see arm_p2).
//! Usage: price [corpus] [rounds] [--fresh]
#![forbid(unsafe_code)]
#[path = "../common.rs"]
#[allow(dead_code)]
mod common;
use common::*;
use std::time::Instant;

static TAB: std::sync::OnceLock<[[u32; 256]; 8]> = std::sync::OnceLock::new();
fn tables() {
    let mut t = [[0u32; 256]; 8];
    for i in 0..256u32 {
        let mut c = i << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        t[0][i as usize] = c;
    }
    for i in 0..256 {
        for s in 1..8 {
            let p = t[s - 1][i];
            t[s][i] = (p << 8) ^ t[0][(p >> 24) as usize];
        }
    }
    let _ = TAB.set(t);
}
#[inline(always)]
fn crc(mut c: u32, d: &[u8]) -> u32 {
    let t = TAB.get().unwrap();
    let mut ch = d.chunks_exact(8);
    for x in &mut ch {
        let a = c ^ u32::from_be_bytes([x[0], x[1], x[2], x[3]]);
        c = t[7][(a >> 24) as usize] ^ t[6][((a >> 16) & 255) as usize] ^ t[5][((a >> 8) & 255) as usize]
            ^ t[4][(a & 255) as usize] ^ t[3][x[4] as usize] ^ t[2][x[5] as usize]
            ^ t[1][x[6] as usize] ^ t[0][x[7] as usize];
    }
    for &b in ch.remainder() {
        c = (c << 8) ^ t[0][((c >> 24) ^ b as u32) as usize];
    }
    c
}

struct Blk {
    next: Vec<u32>,
    len: Vec<u32>,
    off: Vec<u32>,
    bytes: Vec<u8>,
    s: u32,
    n: usize,
}

const TILE: usize = 8 << 10;

#[inline(always)]
fn put(dst: &mut [u8], at: usize, w: &[u8]) {
    dst[at..at + w.len()].copy_from_slice(w);
}


fn main() {
    tables();
    let a: Vec<String> = std::env::args().collect();
    let corpus = a.get(1).map(|s| s.as_str()).unwrap_or("corpora/wikidata.bz2");
    let rounds: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    let blocks: Vec<Blk> = load_open_blocks(corpus).iter().map(|b| {
        let st = build(b);
        let m = st.psi_m.len();
        let len = (0..m).map(|k| st.word_off[k + 1] - st.word_off[k]).collect();
        let n = st.word_bytes.len();
        Blk { next: st.psi_m, len, off: st.word_off, bytes: st.word_bytes, s: st.s, n }
    }).collect();
    let mut codes: Vec<u32> = Vec::new();
    let mut pos: Vec<u32> = Vec::new();
    let mut tile: Vec<u8> = Vec::with_capacity(TILE + 4096);
    let mut dst = vec![0u8; 1 << 20];
    let names = ["T.chase", "T.spell+copy+crc", "P.chase", "P.emit", "P.crc", "T.spell-only(no crc)"];
    let mut acc = vec![Vec::new(); names.len()];
    for r in 0..rounds + 1 {
        let mut ms = [0f64; 6];
        let mut sink = 0u32;
        for b in &blocks {
            let m = b.next.len();
            let t0 = std::time::Instant::now();
            codes.clear();
            let mut k = b.s;
            for _ in 0..m { codes.push(k); k = b.next[k as usize]; }
            let t1 = std::time::Instant::now();
            let (mut c, mut d) = (u32::MAX, 0usize);
            tile.clear();
            for &k in codes.iter() {
                let k = k as usize;
                tile.extend_from_slice(&b.bytes[b.off[k] as usize..b.off[k + 1] as usize]);
                if tile.len() >= TILE { c = crc(c, &tile); put(&mut dst, d, &tile); d += tile.len(); tile.clear(); }
            }
            c = crc(c, &tile); put(&mut dst, d, &tile);
            sink ^= c;
            let t2 = std::time::Instant::now();
            pos.resize(m, 0);
            let mut k = b.s; let mut a = 0u32;
            for _ in 0..m { pos[k as usize] = a; a += b.len[k as usize]; k = b.next[k as usize]; }
            let t3 = std::time::Instant::now();
            for k in 0..m { put(&mut dst, pos[k] as usize, &b.bytes[b.off[k] as usize..b.off[k + 1] as usize]); }
            let t4 = std::time::Instant::now();
            sink ^= crc(u32::MAX, &dst[..b.n]);
            let t5 = std::time::Instant::now();
            d = 0; tile.clear();
            for &k in codes.iter() {
                let k = k as usize;
                tile.extend_from_slice(&b.bytes[b.off[k] as usize..b.off[k + 1] as usize]);
                if tile.len() >= TILE { put(&mut dst, d, &tile); d += tile.len(); tile.clear(); }
            }
            put(&mut dst, d, &tile);
            let t6 = std::time::Instant::now();
            for (i, (x, y)) in [(t0, t1), (t1, t2), (t2, t3), (t3, t4), (t4, t5), (t5, t6)].iter().enumerate() {
                ms[i] += (*y - *x).as_secs_f64() * 1e3;
            }
        }
        std::hint::black_box(sink);
        if r > 0 { for i in 0..6 { acc[i].push(ms[i]); } }
    }
    for i in 0..names.len() {
        acc[i].sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("{}\t{:.2} ms median of {}", names[i], acc[i][acc[i].len() / 2], acc[i].len());
    }
}
