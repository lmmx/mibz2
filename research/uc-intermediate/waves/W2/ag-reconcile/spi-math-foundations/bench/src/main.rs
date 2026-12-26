//! Minimal E1 floor benchmark for SPI structural reduction:
//!   1. `merge_compact`: two-pointer merge of L-runs and F-runs (`flist` already sorted by byte),
//!      writing a single 4B/run `next_run[k]` (or sentinel `MULTI`) + degree flags (`in1_out1`).
//!      No `ehi`/`erec` edge list allocated on the single-run path!
//!   2. `chase_chains_12`: 12-lane interleaved walk of all maximal `both1_nonsep` unary chains
//!      starting from the `0.27 r` chain heads (counting exact hops and XOR-folding target run IDs
//!      to prevent dead-code elimination).
//!   3. `merge_deg_only`: pure lower-bound merge that does NOT even write `next_run` (computes
//!      only the `n_ref` intersection count and `single` count).
//!
//! Strictly safe Rust. Input: captured `.L` file only (TRAIN blocks).

use std::env;
use std::fs;

#[derive(Clone)]
struct Front {
    r: usize,
    rows: Vec<u32>,  // (len << 8) | byte
    flist: Vec<u64>, // k | (st << 20) | (len << 40)
    fb: [u32; 257],
}

fn build_front(l: &[u8]) -> Front {
    let n = l.len();
    let mut rows = Vec::with_capacity(n / 8);
    let mut rc = [0u32; 256];
    let mut i = 0;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        rows.push(((j - i) as u32) << 8 | b as u32);
        rc[b as usize] += 1;
        i = j;
    }
    let r = rows.len();
    let mut fb = [0u32; 257];
    let mut acc = 0u32;
    for c in 0..256 {
        fb[c] = acc;
        acc += rc[c];
    }
    fb[256] = acc;
    let mut pos = [0u32; 256];
    pos.copy_from_slice(&fb[..256]);
    let mut flist = vec![0u64; r];
    let mut st = 0u64;
    for (k, &w) in rows.iter().enumerate() {
        let b = (w & 0xFF) as usize;
        let len = (w >> 8) as u64;
        flist[pos[b] as usize] = k as u64 | (st << 20) | (len << 40);
        pos[b] += 1;
        st += len;
    }
    Front { r, rows, flist, fb }
}

const MULTI: u32 = 0xFFFF_FFFF;
const FLAG_IN_MULTI: u32 = 1 << 31;
const FLAG_SEP: u32 = 1 << 30;
const FLAG_HAS_PRED_BOTH1: u32 = 1 << 29;
const ID_MASK: u32 = (1 << 29) - 1;

#[inline(never)]
fn merge_deg_only(fr: &Front) -> (u64, u64) {
    let r = fr.r;
    let mut li = 0usize;
    let mut fi = 0usize;
    let mut le = (fr.rows[0] >> 8) as u64;
    let mut fe = fr.flist[0] >> 40;
    let mut n_ref = 0u64;
    let mut eq_hits = 0u64;
    while li < r && fi < r {
        n_ref += 1;
        if le < fe {
            li += 1;
            if li < r {
                le += (fr.rows[li] >> 8) as u64;
            }
        } else if fe < le {
            fi += 1;
            if fi < r {
                fe += fr.flist[fi] >> 40;
            }
        } else {
            eq_hits += 1;
            li += 1;
            fi += 1;
            if li < r {
                le += (fr.rows[li] >> 8) as u64;
            }
            if fi < r {
                fe += fr.flist[fi] >> 40;
            }
        }
    }
    (n_ref, eq_hits)
}

#[inline(never)]
fn merge_compact(fr: &Front, sep: u8, nxt: &mut [u32]) -> usize {
    let r = fr.r;
    nxt.fill(0);
    let mut li = 0usize;
    let mut fi = 0usize;
    let mut ls = 0u64;
    let mut le = (fr.rows[0] >> 8) as u64;
    let mut fs = 0u64;
    let mut fv = fr.flist[0];
    let mut fe = fv >> 40;
    let mut cur_out_cnt = 0u32;
    let mut multi_runs = 0usize;
    let mut f_in_cnt = 0u32;
    let mut fk = (fv & 0xFFFFF) as u32;
    while li < r && fi < r {
        cur_out_cnt += 1;
        f_in_cnt += 1;
        if le < fe {
            if cur_out_cnt == 1 {
                let mut v = fk;
                if (fr.rows[li] & 0xFF) as u8 == sep {
                    v |= FLAG_SEP;
                }
                nxt[li] |= v;
            } else {
                nxt[li] = MULTI;
                multi_runs += 1;
            }
            li += 1;
            cur_out_cnt = 0;
            if li < r {
                ls = le;
                le = ls + (fr.rows[li] >> 8) as u64;
            }
        } else if fe < le {
            if f_in_cnt > 1 {
                nxt[fk as usize] |= FLAG_IN_MULTI;
            }
            fi += 1;
            f_in_cnt = 0;
            if fi < r {
                fs = fe;
                fv = fr.flist[fi];
                fe = fs + (fv >> 40);
                fk = (fv & 0xFFFFF) as u32;
            }
        } else {
            if cur_out_cnt == 1 {
                let mut v = fk;
                if (fr.rows[li] & 0xFF) as u8 == sep {
                    v |= FLAG_SEP;
                }
                nxt[li] |= v;
            } else {
                nxt[li] = MULTI;
                multi_runs += 1;
            }
            if f_in_cnt > 1 {
                nxt[fk as usize] |= FLAG_IN_MULTI;
            }
            li += 1;
            fi += 1;
            cur_out_cnt = 0;
            f_in_cnt = 0;
            if li < r {
                ls = le;
                le = ls + (fr.rows[li] >> 8) as u64;
            }
            if fi < r {
                fs = fe;
                fv = fr.flist[fi];
                fe = fs + (fv >> 40);
                fk = (fv & 0xFFFFF) as u32;
            }
        }
    }
    multi_runs
}

