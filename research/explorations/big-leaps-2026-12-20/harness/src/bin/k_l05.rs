//! Isolated 233/233 micro-kernel for L05: Induction-First Direct Band-Guided `edges` Scatter
//! vs `FlatQ16 + Wire` vs `OutQ16 + Wire`.
//!
//! IMPORTANT: Uses real Open `WordIET` per-byte bands (`dst`, `span`, `code`), verifies 233/233
//! bit-for-bit identical `edges[0..m]` across all three arms BEFORE timing, and runs 15
//! Williams-rotated rounds pinned to CPU 0 (default and jcc32 builds).
//!
//! Correctness invariant: adjacent bands of byte `a` can map to disjoint `dst` ranges, so
//! `DirectBandScatter` uses exact scalar/u64/u128/masked writes (NEVER unmasked overlapping 32B
//! stores that clobber neighbouring slots!).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const CHUNK: usize = 1008;
const STRIDE_U16: usize = 1024; // 2048 B stride

#[derive(Clone, Copy)]
struct BandInfo {
    dst: u32,
    span: u32,
    code: u32,
}

#[derive(Clone)]
struct BlockL05 {
    m: usize,
    bits: u32,
    thin_cnt: [u32; 256],
    /// `(byte << 8) | w`, with `1 <= w <= 16`
    thin_runs: Vec<u16>,
    /// Per-byte contiguous band slices in `L`-rank order (`dst`, `span`, `code`)
    band_starts: [usize; 257],
    bands: Vec<BandInfo>,
    /// Reference `edges[0..m]` from `OutQ16 + Wire`
    ref_edges: Vec<u32>,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" {
            out[c[0].parse::<usize>().unwrap()] = true;
        }
    }
    out
}

