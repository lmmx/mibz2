//! The cheapest settling experiment for P (places first): on the same 233 Open blocks and
//! the same machine, time today's consumer shape (T: chase writing one code per visit,
//! spell in tour order into an 8 KiB tile, settle the tile into the destination with CRC)
//! against P (chase storing each row's text offset, emit words in row order straight to
//! the destination, then one CRC pass over the destination). Both arms run the identical
//! single-lane chase, the same word copy and the same CRC; RLE1 is omitted from both.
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

/// T: codes in tour order, gather-spell into an L1 tile, settle tile -> dst with CRC.
fn arm_t(b: &Blk, codes: &mut Vec<u32>, tile: &mut Vec<u8>, dst: &mut [u8]) -> u32 {
    let m = b.next.len();
    codes.clear();
    let mut k = b.s;
    for _ in 0..m {
        codes.push(k);
        k = b.next[k as usize];
    }
    let (mut c, mut d) = (u32::MAX, 0usize);
    tile.clear();
    for &k in codes.iter() {
        let k = k as usize;
        tile.extend_from_slice(&b.bytes[b.off[k] as usize..b.off[k + 1] as usize]);
        if tile.len() >= TILE {
            c = crc(c, tile);
            put(dst, d, tile);
            d += tile.len();
            tile.clear();
        }
    }
    c = crc(c, tile);
    put(dst, d, tile);
    c
}

/// P: offsets first (stored at the row), row-order emission straight to dst, CRC pass.
fn arm_p(b: &Blk, pos: &mut Vec<u32>, dst: &mut [u8]) -> u32 {
    let m = b.next.len();
    pos.resize(m, 0);
    let mut k = b.s;
    let mut acc = 0u32;
    for _ in 0..m {
        pos[k as usize] = acc;
        acc += b.len[k as usize];
        k = b.next[k as usize];
    }
    for k in 0..m {
        put(dst, pos[k] as usize, &b.bytes[b.off[k] as usize..b.off[k + 1] as usize]);
    }
    crc(u32::MAX, &dst[..b.n])
}

fn main() {
    tables();
    let a: Vec<String> = std::env::args().collect();
    let corpus = a.get(1).map(|s| s.as_str()).unwrap_or("corpora/wikidata.bz2");
    let rounds: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);
    let fresh = a.iter().any(|x| x == "--fresh");
    let blocks: Vec<Blk> = load_open_blocks(corpus)
        .iter()
        .map(|b| {
            let st = build(b);
            let m = st.psi_m.len();
            let len = (0..m).map(|k| st.word_off[k + 1] - st.word_off[k]).collect();
            Blk { next: st.psi_m, len, off: st.word_off, bytes: st.word_bytes, s: st.s, n: 0 }
        })
        .map(|mut b| {
            b.n = b.bytes.len();
            b
        })
        .collect();
    let (mut codes, mut tile, mut pos) = (Vec::new(), Vec::with_capacity(TILE + 4096), Vec::new());
    let mut d1 = vec![0u8; 1 << 20];
    let mut d2 = vec![0u8; 1 << 20];
    // validation, untimed
    for b in &blocks {
        let ct = arm_t(b, &mut codes, &mut tile, &mut d1);
        let cp = arm_p(b, &mut pos, &mut d2);
        assert_eq!(ct, cp);
        assert_eq!(d1[..b.n], d2[..b.n]);
    }
    eprintln!("validated {} blocks: identical bytes and CRC in both arms (fresh={fresh})", blocks.len());
    println!("round\tfirst\tt_ms\tp_ms\tratio");
    let mut ratios = Vec::new();
    for r in 0..rounds + 1 {
        let mut ms = [0f64; 2];
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        let rot = (r * 37) % blocks.len();
        for &arm in &order {
            let t0 = Instant::now();
            let mut sink = 0u32;
            for i in 0..blocks.len() {
                let b = &blocks[(i + rot) % blocks.len()];
                if fresh {
                    let mut d = vec![0u8; b.n];
                    sink ^= if arm == 0 { arm_t(b, &mut codes, &mut tile, &mut d) } else { arm_p(b, &mut pos, &mut d) };
                    std::hint::black_box(&d);
                } else {
                    sink ^= if arm == 0 { arm_t(b, &mut codes, &mut tile, &mut d1) } else { arm_p(b, &mut pos, &mut d1) };
                }
            }
            std::hint::black_box(sink);
            ms[arm] = t0.elapsed().as_secs_f64() * 1e3;
        }
        if r == 0 {
            continue; // warm-up round, unscored
        }
        let ratio = ms[1] / ms[0];
        ratios.push(ratio);
        println!("{r}\t{}\t{:.2}\t{:.2}\t{:.4}", if order[0] == 0 { "T" } else { "P" }, ms[0], ms[1], ratio);
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    eprintln!("median P/T {:.4} (min {:.4}, max {:.4}, {} rounds)", ratios[ratios.len() / 2], ratios[0], ratios[ratios.len() - 1], ratios.len());
}