#[inline(never)]
fn collect_chain_heads(nxt: &mut [u32], heads: &mut Vec<u32>) -> usize {
    let r = nxt.len();
    for k in 0..r {
        let v = nxt[k];
        if v != MULTI && (v & (FLAG_IN_MULTI | FLAG_SEP)) == 0 {
            let t = (v & ID_MASK) as usize;
            if t < r {
                nxt[t] |= FLAG_HAS_PRED_BOTH1;
            }
        }
    }
    heads.clear();
    let mut both1 = 0usize;
    for k in 0..r {
        let v = nxt[k];
        if v != MULTI && (v & (FLAG_IN_MULTI | FLAG_SEP)) == 0 {
            both1 += 1;
            if (v & FLAG_HAS_PRED_BOTH1) == 0 {
                heads.push(k as u32);
            }
        }
    }
    both1
}

#[inline(never)]
fn chase_chains_12(nxt: &[u32], heads: &[u32]) -> (u64, u64) {
    let mut lanes = [0u32; 12];
    let mut active = [false; 12];
    let mut hi = 0usize;
    let mut alive = 0usize;
    for l in 0..12 {
        if hi < heads.len() {
            lanes[l] = heads[hi];
            active[l] = true;
            hi += 1;
            alive += 1;
        }
    }
    let mut hops = 0u64;
    let mut checksum = 0u64;
    while alive > 0 {
        for l in 0..12 {
            if active[l] {
                let cur = lanes[l];
                let v = nxt[cur as usize];
                if v != MULTI && (v & (FLAG_IN_MULTI | FLAG_SEP)) == 0 {
                    lanes[l] = v & ID_MASK;
                    hops += 1;
                } else {
                    checksum ^= cur as u64;
                    if hi < heads.len() {
                        lanes[l] = heads[hi];
                        hi += 1;
                    } else {
                        active[l] = false;
                        alive -= 1;
                    }
                }
            }
        }
    }
    (hops, checksum)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let data_dir = env::var("UC_DATA").unwrap_or_else(|_| "/tmp/uc-work/data".to_string());
    let mut tot_r = 0u64;
    let mut tot_nref = 0u64;
    let mut tot_both1 = 0u64;
    let mut tot_heads = 0u64;
    let mut tot_hops = 0u64;
    let mut chk = 0u64;
    let mut nxt = Vec::new();
    let mut heads = Vec::new();
    for id_s in args.iter().skip(2) {
        let id: usize = id_s.parse().expect("block id");
        assert!(id < 117, "TRAIN only");
        let l = fs::read(format!("{}/x1/b{:04}.L", data_dir, id)).expect("L");
        let fr = build_front(&l);
        tot_r += fr.r as u64;
        if mode == "deg" || mode == "all" {
            let (nr, eq) = merge_deg_only(&fr);
            tot_nref += nr;
            chk ^= eq;
        }
        if mode == "compact" || mode == "chains" || mode == "all" {
            nxt.resize(fr.r, 0);
            let m = merge_compact(&fr, b',', &mut nxt);
            chk ^= m as u64;
            if mode == "chains" || mode == "all" {
                let b1 = collect_chain_heads(&mut nxt, &mut heads);
                tot_both1 += b1 as u64;
                tot_heads += heads.len() as u64;
                let (hp, c) = chase_chains_12(&nxt, &heads);
                tot_hops += hp;
                chk ^= c;
            }
        }
    }
    println!(
        "mode={} r={} n_ref={} both1={} heads={} hops={} chk={}",
        mode, tot_r, tot_nref, tot_both1, tot_heads, tot_hops, chk
    );
}
