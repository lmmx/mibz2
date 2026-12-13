//! Universal bit-31 `Psi^4(Q)`-tagged 12-lane backward `LF` direct-to-final-output decoder (`B1`),
//! paired with its exact matched control `B0` (identical 12-lane backward `LF` walk + AVX2 `unrle`).
//!
//! Single random load of `P[cur[l]]` per step (checks `STOP_BIT` on the SAME already-loaded word),
//! writing into per-lane 4 KiB L1d slabs before flushing to segment buffers.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use crate::psi4::Psi4Result;
use mibz2::{rle::unrle, Kernels};

const COUNT_BIT: u32 = 1 << 31;
const STOP_BIT: u32 = 1 << 30;
const ROW_MASK: u32 = 0x000F_FFFF;

const LANES: usize = 12;
const SLAB: usize = 4096;
const SEG_MIN_N: usize = 4096;

pub struct SegDirectScratch {
    pub p: Vec<u32>,
    seg_bufs: Vec<Vec<u8>>,
    slabs: Box<[[u8; SLAB]; LANES]>,
    pre: Vec<u8>,
}

impl Default for SegDirectScratch {
    fn default() -> Self {
        Self {
            p: Vec::new(),
            seg_bufs: (0..LANES).map(|_| Vec::new()).collect(),
            slabs: vec![[0u8; SLAB]; LANES].into_boxed_slice().try_into().unwrap(),
            pre: Vec::new(),
        }
    }
}

/// Fill `P[i] = L[i] | (LF(i) << 8)` sequentially from `runs::front` records.
/// If `tag_sites` is true, tags `COUNT_BIT` (bit 31) on `P[Psi(q)]` for every `q in psi4.sites`.
pub fn fill_lf(records: &[u16], col: &[u32; 257], n: usize, psi4: Option<&Psi4Result>, p: &mut Vec<u32>) {
    p.clear();
    p.resize(n, 0);
    if n == 0 {
        return;
    }

    let mut site_bucket_mask = [0u64; 4];
    let has_sites = if let Some(p4) = psi4 {
        for s in &p4.sites {
            let y = s.count as usize;
            site_bucket_mask[y >> 6] |= 1u64 << (y & 63);
        }
        !p4.sites.is_empty()
    } else {
        false
    };

    let mut cur = [0u32; 256];
    cur.copy_from_slice(&col[..256]);
    let mut pos = 0usize;

    for &rec in records {
        let a = (rec >> 8) as usize;
        let len = (rec & 0xFF) as usize;
        let to = cur[a];
        cur[a] = to + len as u32;

        let mut entry = (a as u32) | (to << 8);
        for slot in &mut p[pos..pos + len] {
            *slot = entry;
            entry += 256;
        }

        if has_sites && (site_bucket_mask[a >> 6] & (1u64 << (a & 63))) != 0 {
            let sites = &psi4.unwrap().sites;
            let end_f = to + len as u32;
            let mut idx = sites.partition_point(|s| s.row < to);
            while idx < sites.len() && sites[idx].row < end_f {
                let q = sites[idx].row;
                let psi_q = pos + (q - to) as usize;
                p[psi_q] |= COUNT_BIT;
                idx += 1;
            }
        }
        pos += len;
    }
    debug_assert_eq!(pos, n);
}

fn walk_direct_1lane(p: &[u32], orig_ptr: u32, psi4: &Psi4Result, out: &mut Vec<u8>, k: Kernels) {
    let n = psi4.n;
    out.clear();
    if n == 0 {
        return;
    }
    if let Some(exact_len) = psi4.exact_len {
        out.resize(exact_len, 0);
        let mut wp = exact_len;
        let mut cur = orig_ptr as usize;
        for _ in 0..n {
            let w = p[cur];
            let prev = ((w >> 8) & ROW_MASK) as usize;
            if (w & COUNT_BIT) == 0 {
                wp -= 1;
                out[wp] = (w & 0xFF) as u8;
            } else {
                let count = (w & 0xFF) as usize;
                let rep = (p[prev] & 0xFF) as u8;
                wp -= count;
                out[wp..wp + count].fill(rep);
            }
            cur = prev;
        }
        debug_assert_eq!(wp, 0);
    } else {
        let mut raw = vec![0u8; n];
        let mut cur = orig_ptr as usize;
        for i in (0..n).rev() {
            let w = p[cur];
            raw[i] = (w & 0xFF) as u8;
            cur = ((w >> 8) & ROW_MASK) as usize;
        }
        unrle(&raw, out, k).unwrap();
    }
}