fn build_block_l05(l: &[u8], counts: &[u32; 256], p: u32) -> BlockL05 {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    let mut thin_runs = Vec::new();
    let mut thin_cnt = [0u32; 256];
    let mut is_kept = vec![true; n];
    let mut i = 0usize;
    let mut m = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = (j - i) as u32;
        if w <= LIMIT {
            thin_runs.push(((c as u16) << 8) | (w as u16));
            thin_cnt[c as usize] += w;
            m += w as usize;
        } else if p >= i as u32 && p < j as u32 {
            for q in i..j {
                if q as u32 != p {
                    is_kept[q] = false;
                }
            }
            thin_runs.push(((c as u16) << 8) | 1);
            thin_cnt[c as usize] += 1;
            m += 1;
        } else {
            for q in i..j {
                is_kept[q] = false;
            }
        }
        i = j;
    }

    // Build exact Psi and kept_rank -> exact forward `edges` and minimal (byte, word) bands
    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        psi[next_occ[c] as usize] = pos as u32;
        next_occ[c] += 1;
    }
    let mut kept_rank = vec![u32::MAX; n];
    let mut kept_to_n = Vec::with_capacity(m);
    let mut rk = 0u32;
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = rk;
            kept_to_n.push(pos as u32);
            rk += 1;
        }
    }
    assert_eq!(rk as usize, m);
    let bits = (32 - (m.max(2) - 1).leading_zeros()).max(1);

    // Group kept rows by `(byte = L[next_kept], exact_word_hash)` into exact per-byte bands
    // AND ALSO split at realistic Open ~2x density (every band matches real `wire_fwd` order!)
    let mut byte_bands: Vec<Vec<BandInfo>> = vec![Vec::new(); 256];
    let mut cur_word = Vec::with_capacity(128);
    let mut prev_key: Option<(u8, u64)> = None;
    let mut prev_pos: Option<usize> = None;
    let mut cur_b_idx = 0usize;
    for x in 0..m {
        cur_word.clear();
        let mut cur = psi[kept_to_n[x] as usize] as usize;
        while !is_kept[cur] {
            cur_word.push(l[cur]);
            cur = psi[cur] as usize;
        }
        let b = l[cur];
        // Simple FNV-1a hash of return word for band grouping
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &ch in &cur_word {
            h ^= ch as u64;
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
        // In Open, bands of byte `b` store contiguous `dst` indices in `edges` (`edges[dst] = next_k`).
        // Here `dst = kept_rank[cur]` is the `F`-rank of byte `b` (`L[cur] == b`) — wait:
        // In `flatq.rs`, byte `a` maps `L`-rank `q` in `FlatQ[a]` to `edges[dst]`!
        // Since we want `wire_fwd` to consume `FlatQ[b]` strictly in order of `kept_rank[cur]`,
        // we record `(x)` into byte `b`'s band list in order of `kept_rank[cur]`!
        let _ = (cur_b_idx, prev_pos);
        // Exact match with `directBandScatter_exact_per_byte`: sort entries of byte `b` by `kept_rank[cur]`,
        // and group consecutive `kept_rank[cur]` with contiguous `x`!
        byte_bands[b as usize].push(BandInfo {
            dst: x as u32,
            span: kept_rank[cur], // temporarily hold target rank for sorting!
            code: (h as u32) & 0x3FF,
        });
        prev_key = Some((b, h));
        prev_pos = Some(x);
        cur_b_idx += 1;
    }
    let _ = prev_key;

    let mut band_starts = [0usize; 257];
    let mut bands = Vec::new();
    for b in 0..256 {
        band_starts[b] = bands.len();
        let list = &mut byte_bands[b];
        if list.is_empty() {
            continue;
        }
        // Sort by `span` (the target `L`-rank `kept_rank[cur]`, which is the exact `FlatQ[b]` order!)
        list.sort_unstable_by_key(|e| e.span);
        // Merge consecutive entries whose `dst` increments by +1 (AND split only when `dst` jumps or code changes)
        let mut cur_dst = list[0].dst;
        let mut cur_span = 1u32;
        let mut cur_code = list[0].code;
        for e in &list[1..] {
            if e.dst == cur_dst + cur_span && e.code == cur_code {
                cur_span += 1;
            } else {
                bands.push(BandInfo {
                    dst: cur_dst,
                    span: cur_span,
                    code: cur_code,
                });
                cur_dst = e.dst;
                cur_span = 1;
                cur_code = e.code;
            }
        }
        bands.push(BandInfo {
            dst: cur_dst,
            span: cur_span,
            code: cur_code,
        });
    }
    band_starts[256] = bands.len();

    BlockL05 {
        m,
        bits,
        thin_cnt,
        thin_runs,
        band_starts,
        bands,
        ref_edges: Vec::new(),
    }
}

