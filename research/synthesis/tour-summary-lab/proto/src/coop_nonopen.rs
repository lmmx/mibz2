//! Intra-block parallel Non-Open decoder (`Org5_CoopNonOpen_CutCocycle`),
//! 100% safe Rust (`#![forbid(unsafe_code)]`), using a persistent `SpinBarrier` team,
//! exact `mibz2::mtf::CHECKPOINT` (16 KiB) parallel LF build, zero-malloc in-place
//! `speculative_settle_into`, and `AtomicContigWriter`.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::Instant;

use mibz2::mtf::CHECKPOINT;
use mibz2::tour_lab_snapshot::NonOpenBlockData;
use mibz2::Kernels;

use crate::monoid::{
    crc_combine_raw, needs_head_repair_fields, repair_slices_for_enter, speculative_settle_into,
    HybridSummary, RleState, TwoTrackNF, PROMOTED_TAG,
};
use crate::open_par::{
    merge_boundary_scraps, verify_atomic_out_eq, AtomicContigWriter, BoundaryScraps, SpinBarrier,
};

pub const COOP_SEGS: usize = 32;
const LANES_PER_THREAD: usize = 8;
const STOP_BIT: u32 = 1u32 << 31;

pub struct CoopBenchStats {
    pub median_us: f64,
    pub min_us: f64,
    pub max_us: f64,
    pub peak_scratch_bytes: usize,
    pub qf4_segments: usize,
    pub total_segments: usize,
    pub repaired_seams: usize,
}

struct CoopSlot {
    follower: usize,
    summary: HybridSummary,
    crc0_idle: u32,
    head_idle_out_len: u32,
    out_len: usize,
    is_qf4: bool,
    cold_nf: Option<TwoTrackNF>,
    out_bytes: Vec<u8>,
    head_raw: Vec<u8>,
}

impl Default for CoopSlot {
    fn default() -> Self {
        Self {
            follower: COOP_SEGS,
            summary: HybridSummary::EMPTY,
            crc0_idle: 0,
            head_idle_out_len: 0,
            out_len: 0,
            is_qf4: true,
            cold_nf: None,
            out_bytes: Vec::with_capacity(40960),
            head_raw: Vec::with_capacity(32),
        }
    }
}

fn partition_ranges(seg_lens: &[usize], total: usize, threads: usize) -> Vec<(usize, usize, usize, usize)> {
    let target = total.div_ceil(threads);
    let mut ranges = Vec::with_capacity(threads);
    let mut pos = 0usize;
    let mut byte_off = 0usize;
    let n = seg_lens.len();
    for tid in 0..threads {
        let start = pos;
        let off = byte_off;
        let mut bytes = 0usize;
        if tid == threads - 1 {
            while pos < n {
                bytes += seg_lens[pos];
                pos += 1;
            }
        } else {
            while pos < n && (bytes < target || pos == start) {
                bytes += seg_lens[pos];
                pos += 1;
            }
        }
        byte_off += bytes;
        ranges.push((start, pos, off, bytes));
    }
    ranges
}

