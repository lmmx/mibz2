//! The cheapest settling experiment for P (places first): on the same 233 Open blocks and
//! the same machine, time today's consumer shape (T: chase writing one code per visit,
//! spell in tour order into an 8 KiB tile, settle the tile into the destination with CRC)
//! against P (chase storing each row's text offset, emit words in row order straight to
//! the destination, then one CRC pass over the destination). Both arms run the identical
//! single-lane chase, the same word copy and the same CRC; RLE1 is omitted from both.
//! slots: round 3. Both arms read today's representation shape: one 32-byte slot per
//! retained row holding next, len and up to 24 inline word bytes (longer words in a tape),
//! so the hop's own line brings the word. T3 fuses chase and spell (append into an L1 tile,
//! 32-byte over-copy, then CRC+copy to dst). P3 chases for offsets, then emits in row order
//! into a recycled text buffer with exact-length copies (a scatter cannot over-copy without
//! clobbering placed neighbours), then CRC+copy text to dst.
//! Round 2 adds P2, which keeps the settle copy a real decoder needs (see arm_p2).
//! Usage: price [corpus] [rounds] [--fresh]
#![forbid(unsafe_code)]
#[path = "../common.rs"]
#[allow(dead_code)]
mod common;
use common::*;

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


#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Slot { next: u32, len: u32, w: [u8; 24] }

struct Blk { slots: Vec<Slot>, tape: Vec<u8>, toff: Vec<u32>, s: u32, n: usize }

const TILE: usize = 8 << 10;

fn arm_t3(b: &Blk, tile: &mut [u8], dst: &mut [u8]) -> u32 {
    let m = b.slots.len();
    let (mut c, mut d, mut t) = (u32::MAX, 0usize, 0usize);
    let mut k = b.s as usize;
    for _ in 0..m {
        let sl = &b.slots[k];
        let len = sl.len as usize;
        if len <= 24 {
            tile[t..t + 24].copy_from_slice(&sl.w);
        } else {
            tile[t..t + len].copy_from_slice(&b.tape[b.toff[k] as usize..b.toff[k] as usize + len]);
        }
        t += len;
        if t >= TILE {
            c = crc(c, &tile[..t]);
            dst[d..d + t].copy_from_slice(&tile[..t]);
            d += t;
            t = 0;
        }
        k = sl.next as usize;
    }
    c = crc(c, &tile[..t]);
    dst[d..d + t].copy_from_slice(&tile[..t]);
    c
}

fn arm_p3(b: &Blk, pos: &mut Vec<u32>, text: &mut [u8], dst: &mut [u8]) -> u32 {
    let m = b.slots.len();
    pos.resize(m, 0);
    let mut k = b.s as usize;
    let mut a = 0u32;
    for _ in 0..m {
        let sl = &b.slots[k];
        pos[k] = a;
        a += sl.len;
        k = sl.next as usize;
    }
    for k in 0..m {
        let sl = &b.slots[k];
        let (p, len) = (pos[k] as usize, sl.len as usize);
        if len <= 24 {
            text[p..p + len].copy_from_slice(&sl.w[..len]);
        } else {
            text[p..p + len].copy_from_slice(&b.tape[b.toff[k] as usize..b.toff[k] as usize + len]);
        }
    }
    let mut c = u32::MAX;
    for (i, ch) in text[..b.n].chunks(TILE).enumerate() {
        c = crc(c, ch);
        dst[i * TILE..i * TILE + ch.len()].copy_from_slice(ch);
    }
    c
}

fn main() {
    tables();
    let a: Vec<String> = std::env::args().collect();
    let corpus = a.get(1).map(|s| s.as_str()).unwrap_or("corpora/wikidata.bz2");
    let rounds: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);
    let blocks: Vec<Blk> = load_open_blocks(corpus).iter().map(|b| {
        let st = build(b);
        let m = st.psi_m.len();
        let (mut tape, mut toff) = (Vec::new(), vec![0u32; m]);
        let slots = (0..m).map(|k| {
            let w = word(&st, k);
            let mut sl = Slot { next: st.psi_m[k], len: w.len() as u32, w: [0; 24] };
            if w.len() <= 24 { sl.w[..w.len()].copy_from_slice(w); } else { toff[k] = tape.len() as u32; tape.extend_from_slice(w); }
            sl
        }).collect();
        Blk { slots, tape, toff, s: st.s, n: st.word_bytes.len() }
    }).collect();
    let mut tile = vec![0u8; TILE + (1 << 20)];
    let mut text = vec![0u8; 1 << 20];
    let mut pos = Vec::new();
    let mut d1 = vec![0u8; 1 << 20];
    let mut d2 = vec![0u8; 1 << 20];
    for b in &blocks {
        let ct = arm_t3(b, &mut tile, &mut d1);
        let cp = arm_p3(b, &mut pos, &mut text, &mut d2);
        assert_eq!(ct, cp);
        assert_eq!(d1[..b.n], d2[..b.n]);
    }
    eprintln!("validated {} blocks: identical bytes and CRC (T3, P3)", blocks.len());
    println!("round\tfirst\tt3_ms\tp3_ms\tP3/T3");
    let mut v = Vec::new();
    for r in 0..rounds + 1 {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        let rot = (r * 37) % blocks.len();
        let mut ms = [0f64; 2];
        for &arm in &order {
            let t0 = std::time::Instant::now();
            let mut sink = 0u32;
            for i in 0..blocks.len() {
                let b = &blocks[(i + rot) % blocks.len()];
                sink ^= if arm == 0 { arm_t3(b, &mut tile, &mut d1) } else { arm_p3(b, &mut pos, &mut text, &mut d1) };
            }
            std::hint::black_box(sink);
            ms[arm] = t0.elapsed().as_secs_f64() * 1e3;
        }
        if r == 0 { continue; }
        v.push(ms[1] / ms[0]);
        println!("{r}\t{}\t{:.2}\t{:.2}\t{:.4}", if order[0] == 0 { "T3" } else { "P3" }, ms[0], ms[1], ms[1] / ms[0]);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    eprintln!("median P3/T3 {:.4} (min {:.4}, max {:.4}, {} rounds)", v[v.len() / 2], v[0], v[v.len() - 1], v.len());
}