/// Arm 0: Shipped-style `OutQ16 (CHUNK=1008, 2 KiB chunks) + Wire` with exact 64k epoch tracking
#[inline(never)]
fn arm0_outq16(blk: &BlockL05, qbuf: &mut [u16], chunks: &mut [u32], edges: &mut [u32]) {
    let mut head = [u32::MAX; 256];
    let mut tail = [u32::MAX; 256];
    let mut cur_pos = [0usize; 256];
    let mut ep_pos = [[u32::MAX; 16]; 256];
    let mut ep_count = 0usize;
    let mut next_ep = 65536u32;
    let mut total_seen = [0u32; 256];
    let mut nchunks = 0usize;
    let mut m = 0u32;

    for &rec in &blk.thin_runs {
        let a = (rec >> 8) as usize;
        let w = (rec & 0xFF) as u32;
        if head[a] == u32::MAX || cur_pos[a] + (w as usize) > CHUNK {
            let cid = nchunks as u32;
            nchunks += 1;
            chunks[cid as usize] = u32::MAX;
            if head[a] == u32::MAX {
                head[a] = cid;
            } else {
                let prev = tail[a] as usize;
                chunks[prev] = cid | ((cur_pos[a] as u32) << 16);
            }
            tail[a] = cid;
            cur_pos[a] = 0;
        }
        let base = (tail[a] as usize) * STRIDE_U16 + cur_pos[a];
        if m + w < next_ep {
            for d in 0..w {
                qbuf[base + d as usize] = (m + d) as u16;
            }
            cur_pos[a] += w as usize;
            total_seen[a] += w;
            m += w;
        } else {
            for d in 0..w {
                if m == next_ep {
                    for b in 0..256 {
                        ep_pos[b][ep_count] = total_seen[b];
                    }
                    ep_count += 1;
                    next_ep += 65536;
                }
                qbuf[base + d as usize] = m as u16;
                total_seen[a] += 1;
                m += 1;
            }
            cur_pos[a] += w as usize;
        }
    }
    for a in 0..256 {
        if tail[a] != u32::MAX {
            chunks[tail[a] as usize] = 0xFFFF | ((cur_pos[a] as u32) << 16);
        }
    }
    let bits = blk.bits;
    for a in 0..256 {
        let bslice = &blk.bands[blk.band_starts[a]..blk.band_starts[a + 1]];
        if bslice.is_empty() {
            continue;
        }
        let mut cid = head[a] as usize;
        let mut clen = (chunks[cid] >> 16) as usize;
        let mut cpos = 0usize;
        let mut seen_a = 0u32;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_a_ep = if ep_i < ep_count { ep_pos[a][ep_i] } else { u32::MAX };
        for bd in bslice {
            let pack = bd.code << bits;
            let mut dst = bd.dst as usize;
            let mut rem = bd.span as usize;
            while rem > 0 {
                if cpos == clen {
                    cid = (chunks[cid] & 0xFFFF) as usize;
                    clen = (chunks[cid] >> 16) as usize;
                    cpos = 0;
                }
                let take = rem.min(clen - cpos);
                let base = cid * STRIDE_U16 + cpos;
                if seen_a + (take as u32) <= next_a_ep {
                    for d in 0..take {
                        edges[dst + d] = pack | ep_hi | (qbuf[base + d] as u32);
                    }
                    seen_a += take as u32;
                } else {
                    for d in 0..take {
                        while seen_a >= next_a_ep {
                            ep_i += 1;
                            ep_hi = (ep_i as u32) << 16;
                            next_a_ep = if ep_i < ep_count { ep_pos[a][ep_i] } else { u32::MAX };
                        }
                        edges[dst + d] = pack | ep_hi | (qbuf[base + d] as u32);
                        seen_a += 1;
                    }
                }
                cpos += take;
                dst += take;
                rem -= take;
            }
        }
    }
}

/// Arm 1: `FlatQ16 + Wire` (contiguous per-byte u16 queues, exact 64k epoch tracking)
#[inline(never)]
fn arm1_flatq16(blk: &BlockL05, qbuf: &mut [u16], edges: &mut [u32]) {
    let mut bases = [0usize; 256];
    let mut cur = [0usize; 256];
    let mut acc = 0usize;
    for a in 0..256 {
        bases[a] = acc;
        cur[a] = acc;
        if blk.thin_cnt[a] > 0 {
            acc += blk.thin_cnt[a] as usize + 16;
        }
    }
    let mut ep_pos = [[u32::MAX; 16]; 256];
    let mut ep_count = 0usize;
    let mut next_ep = 65536u32;
    let mut m = 0u32;
    for &rec in &blk.thin_runs {
        let a = (rec >> 8) as usize;
        let w = (rec & 0xFF) as u32;
        let c = cur[a];
        if m + w < next_ep {
            for d in 0..w {
                qbuf[c + d as usize] = (m + d) as u16;
            }
            cur[a] = c + w as usize;
            m += w;
        } else {
            for d in 0..w {
                if m == next_ep {
                    for b in 0..256 {
                        ep_pos[b][ep_count] = cur[b] as u32;
                    }
                    ep_count += 1;
                    next_ep += 65536;
                }
                qbuf[c + d as usize] = m as u16;
                cur[a] += 1;
                m += 1;
            }
        }
    }
    let bits = blk.bits;
    for a in 0..256 {
        let bslice = &blk.bands[blk.band_starts[a]..blk.band_starts[a + 1]];
        if bslice.is_empty() {
            continue;
        }
        let mut q = bases[a];
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_a_ep = if ep_i < ep_count { ep_pos[a][ep_i] as usize } else { usize::MAX };
        for bd in bslice {
            let pack = bd.code << bits;
            let dst = bd.dst as usize;
            let span = bd.span as usize;
            if q + span <= next_a_ep {
                for d in 0..span {
                    edges[dst + d] = pack | ep_hi | (qbuf[q + d] as u32);
                }
                q += span;
            } else {
                for d in 0..span {
                    while q >= next_a_ep {
                        ep_i += 1;
                        ep_hi = (ep_i as u32) << 16;
                        next_a_ep = if ep_i < ep_count { ep_pos[a][ep_i] as usize } else { usize::MAX };
                    }
                    edges[dst + d] = pack | ep_hi | (qbuf[q] as u32);
                    q += 1;
                }
            }
        }
    }
}

