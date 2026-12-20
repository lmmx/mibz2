#![forbid(unsafe_code)]
//! Safe-Rust 233-Open-Wikidata microbenchmark measuring the REAL per-op cost of the two
//! witnesses whose FREE ceiling cleared >= 3% in plan.py:
//!   - W5: LZ32k `copy_prev` stream execution (emit_byte + copy_prev(dist, len)) on prebuilt tokens
//!         AND the hash-table LZ32k parse itself (optimistic proxy for BWT->LZ77 coordinate build).
//!   - W6: 2-step literal-in/out matching construction pass over exact retained `links` arrays.
//!
//! Interleaved forward/reverse repeats (n = 9 after 2 warmups), exact byte-for-byte output
//! verification via FNV-1a 64-bit checksum per block.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
        }
    }
    is_open
}

fn build_psi(l: &[u8], counts: &[u32; 256]) -> (Vec<u32>, Vec<u32>) {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut cur = base;
    let mut lf = vec![0u32; n];
    let mut psi = vec![0u32; n];
    for (pos, &sym) in l.iter().enumerate() {
        let idx = cur[sym as usize];
        cur[sym as usize] += 1;
        lf[pos] = idx;
        psi[idx as usize] = pos as u32;
    }
    (lf, psi)
}

#[derive(Clone, Copy)]
struct LzToken {
    // tag == 0 => literal in `val` (u8); tag > 0 => copy_prev(dist=val, len=tag+3)
    tag: u8,
    val: u16,
    lit: u8,
}

fn lz32k_encode(pre: &[u8]) -> Vec<LzToken> {
    const WIN: usize = 32768;
    const MIN_LEN: usize = 4;
    const HBITS: usize = 15;
    const HSIZE: usize = 1 << HBITS;
    let mut head = vec![u32::MAX; HSIZE];
    let n = pre.len();
    let mut toks = Vec::with_capacity(n / 4);
    let hash4 = |p: &[u8], i: usize| -> usize {
        let v = u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
        ((v.wrapping_mul(0x9E3779B1)) >> (32 - HBITS)) as usize
    };
    let mut i = 0usize;
    while i < n {
        if i + MIN_LEN <= n {
            let h = hash4(pre, i);
            let prev = head[h];
            head[h] = i as u32;
            if prev != u32::MAX && i - prev as usize <= WIN {
                let p = prev as usize;
                let mut l = 0usize;
                let max_l = (n - i).min(255);
                while l < max_l && pre[p + l] == pre[i + l] {
                    l += 1;
                }
                if l >= MIN_LEN {
                    toks.push(LzToken {
                        tag: (l - 3) as u8,
                        val: (i - p) as u16,
                        lit: 0,
                    });
                    let step_end = (i + l).min(n.saturating_sub(MIN_LEN));
                    let mut j = i + 1;
                    while j < step_end && j <= i + 4 {
                        head[hash4(pre, j)] = j as u32;
                        j += 1;
                    }
                    i += l;
                    continue;
                }
            }
        }
        toks.push(LzToken { tag: 0, val: 0, lit: pre[i] });
        i += 1;
    }
    toks
}

#[inline(never)]
fn lz32k_decode(toks: &[LzToken], out: &mut [u8]) -> usize {
    let mut pos = 0usize;
    for &t in toks {
        if t.tag == 0 {
            out[pos] = t.lit;
            pos += 1;
        } else {
            let dist = t.val as usize;
            let len = t.tag as usize + 3;
            let src = pos - dist;
            if dist >= len {
                out.copy_within(src..src + len, pos);
            } else {
                for j in 0..len {
                    out[pos + j] = out[src + j];
                }
            }
            pos += len;
        }
    }
    pos
}

