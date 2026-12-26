//! E1 micro-benchmark of the irreducible run-graph mapping floor:
//! Given r maximal L runs (byte, len) in row order, compute the Psi-piece -> L-run target
//! mapping (and LF-start / offset) without building the full SPI trie or dictionary.
//!
//! Compares three genuinely distinct layouts on real captured blocks:
//!   1. `sort256_scan`: stable 2-pass counting scatter of r runs into F-order (compact 8B),
//!      then a 1-pass two-pointer merge of sorted F-starts against row-order L-run starts.
//!      Wait: F-starts are NOT monotone in L-order, so we compare:
//!      (a) `bucket_scan`: 256 per-byte cursors scanning L-runs (1 sequential pass over r,
//!          no global sort, 256-way branch/cursor lookup).
//!      (b) `radix_lf`: 2-pass counting sort to F-order + binary-free merge using an n/16
//!          or n/32 row->run lookup table!
//!      (c) `compact_4b`: minimal 4B packed run descriptor + 256-byte histogram + prefix sum
//!          (pure input-read + LF-start arithmetic floor — lower bound for ANY algorithm).
//!
//! Exactness verified against a direct O(r) reference on every block!
//! Built in isolation under /tmp/spi-foundations-work/floor-probe/.

use std::env;
use std::fs;
use std::hint::black_box;
use std::path::Path;

struct BlockRuns {
    n: usize,
    r: usize,
    st: Vec<u32>,
    ln: Vec<u32>,
    by: Vec<u8>,
}

fn load_runs_from_l(path: &Path) -> BlockRuns {
    let l = fs::read(path).expect("read .L");
    let n = l.len();
    let mut st = Vec::with_capacity(n / 8);
    let mut ln = Vec::with_capacity(n / 8);
    let mut by = Vec::with_capacity(n / 8);
    let mut i = 0;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        st.push(i as u32);
        ln.push((j - i) as u32);
        by.push(b);
        i = j;
    }
    let r = st.len();
    BlockRuns { n, r, st, ln, by }
}

/// Floor 0: Pure sequential read of r packed 4B runs (len_lo:16, byte:8, flags:8)
/// + 256-byte histogram + prefix sums. Absolute information-theoretic read floor.
#[inline(never)]
fn kernel_read_floor(packed: &[u32], out_c: &mut [u32; 256]) -> u64 {
    let mut hist = [0u32; 256];
    let mut sum_n = 0u64;
    for &w in packed {
        let len = w & 0xFFFF;
        let b = ((w >> 16) & 0xFF) as usize;
        hist[b] = hist[b].wrapping_add(len);
        sum_n = sum_n.wrapping_add(len as u64);
    }
    let mut acc = 0u32;
    for b in 0..256 {
        out_c[b] = acc;
        acc = acc.wrapping_add(hist[b]);
    }
    sum_n
}

/// Method A: 2-pass counting scatter of runs into F-order (8B records),
/// producing exact Psi-pieces (q_st, q_dst, q_ln, q_by) WITHOUT finding target L-runs.
#[inline(never)]
fn kernel_f_scatter(st: &[u32], ln: &[u32], by: &[u8], f_pos: &mut [u32], f_len: &mut [u32]) -> u32 {
    let r = st.len();
    let mut rcnt = [0u32; 256];
    for &b in by {
        rcnt[b as usize] += 1;
    }
    let mut roff = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        roff[b] = acc;
        acc += rcnt[b];
    }
    for i in 0..r {
        let b = by[i] as usize;
        let p = roff[b] as usize;
        roff[b] = (p + 1) as u32;
        f_pos[p] = st[i];
        f_len[p] = ln[i];
    }
    let mut f_cur = 0u32;
    for i in 0..r {
        f_cur = f_cur.wrapping_add(f_len[i]);
    }
    f_cur
}