pub fn bench_org5_persistent(
    blks: &[NonOpenBlockData],
    threads: usize,
    use_hybrid_qf4: bool,
    contiguous_out: bool,
    reps: usize,
    k: Kernels,
) -> CoopBenchStats {
    let t = threads.max(1);
    let max_n = blks.iter().map(|b| b.n).max().unwrap_or(0);
    let max_out = blks
        .iter()
        .map(|b| b.expected_out.len().max(b.n))
        .max()
        .unwrap_or(0)
        + 64;

    let lf_atomic: Vec<AtomicU32> = (0..max_n).map(|_| AtomicU32::new(0)).collect();
    let out_words: Vec<AtomicU64> = (0..max_out.div_ceil(8))
        .map(|_| AtomicU64::new(0))
        .collect();
    let bar = SpinBarrier::new(t);
    let next_seg = AtomicUsize::new(0);

    struct Shared {
        blk_idx: usize,
        c_base: [u32; 256],
        lf_ranges: Vec<(usize, usize, usize)>,
        anchors: [usize; COOP_SEGS],
        initial: [u32; COOP_SEGS],
        fwd_path: Vec<usize>,
        repaired_heads: Vec<Option<Vec<u8>>>,
        copy_ranges: Vec<(usize, usize, usize, usize)>,
    }

    let ro = RwLock::new(Shared {
        blk_idx: 0,
        c_base: [0; 256],
        lf_ranges: vec![(0, 0, 0); t],
        anchors: [0; COOP_SEGS],
        initial: [0; COOP_SEGS],
        fwd_path: Vec::new(),
        repaired_heads: Vec::new(),
        copy_ranges: vec![(0, 0, 0, 0); t],
    });
    let slots: Vec<Mutex<CoopSlot>> = (0..COOP_SEGS).map(|_| Mutex::new(CoopSlot::default())).collect();
    let scraps: Vec<Mutex<BoundaryScraps>> = (0..t).map(|_| Mutex::new(BoundaryScraps::default())).collect();

    let mut times_ns = vec![0u64; reps];
    let mut last_scratch = 0usize;
    let mut last_qf4 = 0usize;
    let mut last_segs = 0usize;
    let mut last_rep = 0usize;

    std::thread::scope(|s| {
        for tid in 1..t {
            let bar_ref = &bar;
            let ro_ref = &ro;
            let lf_ref = &lf_atomic;
            let next_ref = &next_seg;
            let slots_ref = &slots;
            let out_ref = &out_words;
            let scr_ref = &scraps;
            s.spawn(move || {
                let mut sense = false;
                let mut raw_bufs: [Vec<u8>; LANES_PER_THREAD] =
                    std::array::from_fn(|_| Vec::with_capacity(40960));
                let mut exp_buf = Vec::with_capacity(65536);

                for _r in 0..=reps {
                    for _bi in 0..blks.len() {
                        bar_ref.wait(&mut sense);
                        {
                            let st = ro_ref.read().unwrap();
                            let b = &blks[st.blk_idx];
                            let (cp_s, r_s, r_e) = st.lf_ranges[tid];
                            worker_build_lf(b, &st.c_base, cp_s, r_s, r_e, lf_ref);
                        }
                        bar_ref.wait(&mut sense);
                        bar_ref.wait(&mut sense);
                        {
                            let st = ro_ref.read().unwrap();
                            worker_walk_and_settle(
                                lf_ref,
                                &st.anchors,
                                &st.initial,
                                use_hybrid_qf4,
                                next_ref,
                                slots_ref,
                                &mut raw_bufs,
                                &mut exp_buf,
                                k,
                            );
                        }
                        bar_ref.wait(&mut sense);
                        bar_ref.wait(&mut sense);
                        if contiguous_out {
                            let st = ro_ref.read().unwrap();
                            let (ss, se, boff, _) = st.copy_ranges[tid];
                            let sc = worker_copy(
                                &st.fwd_path,
                                &st.repaired_heads,
                                ss,
                                se,
                                boff,
                                slots_ref,
                                out_ref,
                            );
                            *scr_ref[tid].lock().unwrap() = sc;
                        }
                        bar_ref.wait(&mut sense);
                    }
                }
            });
        }

        let mut sense = false;
        let mut raw_bufs: [Vec<u8>; LANES_PER_THREAD] =
            std::array::from_fn(|_| Vec::with_capacity(40960));
        let mut exp_buf = Vec::with_capacity(65536);
        let mut unified_pool = Vec::with_capacity(COOP_SEGS);

        for r in 0..=reps {
            let mut total_ns_round = 0u64;
            let mut round_scratch = 0usize;
            let mut round_qf4 = 0usize;
            let mut round_segs = 0usize;
            let mut round_rep = 0usize;

            for (bi, b) in blks.iter().enumerate() {
                let t0 = Instant::now();
                let n = b.n;

                {
                    let mut st = ro.write().unwrap();
                    st.blk_idx = bi;
                    let mut cum = 0u32;
                    for c in 0..256 {
                        st.c_base[c] = cum;
                        cum += b.counts[c];
                    }
                    // `checkpoints[i]` holds counts of `ll[..i * CHECKPOINT]`, with `checkpoints[0]` all zero!
                    let n_cps = b.checkpoints.len();
                    let cps_per_t = n_cps.div_ceil(t);
                    st.lf_ranges.clear();
                    for tid in 0..t {
                        let cp_s = (tid * cps_per_t).min(n_cps.saturating_sub(1));
                        let cp_e = ((tid + 1) * cps_per_t).min(n_cps);
                        let rs = (cp_s * CHECKPOINT).min(n);
                        let re = if tid == t - 1 {
                            n
                        } else {
                            (cp_e * CHECKPOINT).min(n)
                        };
                        st.lf_ranges.push((cp_s, rs, re));
                    }
                }

                bar.wait(&mut sense);
                {
                    let st = ro.read().unwrap();
                    let (cp_s, r_s, r_e) = st.lf_ranges[0];
                    worker_build_lf(b, &st.c_base, cp_s, r_s, r_e, &lf_atomic);
                }
                bar.wait(&mut sense);

                {
                    let mut st = ro.write().unwrap();
                    let orig = b.orig_ptr as usize;
                    st.anchors[0] = orig;
                    let step = n / COOP_SEGS;
                    for j in 1..COOP_SEGS {
                        let mut row = (orig + j * step) % n;
                        while st.anchors[..j].contains(&row) {
                            row = (row + 1) % n;
                        }
                        st.anchors[j] = row;
                    }
                    for j in 0..COOP_SEGS {
                        let row = st.anchors[j];
                        let v = lf_atomic[row].load(Ordering::Relaxed);
                        st.initial[j] = v;
                        lf_atomic[row].store(v | STOP_BIT, Ordering::Relaxed);
                    }
                }
                next_seg.store(0, Ordering::Release);

                bar.wait(&mut sense);
                {
                    let st = ro.read().unwrap();
                    worker_walk_and_settle(
                        &lf_atomic,
                        &st.anchors,
                        &st.initial,
                        use_hybrid_qf4,
                        &next_seg,
                        &slots,
                        &mut raw_bufs,
                        &mut exp_buf,
                        k,
                    );
                }
                bar.wait(&mut sense);

                let mut follower = [COOP_SEGS; COOP_SEGS];
                unified_pool.clear();
                let mut qf4_c = 0usize;
                let mut staging_b = 0usize;
                for i in 0..COOP_SEGS {
                    let mut sl = slots[i].lock().unwrap();
                    follower[i] = sl.follower;
                    if let Some(nf) = sl.cold_nf {
                        let idx = unified_pool.len() as u32;
                        unified_pool.push(nf);
                        sl.summary.tag_or_bits = PROMOTED_TAG | idx;
                    }
                    if sl.is_qf4 {
                        qf4_c += 1;
                    }
                    staging_b += sl.out_len + sl.head_raw.len();
                }
                let mut back_path = Vec::with_capacity(COOP_SEGS);
                let mut seen = [false; COOP_SEGS];
                let mut cur = 0usize;
                loop {
                    assert!(cur < COOP_SEGS && !seen[cur], "cycle trace failed");
                    seen[cur] = true;
                    back_path.push(cur);
                    cur = follower[cur];
                    if cur == 0 {
                        break;
                    }
                }
                back_path.reverse();
                let fwd_path = back_path;
                let n_segs = fwd_path.len();

                let mut repaired_heads = vec![None; n_segs];
                let mut seg_final_lens = vec![0usize; n_segs];
                let mut cur_st = RleState::IDLE;
                let mut crc_reg = !0u32;
                let mut tot = 0usize;
                let mut rep_c = 0usize;

                for (pos, &id) in fwd_path.iter().enumerate() {
                    let sl = slots[id].lock().unwrap();
                    let (nst, exact_len) = sl.summary.eval(cur_st, &unified_pool);
                    let slice = &sl.out_bytes[..sl.out_len];
                    if needs_head_repair_fields(sl.summary, sl.is_qf4, cur_st, &unified_pool) {
                        let (head, _tail, c0_rep) = repair_slices_for_enter(
                            slice,
                            &sl.head_raw,
                            sl.head_idle_out_len,
                            sl.crc0_idle,
                            cur_st,
                            k,
                        );
                        crc_reg = crc_combine_raw(crc_reg, c0_rep, exact_len as usize);
                        repaired_heads[pos] = Some(head);
                        rep_c += 1;
                    } else {
                        crc_reg = crc_combine_raw(crc_reg, sl.crc0_idle, sl.out_len);
                    }
                    seg_final_lens[pos] = exact_len as usize;
                    tot += exact_len as usize;
                    cur_st = nst;
                }
                assert!(!cur_st.is_pending());
                let final_crc = !crc_reg;
                let copy_ranges = partition_ranges(&seg_final_lens, tot, t);
                {
                    let mut st = ro.write().unwrap();
                    st.fwd_path = fwd_path;
                    st.repaired_heads = repaired_heads;
                    st.copy_ranges = copy_ranges;
                }

                bar.wait(&mut sense);
                if contiguous_out {
                    let st = ro.read().unwrap();
                    let (ss, se, boff, _) = st.copy_ranges[0];
                    let sc = worker_copy(
                        &st.fwd_path,
                        &st.repaired_heads,
                        ss,
                        se,
                        boff,
                        &slots,
                        &out_words,
                    );
                    *scraps[0].lock().unwrap() = sc;
                }
                bar.wait(&mut sense);

                if contiguous_out {
                    let mut sc_all = Vec::with_capacity(t);
                    for tid in 0..t {
                        sc_all.push(*scraps[tid].lock().unwrap());
                    }
                    merge_boundary_scraps(&out_words, &sc_all);
                }

                total_ns_round += t0.elapsed().as_nanos() as u64;

                assert_eq!(final_crc, b.expected_crc, "Org5 blk {} CRC mismatch", bi);
                assert_eq!(tot, b.expected_out.len(), "Org5 blk {} len mismatch", bi);
                if contiguous_out {
                    assert!(
                        verify_atomic_out_eq(&out_words, &b.expected_out),
                        "Org5 blk {} byte mismatch",
                        bi
                    );
                }

                round_scratch = round_scratch.max(n * 4 + staging_b + unified_pool.len() * 16);
                round_qf4 += qf4_c;
                round_segs += n_segs;
                round_rep += rep_c;
            }

            if r > 0 {
                times_ns[r - 1] = total_ns_round;
            }
            last_scratch = round_scratch;
            last_qf4 = round_qf4;
            last_segs = round_segs;
            last_rep = round_rep;
        }
    });

    times_ns.sort_unstable();
    CoopBenchStats {
        median_us: times_ns[times_ns.len() / 2] as f64 / 1000.0,
        min_us: times_ns[0] as f64 / 1000.0,
        max_us: times_ns[times_ns.len() - 1] as f64 / 1000.0,
        peak_scratch_bytes: last_scratch,
        qf4_segments: last_qf4,
        total_segments: last_segs,
        repaired_seams: last_rep,
    }
}