#[inline(never)]
fn two_step_contract_pass(links: &[u32], is_lit: &[u8], out_pairs: &mut [u32]) -> usize {
    let m = links.len();
    let mut blocked = vec![0u8; m];
    let mut pairs = 0usize;
    for j in 0..m {
        if is_lit[j] != 0 && blocked[j] == 0 {
            let nj = links[j] as usize;
            if is_lit[nj] != 0 && blocked[nj] == 0 {
                blocked[j] = 1;
                blocked[nj] = 1;
                out_pairs[pairs] = links[nj];
                pairs += 1;
            }
        }
    }
    pairs
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 { xs[n / 2] } else { 0.5 * (xs[n / 2 - 1] + xs[n / 2]) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = Path::new(&args[1]);
    let cost_tsv = Path::new(&args[2]);
    let is_open = load_open_block_ids(cost_tsv);
    let data = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];

    struct BlockData {
        pre: Vec<u8>,
        toks: Vec<LzToken>,
        links: Vec<u32>,
        is_lit: Vec<u8>,
        cksum: u64,
    }

    let mut blocks: Vec<BlockData> = Vec::with_capacity(233);
    let mut tot_n = 0u64;
    let mut tot_toks = 0u64;
    let mut tot_lits = 0u64;
    let mut tot_copies = 0u64;
    let mut tot_m = 0u64;
    let mut blk_idx = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = blk_idx < is_open.len() && is_open[blk_idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if is_o {
            let n = ll.len();
            let orig = b.orig_ptr as usize;
            let (_lf, psi) = build_psi(&ll, &counts);
            let mut pre = Vec::with_capacity(n);
            let mut cur = orig;
            for _ in 0..n {
                cur = psi[cur] as usize;
                pre.push(ll[cur]);
            }
            let cksum = fnv1a(&pre);
            let toks = lz32k_encode(&pre);
            for t in &toks {
                if t.tag == 0 { tot_lits += 1; } else { tot_copies += 1; }
            }
            tot_n += n as u64;
            tot_toks += toks.len() as u64;

            // Build exact retained-row links + is_lit matching Open PROD_LIMIT = 16
            let mut is_thin = vec![0u8; n];
            let mut i = 0usize;
            while i < n {
                let c = ll[i];
                let mut j = i + 1;
                while j < n && ll[j] == c { j += 1; }
                let w = j - i;
                if w <= 16 {
                    for p in i..j { is_thin[p] = 1; }
                } else if orig >= i && orig < j {
                    is_thin[orig] = 1;
                    if orig - i <= 16 { for p in i..orig { is_thin[p] = 1; } }
                    if j - orig - 1 <= 16 { for p in (orig + 1)..j { is_thin[p] = 1; } }
                }
                i = j;
            }
            let mut thin_id = vec![u32::MAX; n];
            let mut thin_rows = Vec::new();
            for r in 0..n {
                if is_thin[r] != 0 {
                    thin_id[r] = thin_rows.len() as u32;
                    thin_rows.push(r as u32);
                }
            }
            let m = thin_rows.len();
            let mut links = vec![0u32; m];
            let mut is_lit = vec![0u8; m];
            for (j, &r) in thin_rows.iter().enumerate() {
                let p1 = psi[r as usize] as usize;
                if thin_id[p1] != u32::MAX {
                    is_lit[j] = 1;
                    links[j] = thin_id[p1];
                } else {
                    let mut p = p1;
                    while thin_id[p] == u32::MAX {
                        p = psi[p] as usize;
                    }
                    links[j] = thin_id[p];
                }
            }
            tot_m += m as u64;
            blocks.push(BlockData { pre, toks, links, is_lit, cksum });
        }
        blk_idx += 1;
        syms = b.syms;
    }

    assert_eq!(blocks.len(), 233);
    let max_n = blocks.iter().map(|b| b.pre.len()).max().unwrap();
    let max_m = blocks.iter().map(|b| b.links.len()).max().unwrap();
    let mut out_buf = vec![0u8; max_n];
    let mut pair_buf = vec![0u32; max_m];

    // Exact output parity check first
    for blk in &blocks {
        let len = lz32k_decode(&blk.toks, &mut out_buf);
        assert_eq!(len, blk.pre.len());
        assert_eq!(fnv1a(&out_buf[..len]), blk.cksum, "LZ32k output mismatch");
    }

    // Warmups (2 rounds)
    for _ in 0..2 {
        for blk in &blocks {
            let l = lz32k_decode(black_box(&blk.toks), black_box(&mut out_buf));
            black_box(l);
            let p = two_step_contract_pass(black_box(&blk.links), black_box(&blk.is_lit), black_box(&mut pair_buf));
            black_box(p);
        }
    }

    let rounds = 9usize;
    let mut lz_dec_ms = Vec::with_capacity(rounds);
    let mut lz_enc_ms = Vec::with_capacity(rounds);
    let mut memcpy_ms = Vec::with_capacity(rounds);
    let mut w6_ms = Vec::with_capacity(rounds);
    let mut tot_pairs = 0u64;

    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..blocks.len()).collect()
        } else {
            (0..blocks.len()).rev().collect()
        };

        let t0 = Instant::now();
        for &bi in &order {
            let blk = &blocks[bi];
            let l = lz32k_decode(black_box(&blk.toks), black_box(&mut out_buf));
            black_box(l);
        }
        lz_dec_ms.push(t0.elapsed().as_secs_f64() * 1e3);

        let t1 = Instant::now();
        for &bi in &order {
            let blk = &blocks[bi];
            out_buf[..blk.pre.len()].copy_from_slice(black_box(&blk.pre));
            black_box(&out_buf[..blk.pre.len()]);
        }
        memcpy_ms.push(t1.elapsed().as_secs_f64() * 1e3);

        let t2 = Instant::now();
        let mut psum = 0u64;
        for &bi in &order {
            let blk = &blocks[bi];
            psum += two_step_contract_pass(black_box(&blk.links), black_box(&blk.is_lit), black_box(&mut pair_buf)) as u64;
        }
        w6_ms.push(t2.elapsed().as_secs_f64() * 1e3);
        tot_pairs = psum;

        if r < 3 {
            let t3 = Instant::now();
            for &bi in &order {
                let blk = &blocks[bi];
                let toks = lz32k_encode(black_box(&blk.pre));
                black_box(toks.len());
            }
            lz_enc_ms.push(t3.elapsed().as_secs_f64() * 1e3);
        }
    }

    let lz_dec_med = median(lz_dec_ms);
    let memcpy_med = median(memcpy_ms);
    let w6_med = median(w6_ms);
    let lz_enc_med = median(lz_enc_ms);

    println!("VERIFIED_OK blocks=233 open_n={tot_n} tot_toks={tot_toks} lits={tot_lits} copies={tot_copies} m={tot_m} w6_pairs={tot_pairs}");
    println!("W5_LZ32K_DECODE_X1:  {lz_dec_med:.3} ms ({:.3} ns/token, {:.3} ns/out_byte, {:.2} ms x4)",
        lz_dec_med * 1e6 / tot_toks as f64,
        lz_dec_med * 1e6 / tot_n as f64,
        lz_dec_med * 4.0);
    println!("W5_LZ32K_ENCODE_X1:  {lz_enc_med:.3} ms ({:.3} ns/out_byte, {:.2} ms x4) [text-hash proxy lower bound]",
        lz_enc_med * 1e6 / tot_n as f64,
        lz_enc_med * 4.0);
    println!("MEMCPY_REF_X1:       {memcpy_med:.3} ms ({:.3} ns/out_byte, {:.2} ms x4)",
        memcpy_med * 1e6 / tot_n as f64,
        memcpy_med * 4.0);
    println!("W6_2STEP_PASS_X1:    {w6_med:.3} ms ({:.3} ns/row, {:.3} ns/pair, {:.2} ms x4)",
        w6_med * 1e6 / tot_m as f64,
        w6_med * 1e6 / tot_pairs as f64,
        w6_med * 4.0);
}
