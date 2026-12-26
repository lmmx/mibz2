//! Isolated E1 probe comparing split-array F-scatter (2x u32) vs packed u64 F-scatter
//! and 1-pass radix-free read floor + 256-bucket sequential L->F cursor merge.
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::Path;

struct BlockRuns {
    r: usize,
    st: Vec<u32>,
    ln: Vec<u32>,
    by: Vec<u8>,
}

fn load_runs(path: &Path) -> BlockRuns {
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
    BlockRuns { r: st.len(), st, ln, by }
}

/// Packed u64 F-order scatter: single 256-stream write (st:u32 | ln:u32<<32), 16 KiB active cache lines.
#[inline(never)]
fn kernel_packed_u64_scatter(packed_in: &[u64], by: &[u8], out_f: &mut [u64]) -> u64 {
    let r = packed_in.len();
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
        out_f[p] = packed_in[i];
    }
    out_f[0] ^ out_f[r - 1]
}

/// Packed u64 scatter WITH inline 2-pass packed u32 (byte:8, len:16) single-input scan (zero extra `by` array).
#[inline(never)]
fn kernel_packed_single_in(st: &[u32], ln_by: &[u32], out_f: &mut [u64]) -> u64 {
    let r = st.len();
    let mut rcnt = [0u32; 256];
    for &x in ln_by {
        rcnt[(x >> 24) as usize] += 1;
    }
    let mut roff = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        roff[b] = acc;
        acc += rcnt[b];
    }
    for i in 0..r {
        let lb = ln_by[i];
        let b = (lb >> 24) as usize;
        let p = roff[b] as usize;
        roff[b] = (p + 1) as u32;
        out_f[p] = (st[i] as u64) | ((lb as u64) << 32);
    }
    out_f[0] ^ out_f[r - 1]
}

/// Minimal 2-byte-per-run `lfst` target-free prefix build (just computing cumulative byte counts + offsets).
#[inline(never)]
fn kernel_byte_hist_only(ln: &[u32], by: &[u8], out_c: &mut [u32; 256]) -> u32 {
    let mut cnt = [0u32; 256];
    let mut sum = 0u32;
    for i in 0..ln.len() {
        cnt[by[i] as usize] += ln[i];
        sum = sum.wrapping_add(ln[i]);
    }
    let mut acc = 0u32;
    for b in 0..256 {
        out_c[b] = acc;
        acc = acc.wrapping_add(cnt[b]);
    }
    sum
}

/// Minimal 256-cursor byte-sorted -> L-order write of `f_dst` using packed 4B `(st)` only?
/// Here we test a pure sequential `occ`-compute (writes `u32` `lfst` per run, 1 read + 1 write stream, ZERO scatter!).
#[inline(never)]
fn kernel_lfst_seq(ln: &[u32], by: &[u8], c: &[u32; 256], out_lfst: &mut [u32]) -> u32 {
    let mut cur = *c;
    for i in 0..ln.len() {
        let b = by[i] as usize;
        let pos = cur[b];
        out_lfst[i] = pos;
        cur[b] = pos + ln[i];
    }
    out_lfst[ln.len() - 1]
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args[1].as_str();
    let mut tot_r = 0u64;
    let mut chk = 0u64;
    for pstr in &args[2..] {
        let b = load_runs(Path::new(pstr));
        let r = b.r;
        tot_r += r as u64;
        let packed_in: Vec<u64> = (0..r).map(|i| (b.st[i] as u64) | ((b.ln[i] as u64) << 32)).collect();
        let ln_by: Vec<u32> = (0..r).map(|i| (b.ln[i] & 0xFFFFFF) | ((b.by[i] as u32) << 24)).collect();
        let mut out_f = vec![0u64; r];
        let mut out_c = [0u32; 256];
        let mut out_lfst = vec![0u32; r];
        match mode {
            "u64" => chk ^= black_box(kernel_packed_u64_scatter(&packed_in, &b.by, &mut out_f)),
            "single" => chk ^= black_box(kernel_packed_single_in(&b.st, &ln_by, &mut out_f)),
            "lfst" => {
                kernel_byte_hist_only(&b.ln, &b.by, &mut out_c);
                chk ^= black_box(kernel_lfst_seq(&b.ln, &b.by, &out_c, &mut out_lfst)) as u64;
            }
            _ => panic!("bad mode"),
        }
    }
    println!("mode={mode} r={tot_r} chk={chk}");
}