fn worker_build_lf(
    b: &NonOpenBlockData,
    c_base: &[u32; 256],
    cp_s: usize,
    r_s: usize,
    r_e: usize,
    lf: &[AtomicU32],
) {
    let mut ftab = *c_base;
    if cp_s < b.checkpoints.len() {
        let occ = &b.checkpoints[cp_s];
        for c in 0..256 {
            ftab[c] += occ[c];
        }
    }
    for (idx, &byte) in b.ll[r_s..r_e].iter().enumerate() {
        let bi = byte as usize;
        let next = ftab[bi];
        ftab[bi] = next + 1;
        lf[r_s + idx].store((byte as u32) | (next << 8), Ordering::Relaxed);
    }
}

#[allow(clippy::too_many_arguments)]
fn worker_walk_and_settle(
    lf: &[AtomicU32],
    anchors: &[usize; COOP_SEGS],
    initial: &[u32; COOP_SEGS],
    use_hybrid: bool,
    next_seg: &AtomicUsize,
    slots: &[Mutex<CoopSlot>],
    raw_bufs: &mut [Vec<u8>; LANES_PER_THREAD],
    exp_scratch: &mut Vec<u8>,
    k: Kernels,
) {
    let mut owner = [COOP_SEGS; LANES_PER_THREAD];
    let mut state = [0u32; LANES_PER_THREAD];
    let mut active = 0usize;

    for l in 0..LANES_PER_THREAD {
        raw_bufs[l].clear();
        let id = next_seg.fetch_add(1, Ordering::Relaxed);
        if id < COOP_SEGS {
            owner[l] = id;
            state[l] = initial[id];
            active += 1;
        }
    }

    const BATCH: usize = 32;
    let mut bytes_batch = [[0u8; BATCH]; LANES_PER_THREAD];
    let mut hit_row = [usize::MAX; LANES_PER_THREAD];
    let mut hit_len = [BATCH; LANES_PER_THREAD];

    while active > 0 {
        for l in 0..LANES_PER_THREAD {
            hit_row[l] = usize::MAX;
            hit_len[l] = BATCH;
        }
        for step in 0..BATCH {
            for l in 0..LANES_PER_THREAD {
                if owner[l] == COOP_SEGS || hit_row[l] != usize::MAX {
                    continue;
                }
                let e = state[l];
                bytes_batch[l][step] = e as u8;
                let next_r = ((e & !STOP_BIT) >> 8) as usize;
                let next_e = lf[next_r].load(Ordering::Relaxed);
                if (next_e & STOP_BIT) != 0 {
                    hit_row[l] = next_r;
                    hit_len[l] = step + 1;
                } else {
                    state[l] = next_e;
                }
            }
        }
        for l in 0..LANES_PER_THREAD {
            let part = owner[l];
            if part == COOP_SEGS {
                continue;
            }
            raw_bufs[l].extend_from_slice(&bytes_batch[l][..hit_len[l]]);
            if hit_row[l] != usize::MAX {
                let target_row = hit_row[l];
                let fol = anchors.iter().position(|&r| r == target_row).unwrap();
                raw_bufs[l].reverse();
                let raw_len = raw_bufs[l].len();
                {
                    let mut sl_guard = slots[part].lock().unwrap();
                    let sl = &mut *sl_guard;
                    sl.follower = fol;
                    // Pointer swap: zero-copy handoff into `sl.out_bytes`, settle IN PLACE!
                    std::mem::swap(&mut sl.out_bytes, &mut raw_bufs[l]);
                    let (summary, crc0_idle, head_idle_out_len, out_len, is_qf4) =
                        speculative_settle_into(
                            &mut sl.out_bytes,
                            raw_len,
                            exp_scratch,
                            &mut sl.head_raw,
                            use_hybrid,
                            &mut sl.cold_nf,
                            k,
                        );
                    sl.summary = summary;
                    sl.crc0_idle = crc0_idle;
                    sl.head_idle_out_len = head_idle_out_len;
                    sl.out_len = out_len;
                    sl.is_qf4 = is_qf4;
                }
                raw_bufs[l].clear();
                let next_id = next_seg.fetch_add(1, Ordering::Relaxed);
                if next_id < COOP_SEGS {
                    owner[l] = next_id;
                    state[l] = initial[next_id];
                } else {
                    owner[l] = COOP_SEGS;
                    active -= 1;
                }
            }
        }
    }
}

fn worker_copy(
    fwd_path: &[usize],
    repaired_heads: &[Option<Vec<u8>>],
    seg_s: usize,
    seg_e: usize,
    byte_off: usize,
    slots: &[Mutex<CoopSlot>],
    out_words: &[AtomicU64],
) -> BoundaryScraps {
    let mut writer = AtomicContigWriter::new(out_words, byte_off);
    for p in seg_s..seg_e {
        let sl = slots[fwd_path[p]].lock().unwrap();
        let slice = &sl.out_bytes[..sl.out_len];
        if let Some(ref head) = repaired_heads[p] {
            writer.write(head);
            writer.write(&slice[sl.head_idle_out_len as usize..]);
        } else {
            writer.write(slice);
        }
    }
    writer.finish()
}
