#![forbid(unsafe_code)]

use crate::csrf::{CsrfError, CsrfWorker};
use mibz2::{crc, Kernels};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Exact constructive anatomy of one block under `island-loans-i9`'s `Lap::pairs(8, 8)` + `Tape::from(&l, 2)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockAnatomy {
    pub block_idx: usize,
    pub raw_len: usize,
    pub expanded_len: usize,
    pub open_admitted: bool,
    pub literal_island_bytes: usize,
    pub literal_island_count: usize,
    pub literal_island_ops: usize,
    pub excursion_expanded_bytes: usize,
    pub excursion_unique_bytes: usize,
    pub excursion_occurrences: usize,
    pub excursion_unique_count: usize,
    pub excursion_ops: usize,
    pub pool_bytes: usize,
    pub total_ops: usize,
    pub count_candidates: usize,
    pub accepted_counts: usize,
}

/// Dissect one block's exact `island-loans-i9` programme anatomy (from `lap.rs`/`tape.rs`/`cursor.rs`).
pub fn analyze_block_anatomy(
    block_idx: usize,
    l_col: &[u8],
    counts: [u32; 256],
    orig_ptr: usize,
    open_admitted: bool,
    cand_count: usize,
) -> (
    BlockAnatomy,
    Vec<u8>,
    Vec<u32>,
    Vec<(u32, u32)>,
    Duration,
    Duration,
    Duration,
) {
    let t_lap = Instant::now();
    let mut c = counts;
    let mut sum = 0u32;
    for x in &mut c {
        let n = *x;
        *x = sum;
        sum += n;
    }
    let n = l_col.len();
    let mut f = vec![(0u32, 0u32, 0u8); n];
    let mut i = 0usize;
    while i < n {
        let a = l_col[i];
        let mut j = i + 1;
        while j < n && l_col[j] == a {
            j += 1;
        }
        let r = &mut c[a as usize];
        let w = (j - i) as u32;
        for row in &mut f[i..j] {
            *row = (*r, w, a);
            *r += 1;
        }
        i = j;
    }
    let mut bytes = vec![0u8; n];
    let mut widths = vec![0u32; n];
    let mut p = orig_ptr;
    for idx in (0..n).rev() {
        let (q, w, a) = f[p];
        p = q as usize;
        bytes[idx] = a;
        widths[idx] = w;
    }
    let d_lap = t_lap.elapsed();

    // Build exact island-loans-i9 Tape (h = 8, min = 8) while tracking literal vs excursion split.
    let t_tape = Instant::now();
    let mut pool = Vec::<u8>::new();
    let mut ops = Vec::<u32>::new();
    let mut dict = HashMap::<Vec<u8>, usize>::new();
    let mut an = BlockAnatomy {
        block_idx,
        raw_len: n,
        open_admitted,
        count_candidates: cand_count,
        ..BlockAnatomy::default()
    };

    let mut put = |w: &[u8], literal: bool| {
        if w.is_empty() {
            return;
        }
        let mut pos = if let Some(&existing) = if literal { None } else { dict.get(w) } {
            an.excursion_expanded_bytes += w.len();
            an.excursion_occurrences += 1;
            existing
        } else {
            let p0 = pool.len();
            pool.extend_from_slice(w);
            if literal {
                an.literal_island_bytes += w.len();
                an.literal_island_count += 1;
            } else {
                dict.insert(w.to_vec(), p0);
                an.excursion_expanded_bytes += w.len();
                an.excursion_unique_bytes += w.len();
                an.excursion_occurrences += 1;
                an.excursion_unique_count += 1;
            }
            p0
        };
        let n_chunks = w.len().div_ceil(32);
        if literal {
            an.literal_island_ops += n_chunks;
        } else {
            an.excursion_ops += n_chunks;
        }
        for chunk in w.chunks(32) {
            ops.push(((pos << 6) | chunk.len()) as u32);
            pos += chunk.len();
        }
    };

    let mut idx = 0usize;
    let mut from = 0usize;
    while idx < n {
        if widths[idx] <= 8 {
            idx += 1;
            continue;
        }
        let start = idx;
        idx += 1;
        while idx < n && widths[idx] > 8 {
            idx += 1;
        }
        if idx - start >= 8 {
            put(&bytes[from..start], true);
            put(&bytes[start..idx], false);
            from = idx;
        }
    }
    if from < n {
        put(&bytes[from..], true);
    }
    pool.extend_from_slice(&[0u8; 32]);
    let d_tape = t_tape.elapsed();

    // Exact island-loans-i9 scalar classify + attach.
    let t_cls = Instant::now();
    let mut cuts = Vec::new();
    let mut ci = 0usize;
    while ci + 3 < n {
        let a = bytes[ci];
        if bytes[ci + 1] == a && bytes[ci + 2] == a && bytes[ci + 3] == a {
            ci += 4;
            cuts.push(ci);
        }
        ci += 1;
    }
    let mut stops = Vec::new();
    if !cuts.is_empty() {
        let mut new_ops = Vec::with_capacity(ops.len() + cuts.len());
        let mut pos_b = 0usize;
        for &op in &ops {
            let mut pp = op >> 6;
            let end = pos_b + (op & 63) as usize;
            while stops.len() < cuts.len() && cuts[stops.len()] < end {
                let len = (cuts[stops.len()] - pos_b) as u32;
                if len > 0 {
                    new_ops.push((pp << 6) | len);
                }
                pp += len;
                stops.push((new_ops.len() as u32, pp));
                pos_b += len as usize + 1;
                pp += 1;
            }
            if pos_b < end {
                new_ops.push((pp << 6) | ((end - pos_b) as u32));
            }
            pos_b = end;
        }
        debug_assert_eq!(pos_b, n);
        ops = new_ops;
    }
    let d_cls = t_cls.elapsed();

    an.pool_bytes = pool.len();
    an.total_ops = ops.len();
    an.accepted_counts = stops.len();

    (an, pool, ops, stops, d_lap, d_tape, d_cls)
}