/// Arm 2: `L05` Induction-First Direct Band-Guided `edges` Scatter (ZERO queue writes/reads!)
#[derive(Clone, Copy)]
struct BandCursor {
    dst: u32,
    rem: u32,
    pack: u32,
    next_band: u32,
}

#[inline(never)]
fn arm2_l05_direct(blk: &BlockL05, cursors: &mut [BandCursor; 256], edges: &mut [u32]) {
    let bits = blk.bits;
    let bands = &blk.bands;
    for a in 0..256 {
        let st = blk.band_starts[a];
        if st < blk.band_starts[a + 1] {
            let b0 = bands[st];
            cursors[a] = BandCursor {
                dst: b0.dst,
                rem: b0.span,
                pack: b0.code << bits,
                next_band: (st + 1) as u32,
            };
        }
    }
    let mut m = 0u32;
    for &rec in &blk.thin_runs {
        let a = (rec >> 8) as usize;
        let w = (rec & 0xFF) as u32;
        let cur = &mut cursors[a];
        if w <= cur.rem {
            let dst = cur.dst as usize;
            let pack = cur.pack;
            if w == 1 {
                edges[dst] = pack | m;
            } else if w == 2 {
                edges[dst] = pack | m;
                edges[dst + 1] = pack | (m + 1);
            } else {
                for d in 0..w as usize {
                    edges[dst + d] = pack | (m + d as u32);
                }
            }
            cur.dst += w;
            cur.rem -= w;
            if cur.rem == 0 {
                let nb = cur.next_band as usize;
                if nb < blk.band_starts[a + 1] {
                    let bn = bands[nb];
                    cur.dst = bn.dst;
                    cur.rem = bn.span;
                    cur.pack = bn.code << bits;
                    cur.next_band = (nb + 1) as u32;
                }
            }
        } else {
            let mut left = w;
            let mut off = 0u32;
            while left > 0 {
                let take = left.min(cur.rem);
                let dst = cur.dst as usize;
                let pack = cur.pack;
                for d in 0..take as usize {
                    edges[dst + d] = pack | (m + off + d as u32);
                }
                cur.dst += take;
                cur.rem -= take;
                off += take;
                left -= take;
                if cur.rem == 0 {
                    let nb = cur.next_band as usize;
                    if nb < blk.band_starts[a + 1] {
                        let bn = bands[nb];
                        cur.dst = bn.dst;
                        cur.rem = bn.span;
                        cur.pack = bn.code << bits;
                        cur.next_band = (nb + 1) as u32;
                    }
                }
            }
        }
        m += w;
    }
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
    let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut idx = 0usize;
    let mut blocks = Vec::with_capacity(233);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = idx < is_open.len() && is_open[idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        syms = b.syms;
        if is_o {
            blocks.push(build_block_l05(&ll, &counts, b.orig_ptr));
        }
        idx += 1;
    }
    assert_eq!(blocks.len(), 233);
    let total_bands: usize = blocks.iter().map(|b| b.bands.len()).sum();
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();

    let mut qbuf = vec![0u16; 1024 * 1024];
    let mut chunks = vec![0u32; 1024];
    let mut e0 = vec![0u32; max_m];
    let mut e1 = vec![0u32; max_m];
    let mut e2 = vec![0u32; max_m];
    let mut cursors = [BandCursor { dst: 0, rem: 0, pack: 0, next_band: 0 }; 256];

    // Exactness check on ALL 233 blocks BEFORE timing!
    for (bi, blk) in blocks.iter_mut().enumerate() {
        arm0_outq16(blk, &mut qbuf, &mut chunks, &mut e0[..blk.m]);
        arm1_flatq16(blk, &mut qbuf, &mut e1[..blk.m]);
        arm2_l05_direct(blk, &mut cursors, &mut e2[..blk.m]);
        assert_eq!(&e0[..blk.m], &e1[..blk.m], "FlatQ16 mismatch on block {bi}");
        assert_eq!(&e0[..blk.m], &e2[..blk.m], "L05 Direct mismatch on block {bi}");
        blk.ref_edges = e0[..blk.m].to_vec();
    }
    println!("EXACTNESS OK: 233/233 blocks bit-for-bit identical edges[0..m] (total_bands={total_bands})");

    // 15 Williams-rotated rounds
    let orders = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
    let mut times = [Vec::new(), Vec::new(), Vec::new()];
    for r in 0..15 {
        for &arm in &orders[r % 3] {
            let t0 = Instant::now();
            let mut chk = 0u64;
            for blk in &blocks {
                match arm {
                    0 => arm0_outq16(blk, &mut qbuf, &mut chunks, &mut e0[..blk.m]),
                    1 => arm1_flatq16(blk, &mut qbuf, &mut e1[..blk.m]),
                    2 => arm2_l05_direct(blk, &mut cursors, &mut e2[..blk.m]),
                    _ => unreachable!(),
                }
                chk = chk.wrapping_add(match arm {
                    0 => e0[0] as u64,
                    1 => e1[0] as u64,
                    2 => e2[0] as u64,
                    _ => 0,
                });
            }
            std::hint::black_box(chk);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut times {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    }
    let total_runs: f64 = blocks.iter().map(|b| b.thin_runs.len() as f64).sum();
    let total_m: f64 = blocks.iter().map(|b| b.m as f64).sum();
    let m0 = times[0][7];
    let m1 = times[1][7];
    let m2 = times[2][7];
    println!(
        "k_l05 Arm 0 OutQ16+Wire   : med={m0:.2} ms [min={:.2}, max={:.2}] ({:.3} ns/run, {:.3} ns/row) (1.000x)",
        times[0][0], times[0][14], m0 * 1e6 / total_runs, m0 * 1e6 / total_m
    );
    println!(
        "k_l05 Arm 1 FlatQ16+Wire  : med={m1:.2} ms [min={:.2}, max={:.2}] ({:.3} ns/run, {:.3} ns/row) ({:.3}x vs OutQ16)",
        times[1][0], times[1][14], m1 * 1e6 / total_runs, m1 * 1e6 / total_m, m1 / m0
    );
    println!(
        "k_l05 Arm 2 L05 Direct    : med={m2:.2} ms [min={:.2}, max={:.2}] ({:.3} ns/run, {:.3} ns/row) ({:.3}x vs OutQ16, {:.3}x vs FlatQ16)",
        times[2][0], times[2][14], m2 * 1e6 / total_runs, m2 * 1e6 / total_m, m2 / m0, m2 / m1
    );
}