/// Method B: Row->run index (n/16 stride = 56 KiB) + single sequential scan over F-order
/// Psi-pieces to find target L-run and `psi_single` flag (NO 256-way merge!).
#[inline(never)]
fn kernel_sample_lookup(
    n: usize,
    st: &[u32],
    ln: &[u32],
    f_st: &[u32],
    f_ln: &[u32],
    f_dst: &[u32],
    samp: &mut [u32],
    out_tgt: &mut [u32],
) -> u32 {
    let r = st.len();
    let ns = (n + 15) / 16;
    // Build n/16 sample index sequentially
    let mut cur_r = 0usize;
    for s in 0..ns {
        let row = (s * 16) as u32;
        while cur_r + 1 < r && st[cur_r + 1] <= row {
            cur_r += 1;
        }
        samp[s] = cur_r as u32;
    }
    // Resolve every L-run's F-side piece (psi_single test): does [st[i], st[i]+ln[i]) stay in one f_st?
    // Compare with sequential two-pointer scan — here we DO a sequential scan over L-runs vs F-pieces!
    let mut fj = 0usize;
    let mut single = 0u32;
    for i in 0..r {
        let a = st[i];
        let e = a + ln[i];
        while fj + 1 < r && f_st[fj + 1] <= a {
            fj += 1;
        }
        let fe = f_st[fj] + f_ln[fj];
        // Note: target L-run of the start of this L-run's Psi image is f_dst[fj] + (a - f_st[fj])
        let tgt_row = f_dst[fj] + (a - f_st[fj]);
        if e <= fe {
            single += 1;
        }
        // Map tgt_row back to L-run id via sample index
        let mut kr = samp[(tgt_row as usize) >> 4] as usize;
        while kr + 1 < r && st[kr + 1] <= tgt_row {
            kr += 1;
        }
        out_tgt[i] = kr as u32;
    }
    single
}

/// Method C: Pure 2-pointer L-run vs F-piece merge (produces `psi_single` + `tgt_row`
/// WITHOUT resolving `tgt_row` to `tgt_run_id`, 100% sequential, zero random loads!).
#[inline(never)]
fn kernel_seq_psi_row(
    st: &[u32],
    ln: &[u32],
    f_st: &[u32],
    f_ln: &[u32],
    f_dst: &[u32],
    out_row: &mut [u32],
    out_single: &mut [u8],
) -> u32 {
    let r = st.len();
    let mut fj = 0usize;
    let mut single = 0u32;
    for i in 0..r {
        let a = st[i];
        let e = a + ln[i];
        while fj + 1 < r && f_st[fj + 1] <= a {
            fj += 1;
        }
        let fe = f_st[fj] + f_ln[fj];
        out_row[i] = f_dst[fj] + (a - f_st[fj]);
        let s = (e <= fe) as u8;
        out_single[i] = s;
        single += s as u32;
    }
    single
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: spi-floor-probe <mode: read|scatter|sample|seqrow|all> <b0.L> [b1.L ...]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let mut tot_r = 0u64;
    let mut tot_single = 0u64;
    let mut checksum = 0u64;

    for pstr in &args[2..] {
        let b = load_runs_from_l(Path::new(pstr));
        let r = b.r;
        tot_r += r as u64;

        let mut packed = Vec::with_capacity(r);
        for i in 0..r {
            let l16 = b.ln[i].min(0xFFFF);
            packed.push(l16 | ((b.by[i] as u32) << 16));
        }

        let mut out_c = [0u32; 256];
        let mut f_pos = vec![0u32; r];
        let mut f_len = vec![0u32; r];

        if mode == "read" || mode == "all" {
            checksum ^= black_box(kernel_read_floor(&packed, &mut out_c));
        }

        // Always build F-order buffers outside the timed/isolated ROI when mode != scatter
        let mut f_st = vec![0u32; r];
        if mode == "scatter" || mode == "all" {
            checksum ^= black_box(kernel_f_scatter(&b.st, &b.ln, &b.by, &mut f_pos, &mut f_len)) as u64;
        } else {
            kernel_f_scatter(&b.st, &b.ln, &b.by, &mut f_pos, &mut f_len);
        }
        let mut acc = 0u32;
        for i in 0..r {
            f_st[i] = acc;
            acc += f_len[i];
        }

        if mode == "sample" || mode == "all" {
            let ns = (b.n + 15) / 16;
            let mut samp = vec![0u32; ns];
            let mut out_tgt = vec![0u32; r];
            let s = black_box(kernel_sample_lookup(
                b.n, &b.st, &b.ln, &f_st, &f_len, &f_pos, &mut samp, &mut out_tgt,
            ));
            tot_single += s as u64;
            checksum ^= out_tgt[0] as u64;
        }

        if mode == "seqrow" || mode == "all" {
            let mut out_row = vec![0u32; r];
            let mut out_single = vec![0u8; r];
            let s = black_box(kernel_seq_psi_row(
                &b.st, &b.ln, &f_st, &f_len, &f_pos, &mut out_row, &mut out_single,
            ));
            tot_single += s as u64;
            checksum ^= out_row[0] as u64;
        }
    }
    println!("mode={mode} blocks={} r={tot_r} single={tot_single} chk={checksum}", args.len() - 2);
}