/// Evaluate an `(pool, ops, stops)` programme with `island-loans-i9`'s exact `Cursor::direct`.
#[inline]
pub fn eval_island_cursor(
    pool: &[u8],
    ops: &[u32],
    stops: &[(u32, u32)],
    raw_n: usize,
    out: &mut Vec<u8>,
) {
    out.resize(raw_n + 32, 0);
    let mut i = 0usize;
    let mut start = 0usize;
    let mut growth = 0isize;
    for &(stop, offset) in stops {
        let stop = stop as usize;
        i = burst(&ops[start..stop], pool, out, i);
        let byte = out[i - 1];
        let cnt = pool[offset as usize] as usize;
        growth += cnt as isize - 1;
        let need = (raw_n as isize + growth) as usize + 32;
        if out.len() < need {
            out.resize(need, 0);
        }
        out[i..i + cnt].fill(byte);
        i += cnt;
        start = stop;
    }
    i = burst(&ops[start..], pool, out, i);
    out.truncate(i);
}

#[inline(always)]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

/// Exhaustive exactness verifier over all short quaternary (n=1..=7) and binary (n=1..=13) words.
pub fn verify_direct_count_seam_exhaustive(k: Kernels) {
    use crate::counts::CountFinder;
    use mibz2::rle::unrle_scalar;

    let mut finder = CountFinder::new();
    let mut worker = CsrfWorker::default();
    let mut cands = Vec::new();
    let mut checked = 0usize;
    let mut malformed = 0usize;
    let mut expanded_cases = 0usize;
    let mut suppressed_cases = 0usize;

    // Exhaustive over quaternary alphabet (n = 1..=7) and binary alphabet (n = 1..=13).
    // Include byte 0 (zero count), byte 1, byte 2, byte 4 so counts expand/shrink/overlap!
    for (alphabet, max_n) in [(&[0u8, 1, 2, 4][..], 7usize), (&[0u8, 1][..], 13usize)] {
        let base = alphabet.len();
        for n in 1..=max_n {
            let total = base.pow(n as u32);
            for mut code in 0..total {
                let mut text = Vec::with_capacity(n);
                for _ in 0..n {
                    text.push(alphabet[code % base]);
                    code /= base;
                }
                // Build exact BWT last column L and primary index.
                let mut rots: Vec<usize> = (0..n).collect();
                rots.sort_by(|&a, &b| {
                    for off in 0..n {
                        let ca = text[(a + off) % n];
                        let cb = text[(b + off) % n];
                        if ca != cb {
                            return ca.cmp(&cb);
                        }
                    }
                    a.cmp(&b)
                });
                let mut l = Vec::with_capacity(n);
                let mut counts = [0u32; 256];
                let mut orig_ptr = 0u32;
                for (row, &rot) in rots.iter().enumerate() {
                    if rot == 0 {
                        orig_ptr = row as u32;
                    }
                    let b = text[(rot + n - 1) % n];
                    l.push(b);
                    counts[b as usize] += 1;
                }
                // Encode L into `Runs` records (CAP = 127) so we test `find_from_records` directly.
                let mut records = Vec::new();
                let mut i = 0;
                while i < n {
                    let b = l[i];
                    let mut j = i + 1;
                    while j < n && l[j] == b {
                        j += 1;
                    }
                    let mut left = j - i;
                    while left > 0 {
                        let chunk = left.min(127);
                        records.push((u16::from(b) << 8) | (chunk as u16));
                        left -= chunk;
                    }
                    i = j;
                }

                let (c2, n2, _) = finder.find_from_records(&records, &mut cands);
                assert_eq!(c2, counts);
                assert_eq!(n2 as usize, n);

                // Ground truth from mibz2's `unrle_scalar`.
                let mut ref_out = Vec::new();
                let ref_res = unrle_scalar(&text, &mut ref_out, 0);

                match ref_res {
                    Err(_) => {
                        malformed += 1;
                        // Both Open-forced and non-Open CSRF MUST return TruncatedRle1!
                        let r1 = worker.decode_from_runs(
                            &records, &counts, n as u32, orig_ptr, 0, &cands, k, false,
                        );
                        assert_eq!(
                            r1.unwrap_err(),
                            CsrfError::TruncatedRle1,
                            "non-open missed malformed tail on {text:?}"
                        );
                        let r2 = worker.decode_from_runs(
                            &records, &counts, n as u32, orig_ptr, 0, &cands, k, true,
                        );
                        assert_eq!(
                            r2.unwrap_err(),
                            CsrfError::TruncatedRle1,
                            "open missed malformed tail on {text:?}"
                        );
                    }
                    Ok(()) => {
                        let ref_crc = crc::crc32(&ref_out, k);
                        let ref_fold = crate::crc_combine::fold_contiguous(0, &ref_out);
                        if ref_out.len() != n {
                            expanded_cases += 1;
                        }
                        // Check non-Open CSRF path.
                        let (exp1, tm1) = worker
                            .decode_from_runs(
                                &records, &counts, n as u32, orig_ptr, ref_crc, &cands, k, false,
                            )
                            .unwrap_or_else(|e| panic!("non-open failed on {text:?}: {e:?}"));
                        assert_eq!(exp1, ref_out.len());
                        if tm1.suppressed_counts > 0 {
                            suppressed_cases += 1;
                        }
                        assert_eq!(worker.deliver_slice_fold(0), ref_fold);
                        worker.scatter_contiguous(exp1);
                        assert_eq!(worker.contig_out, ref_out);

                        // Check Open-forced CSRF path.
                        let (exp2, _) = worker
                            .decode_from_runs(
                                &records, &counts, n as u32, orig_ptr, ref_crc, &cands, k, true,
                            )
                            .unwrap_or_else(|e| panic!("open failed on {text:?}: {e:?}"));
                        assert_eq!(exp2, ref_out.len());
                        assert_eq!(worker.deliver_slice_fold(0), ref_fold);
                        worker.scatter_contiguous(exp2);
                        assert_eq!(worker.contig_out, ref_out);
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(malformed > 0 && expanded_cases > 0 && suppressed_cases > 0);
    println!(
        "EXHAUSTIVE_EXACTNESS PASS: words={checked} malformed_tails_caught={malformed} expanded_or_shrunk={expanded_cases} overlap_suppressions={suppressed_cases}"
    );
}