/// Core 12-lane lockstep backward `LF` walk (single random `P[cur[l]]` load per step, 4 KiB L1d slabs).
/// When `EXPAND == true`, expands `COUNT_BIT` inline into `exact_len`; when `EXPAND == false`, writes `n` pre-RLE1 bytes.
fn run_12lane_core<const EXPAND: bool>(
    p: &mut [u32],
    orig_ptr: u32,
    n: usize,
    target_len: usize,
    seg_bufs: &mut [Vec<u8>],
    slabs: &mut [[u8; SLAB]; LANES],
    out: &mut Vec<u8>,
) -> bool {
    let mut starts = [0usize; LANES];
    starts[0] = orig_ptr as usize;
    let step = n / LANES;
    for l in 1..LANES {
        let mut cand = (orig_ptr as usize + l * step) % n;
        while starts[..l].contains(&cand) {
            cand = (cand + 1) % n;
        }
        starts[l] = cand;
    }

    for &s in &starts {
        p[s] |= STOP_BIT;
    }

    for b in &mut seg_bufs[..LANES] {
        b.clear();
        b.reserve(target_len / LANES + 1024);
    }

    let mut cur = starts;
    let mut slab_pos = [0usize; LANES];
    let mut done = [false; LANES];
    let mut end_anchor = [0usize; LANES];
    let mut active = LANES;
    let mut steps = 0usize;

    // Step 0 (unconditional for all 12 lanes; starts[l] has STOP_BIT set).
    for l in 0..LANES {
        let w = p[cur[l]];
        let prev = ((w >> 8) & ROW_MASK) as usize;
        if EXPAND && (w & COUNT_BIT) != 0 {
            let count = (w & 0xFF) as usize;
            let rep = (p[prev] & 0xFF) as u8;
            if count > 0 {
                slabs[l][0..count].fill(rep);
                slab_pos[l] = count;
            }
        } else {
            slabs[l][0] = (w & 0xFF) as u8;
            slab_pos[l] = 1;
        }
        cur[l] = prev;
    }
    steps += LANES;

    // Main loop: ALL 12 lanes active fast path (zero `done[l]` checks while `active == LANES`!).
    let mut ok = true;
    while active == LANES {
        for l in 0..LANES {
            let idx = cur[l];
            let w = p[idx];
            if (w & STOP_BIT) != 0 {
                seg_bufs[l].extend_from_slice(&slabs[l][..slab_pos[l]]);
                slab_pos[l] = 0;
                done[l] = true;
                active -= 1;
                end_anchor[l] = starts.iter().position(|&s| s == idx).unwrap();
                continue;
            }
            let prev = ((w >> 8) & ROW_MASK) as usize;
            if !EXPAND || (w & COUNT_BIT) == 0 {
                let sp = slab_pos[l];
                slabs[l][sp] = (w & 0xFF) as u8;
                let sp1 = sp + 1;
                if sp1 == SLAB {
                    seg_bufs[l].extend_from_slice(&slabs[l][..]);
                    slab_pos[l] = 0;
                } else {
                    slab_pos[l] = sp1;
                }
            } else {
                let count = (w & 0xFF) as usize;
                let rep = (p[prev] & 0xFF) as u8;
                if count > 0 {
                    let sp = slab_pos[l];
                    if sp + count < SLAB {
                        slabs[l][sp..sp + count].fill(rep);
                        slab_pos[l] = sp + count;
                    } else {
                        seg_bufs[l].extend_from_slice(&slabs[l][..sp]);
                        slab_pos[l] = 0;
                        seg_bufs[l].resize(seg_bufs[l].len() + count, rep);
                    }
                }
            }
            cur[l] = prev;
            steps += 1;
        }
        if steps > n + LANES {
            ok = false;
            break;
        }
    }

    // Drain remaining active lanes.
    while ok && active > 0 {
        for l in 0..LANES {
            if done[l] {
                continue;
            }
            let idx = cur[l];
            let w = p[idx];
            if (w & STOP_BIT) != 0 {
                seg_bufs[l].extend_from_slice(&slabs[l][..slab_pos[l]]);
                slab_pos[l] = 0;
                done[l] = true;
                active -= 1;
                end_anchor[l] = starts.iter().position(|&s| s == idx).unwrap();
                continue;
            }
            let prev = ((w >> 8) & ROW_MASK) as usize;
            if !EXPAND || (w & COUNT_BIT) == 0 {
                let sp = slab_pos[l];
                slabs[l][sp] = (w & 0xFF) as u8;
                let sp1 = sp + 1;
                if sp1 == SLAB {
                    seg_bufs[l].extend_from_slice(&slabs[l][..]);
                    slab_pos[l] = 0;
                } else {
                    slab_pos[l] = sp1;
                }
            } else {
                let count = (w & 0xFF) as usize;
                let rep = (p[prev] & 0xFF) as u8;
                if count > 0 {
                    let sp = slab_pos[l];
                    if sp + count < SLAB {
                        slabs[l][sp..sp + count].fill(rep);
                        slab_pos[l] = sp + count;
                    } else {
                        seg_bufs[l].extend_from_slice(&slabs[l][..sp]);
                        slab_pos[l] = 0;
                        seg_bufs[l].resize(seg_bufs[l].len() + count, rep);
                    }
                }
            }
            cur[l] = prev;
            steps += 1;
            if steps > n {
                ok = false;
                break;
            }
        }
    }

    for &s in &starts {
        p[s] &= !STOP_BIT;
    }

    if !ok || steps != n {
        return false;
    }

    let mut chain = [0usize; LANES];
    let mut c = 0usize;
    let mut total_bytes = 0usize;
    for slot in &mut chain {
        *slot = c;
        total_bytes += seg_bufs[c].len();
        c = end_anchor[c];
    }
    if c != 0 || total_bytes != target_len {
        return false;
    }

    out.resize(target_len, 0);
    let mut wp = target_len;
    for &seg in &chain {
        let src = &seg_bufs[seg];
        wp -= src.len();
        let dst = &mut out[wp..wp + src.len()];
        for (d, &s) in dst.iter_mut().rev().zip(src.iter()) {
            *d = s;
        }
    }
    debug_assert_eq!(wp, 0);
    true
}

/// Arm B1: Universal bit-31 `Psi^4(Q)`-tagged 12-lane backward `LF` direct-to-final-output.
pub fn decode_direct_12lane(
    records: &[u16],
    orig_ptr: u32,
    psi4: &Psi4Result,
    scratch: &mut SegDirectScratch,
    out: &mut Vec<u8>,
    k: Kernels,
) {
    fill_lf(records, &psi4.col, psi4.n, Some(psi4), &mut scratch.p);
    let Some(exact_len) = psi4.exact_len else {
        walk_direct_1lane(&scratch.p, orig_ptr, psi4, out, k);
        return;
    };
    if psi4.n < SEG_MIN_N {
        walk_direct_1lane(&scratch.p, orig_ptr, psi4, out, k);
        return;
    }
    if !run_12lane_core::<true>(
        &mut scratch.p,
        orig_ptr,
        psi4.n,
        exact_len,
        &mut scratch.seg_bufs,
        &mut scratch.slabs,
        out,
    ) {
        walk_direct_1lane(&scratch.p, orig_ptr, psi4, out, k);
    }
}

/// Matched control B0: Exact same 12-lane backward `LF` walk WITHOUT `Psi^4(Q)` -> dense AVX2 `unrle`.
pub fn decode_unrle_12lane(
    records: &[u16],
    orig_ptr: u32,
    scratch: &mut SegDirectScratch,
    out: &mut Vec<u8>,
    k: Kernels,
) {
    let mut counts = [0u32; 256];
    let mut n = 0usize;
    for &rec in records {
        let a = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        counts[a] += len;
        n += len as usize;
    }
    let mut col = [0u32; 257];
    for a in 0..256 {
        col[a + 1] = col[a] + counts[a];
    }

    fill_lf(records, &col, n, None, &mut scratch.p);
    scratch.pre.clear();
    if n >= SEG_MIN_N {
        if !run_12lane_core::<false>(
            &mut scratch.p,
            orig_ptr,
            n,
            n,
            &mut scratch.seg_bufs,
            &mut scratch.slabs,
            &mut scratch.pre,
        ) {
            scratch.pre.resize(n, 0);
            let mut cur = orig_ptr as usize;
            for i in (0..n).rev() {
                let w = scratch.p[cur];
                scratch.pre[i] = (w & 0xFF) as u8;
                cur = ((w >> 8) & ROW_MASK) as usize;
            }
        }
    } else if n > 0 {
        scratch.pre.resize(n, 0);
        let mut cur = orig_ptr as usize;
        for i in (0..n).rev() {
            let w = scratch.p[cur];
            scratch.pre[i] = (w & 0xFF) as u8;
            cur = ((w >> 8) & ROW_MASK) as usize;
        }
    }
    out.clear();
    unrle(&scratch.pre, out, k).unwrap();
}
