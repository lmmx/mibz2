//! Intra-block parallel `Open` decoder organizations (`Org2_OpenPar_DirectFold`,
//! `Org3A_OpenPar_FusedSpec_Contig`, `Org3B_OpenPar_FusedSpec_Vectored`, plus plain
//! `TwoTrackNF` ablations), 100% safe Rust (`#![forbid(unsafe_code)]`).
//!
//! Uses a zero-unsafe persistent spin-barrier worker team (`SpinBarrier` + `AtomicContigWriter`
//! + zero-malloc reusable per-segment arenas + hoisted 16-byte fixed-width safe spelling +
//! zero-copy in-place QF4 settlement) for an apples-to-apples comparison against 0.5.40 `out_tail_tour`.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use mibz2::tour_lab_snapshot::OpenBlockGraph;
use mibz2::{crc, Kernels};

use crate::monoid::{
    crc_combine_raw, needs_head_repair_fields, qf4_from_qf_slice, repair_slices_for_enter,
    speculative_settle_into, unrle_from_state, HybridSummary, RleState, TwoTrackNF, PROMOTED_TAG,
};

pub const ANCHORS: usize = 96;
const LANES_PER_THREAD: usize = 8;
const QUANTUM: usize = 32;
const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenArm {
    Org2Hybrid,
    Org2TwoTrack,
    Org3AContigHybrid,
    Org3AContigTwoTrack,
    Org3BVectoredHybrid,
}

impl OpenArm {
    pub fn name(self) -> &'static str {
        match self {
            Self::Org2Hybrid => "Org2_DirectFold_Hybrid",
            Self::Org2TwoTrack => "Org2_Ablation_TwoTrack",
            Self::Org3AContigHybrid => "Org3A_FusedSpec_Contig_Hybrid",
            Self::Org3AContigTwoTrack => "Org3A_Ablation_TwoTrack",
            Self::Org3BVectoredHybrid => "Org3B_FusedSpec_Vectored_Hybrid",
        }
    }
}

pub struct OpenBenchStats {
    pub median_us: f64,
    pub min_us: f64,
    pub max_us: f64,
    pub peak_scratch_bytes: usize,
    pub qf4_segments: usize,
    pub total_segments: usize,
    pub repaired_seams: usize,
}

pub struct SpinBarrier {
    n: usize,
    count: AtomicUsize,
    sense: AtomicBool,
}

impl SpinBarrier {
    pub fn new(n: usize) -> Self {
        Self {
            n,
            count: AtomicUsize::new(0),
            sense: AtomicBool::new(false),
        }
    }

    #[inline(always)]
    pub fn wait(&self, local_sense: &mut bool) {
        if self.n <= 1 {
            return;
        }
        *local_sense = !*local_sense;
        if self.count.fetch_add(1, Ordering::AcqRel) == self.n - 1 {
            self.count.store(0, Ordering::Relaxed);
            self.sense.store(*local_sense, Ordering::Release);
        } else {
            let mut spins = 0u32;
            while self.sense.load(Ordering::Acquire) != *local_sense {
                if spins < 4000 {
                    std::hint::spin_loop();
                    spins += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        }
    }
}

pub struct AtomicContigWriter<'a> {
    dst: &'a [AtomicU64],
    range_start: usize,
    w_start_byte: usize,
    pos: usize,
    head_bytes: [u8; 8],
    head_len: usize,
    cur_buf: [u8; 8],
    cur_fill: usize,
}

#[derive(Clone, Copy, Default)]
pub struct BoundaryScraps {
    pub head_off: usize,
    pub head_bytes: [u8; 8],
    pub head_len: usize,
    pub tail_off: usize,
    pub tail_bytes: [u8; 8],
    pub tail_len: usize,
}

impl<'a> AtomicContigWriter<'a> {
    pub fn new(dst: &'a [AtomicU64], range_start: usize) -> Self {
        let w_start_byte = range_start.div_ceil(8) * 8;
        Self {
            dst,
            range_start,
            w_start_byte,
            pos: range_start,
            head_bytes: [0u8; 8],
            head_len: 0,
            cur_buf: [0u8; 8],
            cur_fill: 0,
        }
    }

    #[inline]
    pub fn write(&mut self, mut src: &[u8]) {
        if self.pos < self.w_start_byte {
            let take = (self.w_start_byte - self.pos).min(src.len());
            self.head_bytes[self.head_len..self.head_len + take].copy_from_slice(&src[..take]);
            self.head_len += take;
            self.pos += take;
            src = &src[take..];
            if src.is_empty() {
                return;
            }
        }
        if self.cur_fill > 0 {
            let need = 8 - self.cur_fill;
            if src.len() < need {
                self.cur_buf[self.cur_fill..self.cur_fill + src.len()].copy_from_slice(src);
                self.cur_fill += src.len();
                self.pos += src.len();
                return;
            }
            self.cur_buf[self.cur_fill..8].copy_from_slice(&src[..need]);
            let widx = (self.pos - self.cur_fill) >> 3;
            self.dst[widx].store(u64::from_le_bytes(self.cur_buf), Ordering::Relaxed);
            self.pos += need;
            self.cur_fill = 0;
            src = &src[need..];
        }
        let mut widx = self.pos >> 3;
        let chunks = src.chunks_exact(8);
        let rem = chunks.remainder();
        for c in chunks {
            let v = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
            self.dst[widx].store(v, Ordering::Relaxed);
            widx += 1;
        }
        self.pos = widx << 3;
        if !rem.is_empty() {
            self.cur_buf[..rem.len()].copy_from_slice(rem);
            self.cur_fill = rem.len();
            self.pos += rem.len();
        }
    }

    pub fn finish(self) -> BoundaryScraps {
        BoundaryScraps {
            head_off: self.range_start,
            head_bytes: self.head_bytes,
            head_len: self.head_len,
            tail_off: self.pos - self.cur_fill,
            tail_bytes: self.cur_buf,
            tail_len: self.cur_fill,
        }
    }
}

pub fn merge_boundary_scraps(dst: &[AtomicU64], scraps: &[BoundaryScraps]) {
    let patch = |off: usize, bytes: &[u8]| {
        for (i, &b) in bytes.iter().enumerate() {
            let pos = off + i;
            let widx = pos >> 3;
            let shift = (pos & 7) * 8;
            let cur = dst[widx].load(Ordering::Relaxed);
            let next = (cur & !(0xFFu64 << shift)) | ((b as u64) << shift);
            dst[widx].store(next, Ordering::Relaxed);
        }
    };
    for s in scraps {
        if s.head_len > 0 {
            patch(s.head_off, &s.head_bytes[..s.head_len]);
        }
        if s.tail_len > 0 {
            patch(s.tail_off, &s.tail_bytes[..s.tail_len]);
        }
    }
}

pub fn verify_atomic_out_eq(dst: &[AtomicU64], expected: &[u8]) -> bool {
    let mut i = 0usize;
    let n = expected.len();
    for chunk in expected.chunks_exact(8) {
        let got = dst[i >> 3].load(Ordering::Relaxed).to_le_bytes();
        if got != chunk {
            return false;
        }
        i += 8;
    }
    if i < n {
        let got = dst[i >> 3].load(Ordering::Relaxed).to_le_bytes();
        if &got[..(n - i)] != &expected[i..] {
            return false;
        }
    }
    true
}

#[inline(always)]
fn word_bytes<'a>(
    code: usize,
    inline16: &'a [[u8; INLINE]],
    lens: &[u8],
    spelling: &'a [u8],
) -> &'a [u8] {
    let l = lens[code];
    if l == LONG {
        let slot = &inline16[code];
        let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
        let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
        &spelling[start..end]
    } else {
        &inline16[code][..l as usize]
    }
}

/// Fast hoisted fixed-16B safe speller (matches `out_tail_tour`'s fixed-width inline copy,
/// zero `memcpy` calls for short words, zero per-word `Vec` capacity checks!).
/// Returns exact number of raw bytes written into `dst[..d]`.
#[inline]
fn spell_u16_codes_fast(
    codes: &[u16],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    dst: &mut Vec<u8>,
) -> usize {
    let need = codes.len() * INLINE + INLINE;
    if dst.len() < need {
        dst.resize(need, 0);
    }
    let mut d = 0usize;
    let mut buf = dst.as_mut_slice();
    for (idx, &c) in codes.iter().enumerate() {
        let ci = c as usize;
        let l = lens[ci];
        if l != LONG {
            buf[d..d + INLINE].copy_from_slice(&inline16[ci]);
            d += l as usize;
        } else {
            let slot = &inline16[ci];
            let start = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
            let end = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
            let w = &spelling[start..end];
            let rem_codes = codes.len() - idx;
            let req = d + w.len() + rem_codes * INLINE;
            if req > buf.len() {
                dst.resize(req + 4096, 0);
                buf = dst.as_mut_slice();
            }
            buf[d..d + w.len()].copy_from_slice(w);
            d += w.len();
        }
    }
    d
}

fn trace_cycle_from_root(follower: &[usize; ANCHORS]) -> Option<Vec<usize>> {
    let mut path = Vec::with_capacity(ANCHORS);
    let mut seen = [false; ANCHORS];
    let mut cur = 0usize;
    loop {
        if cur >= ANCHORS || seen[cur] {
            return None;
        }
        seen[cur] = true;
        path.push(cur);
        cur = follower[cur];
        if cur == 0 {
            return Some(path);
        }
    }
}

fn prepare_anchors_into(
    g: &OpenBlockGraph,
    links: &mut Vec<u32>,
    initial: &mut [u32; ANCHORS],
) -> Option<u32> {
    let m = g.m;
    let bits = g.bits;
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if m < ANCHORS || g.lens.len() >= stop as usize {
        return None;
    }
    links.clear();
    links.extend_from_slice(&g.edges);
    let root = g.mark as usize;
    for id in 0..ANCHORS {
        let row = (root + id * m / ANCHORS) % m;
        initial[id] = links[row];
        links[row] = (stop << bits) | (row as u32);
    }
    Some(stop)
}

#[derive(Default)]
struct DirectFoldSlot {
    codes: Vec<u16>,
    follower: usize,
    is_qf4: bool,
    qf4_bits: u32,
    raw_len: u32,
    nf: TwoTrackNF,
}

/// Zero-allocation, zero-memset reusable segment slot for Org3A/Org3B.
struct FusedSpecSlot {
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

impl Default for FusedSpecSlot {
    fn default() -> Self {
        Self {
            follower: ANCHORS,
            summary: HybridSummary::EMPTY,
            crc0_idle: 0,
            head_idle_out_len: 0,
            out_len: 0,
            is_qf4: true,
            cold_nf: None,
            out_bytes: vec![0u8; 32768],
            head_raw: Vec::with_capacity(32),
        }
    }
}

pub fn measure_spin_barrier_us(threads: usize, reps: usize) -> f64 {
    if threads <= 1 {
        return 0.0;
    }
    let bar = SpinBarrier::new(threads);
    let mut times = vec![0u64; reps];
    std::thread::scope(|s| {
        for _tid in 1..threads {
            let bar_ref = &bar;
            s.spawn(move || {
                let mut sense = false;
                for _ in 0..=reps {
                    bar_ref.wait(&mut sense);
                    bar_ref.wait(&mut sense);
                }
            });
        }
        let mut sense = false;
        for r in 0..=reps {
            let t0 = Instant::now();
            bar.wait(&mut sense);
            bar.wait(&mut sense);
            let dt = t0.elapsed().as_nanos() as u64;
            if r > 0 {
                times[r - 1] = dt / 2;
            }
        }
    });
    times.sort_unstable();
    times[times.len() / 2] as f64 / 1000.0
}

pub fn bench_open_arm_persistent(
    graphs: &[OpenBlockGraph],
    threads: usize,
    arm: OpenArm,
    reps: usize,
    k: Kernels,
) -> OpenBenchStats {
    let t = threads.max(1);
    let max_out = graphs
        .iter()
        .map(|g| g.expected_out.len().max(g.n))
        .max()
        .unwrap_or(0)
        + 64;
    let out_words: Vec<AtomicU64> = (0..max_out.div_ceil(8))
        .map(|_| AtomicU64::new(0))
        .collect();

    let bar = SpinBarrier::new(t);
    let next_anchor = AtomicUsize::new(0);

    struct SharedState {
        blk_idx: usize,
        stop: u32,
        links: Vec<u32>,
        initial: [u32; ANCHORS],
        hyb_tags: Vec<u32>,
        word_raw_lens: Vec<u32>,
        hyb_cold: Vec<TwoTrackNF>,
        tt_words: Vec<TwoTrackNF>,
        path: Vec<usize>,
        enter_states: Vec<RleState>,
        ranges: Vec<(usize, usize, usize, usize)>,
        repaired_heads: Vec<Option<Vec<u8>>>,
        dict_bytes: usize,
    }
    let ro_shared = std::sync::RwLock::new(SharedState {
        blk_idx: 0,
        stop: 0,
        links: Vec::new(),
        initial: [0u32; ANCHORS],
        hyb_tags: Vec::new(),
        word_raw_lens: Vec::new(),
        hyb_cold: Vec::new(),
        tt_words: Vec::new(),
        path: Vec::new(),
        enter_states: Vec::new(),
        ranges: vec![(0, 0, 0, 0); t],
        repaired_heads: Vec::new(),
        dict_bytes: 0,
    });

    let df_slots: Vec<Mutex<DirectFoldSlot>> =
        (0..ANCHORS).map(|_| Mutex::new(DirectFoldSlot::default())).collect();
    let fs_slots: Vec<Mutex<FusedSpecSlot>> =
        (0..ANCHORS).map(|_| Mutex::new(FusedSpecSlot::default())).collect();
    let thread_crcs: Vec<Mutex<(u32, usize, BoundaryScraps)>> =
        (0..t).map(|_| Mutex::new((0, 0, BoundaryScraps::default()))).collect();

    let mut times_ns = vec![0u64; reps];
    let mut last_scratch = 0usize;
    let mut last_qf4 = 0usize;
    let mut last_segs = 0usize;
    let mut last_rep = 0usize;

    let is_org2 = matches!(arm, OpenArm::Org2Hybrid | OpenArm::Org2TwoTrack);
    let use_hybrid = matches!(
        arm,
        OpenArm::Org2Hybrid | OpenArm::Org3AContigHybrid | OpenArm::Org3BVectoredHybrid
    );
    let contig_out = !matches!(arm, OpenArm::Org3BVectoredHybrid);

    std::thread::scope(|s| {
        for tid in 1..t {
            let bar_ref = &bar;
            let next_ref = &next_anchor;
            let ro_ref = &ro_shared;
            let df_ref = &df_slots;
            let fs_ref = &fs_slots;
            let tc_ref = &thread_crcs;
            let out_ref = &out_words;
            s.spawn(move || {
                let mut sense = false;
                let mut local_codes: [Vec<u16>; LANES_PER_THREAD] =
                    std::array::from_fn(|_| Vec::with_capacity(2048));
                let mut raw_buf = Vec::with_capacity(32768);
                let mut exp_buf = Vec::with_capacity(32768);

                for _r in 0..=reps {
                    for _bi in 0..graphs.len() {
                        bar_ref.wait(&mut sense);
                        {
                            let st = ro_ref.read().unwrap();
                            let g = &graphs[st.blk_idx];
                            if is_org2 {
                                worker_org2_phase1(
                                    g,
                                    &st.links,
                                    &st.initial,
                                    st.stop,
                                    use_hybrid,
                                    &st.hyb_tags,
                                    &st.word_raw_lens,
                                    &st.hyb_cold,
                                    &st.tt_words,
                                    next_ref,
                                    df_ref,
                                    &mut local_codes,
                                );
                            } else {
                                worker_org3_phase1(
                                    g,
                                    &st.links,
                                    &st.initial,
                                    st.stop,
                                    use_hybrid,
                                    next_ref,
                                    fs_ref,
                                    &mut local_codes,
                                    &mut exp_buf,
                                    k,
                                );
                            }
                        }
                        bar_ref.wait(&mut sense);
                        bar_ref.wait(&mut sense);
                        if is_org2 || contig_out {
                            let st = ro_ref.read().unwrap();
                            let g = &graphs[st.blk_idx];
                            let (seg_s, seg_e, byte_off, _) = st.ranges[tid];
                            if is_org2 {
                                let res = worker_org2_phase2(
                                    g,
                                    &st.path,
                                    &st.enter_states,
                                    seg_s,
                                    seg_e,
                                    byte_off,
                                    df_ref,
                                    out_ref,
                                    &mut raw_buf,
                                    &mut exp_buf,
                                    k,
                                );
                                *tc_ref[tid].lock().unwrap() = res;
                            } else {
                                let scraps = worker_org3_phase2_copy(
                                    &st.path,
                                    &st.repaired_heads,
                                    seg_s,
                                    seg_e,
                                    byte_off,
                                    fs_ref,
                                    out_ref,
                                );
                                *tc_ref[tid].lock().unwrap() = (0, 0, scraps);
                            }
                        }
                        bar_ref.wait(&mut sense);
                    }
                }
            });
        }

        let mut sense = false;
        let mut local_codes: [Vec<u16>; LANES_PER_THREAD] =
            std::array::from_fn(|_| Vec::with_capacity(2048));
        let mut raw_buf = Vec::with_capacity(32768);
        let mut exp_buf = Vec::with_capacity(32768);
        let mut unified_pool: Vec<TwoTrackNF> = Vec::with_capacity(ANCHORS);

        for r in 0..=reps {
            let mut total_ns_round = 0u64;
            let mut round_scratch = 0usize;
            let mut round_qf4 = 0usize;
            let mut round_segs = 0usize;
            let mut round_rep = 0usize;

            for (bi, g) in graphs.iter().enumerate() {
                let t0 = Instant::now();

                {
                    let mut st_guard = ro_shared.write().unwrap();
                    let st = &mut *st_guard;
                    st.blk_idx = bi;
                    let stop = prepare_anchors_into(g, &mut st.links, &mut st.initial)
                        .expect("Open block must fit 96 anchors");
                    st.stop = stop;
                    if is_org2 {
                        let nw = g.lens.len();
                        st.word_raw_lens.resize(nw, 0);
                        if use_hybrid {
                            st.hyb_tags.resize(nw, 0);
                            st.hyb_cold.clear();
                            for c in 0..nw {
                                let w = word_bytes(c, &g.inline16, &g.lens, &g.spelling);
                                st.word_raw_lens[c] = w.len() as u32;
                                if w.is_empty() {
                                    st.hyb_tags[c] = 0;
                                } else if !crc::has_rle1_quartet(w) {
                                    st.hyb_tags[c] = qf4_from_qf_slice(w);
                                } else {
                                    let (nf, _, _, _) = TwoTrackNF::from_bytes_with_sigma(w);
                                    let idx = st.hyb_cold.len() as u32;
                                    st.hyb_cold.push(nf);
                                    st.hyb_tags[c] = PROMOTED_TAG | idx;
                                }
                            }
                            st.dict_bytes = st.hyb_tags.len() * 4 + st.hyb_cold.len() * 16;
                        } else {
                            st.tt_words.resize(nw, TwoTrackNF::EMPTY);
                            for c in 0..nw {
                                let w = word_bytes(c, &g.inline16, &g.lens, &g.spelling);
                                st.word_raw_lens[c] = w.len() as u32;
                                st.tt_words[c] = if w.is_empty() {
                                    TwoTrackNF::EMPTY
                                } else {
                                    TwoTrackNF::from_bytes_with_sigma(w).0
                                };
                            }
                            st.dict_bytes = st.tt_words.len() * 16;
                        }
                    } else {
                        st.dict_bytes = 0;
                    }
                }
                next_anchor.store(0, Ordering::Release);

                bar.wait(&mut sense);
                {
                    let st = ro_shared.read().unwrap();
                    if is_org2 {
                        worker_org2_phase1(
                            g,
                            &st.links,
                            &st.initial,
                            st.stop,
                            use_hybrid,
                            &st.hyb_tags,
                            &st.word_raw_lens,
                            &st.hyb_cold,
                            &st.tt_words,
                            &next_anchor,
                            &df_slots,
                            &mut local_codes,
                        );
                    } else {
                        worker_org3_phase1(
                            g,
                            &st.links,
                            &st.initial,
                            st.stop,
                            use_hybrid,
                            &next_anchor,
                            &fs_slots,
                            &mut local_codes,
                            &mut exp_buf,
                            k,
                        );
                    }
                }
                bar.wait(&mut sense);

                let mut final_crc = 0u32;
                let total_out_len;
                if is_org2 {
                    let mut follower = [ANCHORS; ANCHORS];
                    let mut code_bytes = 0usize;
                    let mut qf4_c = 0usize;
                    for i in 0..ANCHORS {
                        let sl = df_slots[i].lock().unwrap();
                        follower[i] = sl.follower;
                        code_bytes += sl.codes.len() * 2;
                        if sl.is_qf4 {
                            qf4_c += 1;
                        }
                    }
                    let path = trace_cycle_from_root(&follower).expect("cycle trace");
                    let n_segs = path.len();
                    let mut enter_states = vec![RleState::IDLE; n_segs];
                    let mut seg_out_lens = vec![0usize; n_segs];
                    let mut cur_st = RleState::IDLE;
                    let mut tot = 0usize;
                    let empty_pool: [TwoTrackNF; 0] = [];
                    for (pos, &id) in path.iter().enumerate() {
                        enter_states[pos] = cur_st;
                        let sl = df_slots[id].lock().unwrap();
                        let (nst, len) = if sl.is_qf4 {
                            HybridSummary::from_qf4(sl.qf4_bits, sl.raw_len).eval(cur_st, &empty_pool)
                        } else {
                            sl.nf.eval(cur_st)
                        };
                        seg_out_lens[pos] = len as usize;
                        tot += len as usize;
                        cur_st = nst;
                    }
                    assert!(!cur_st.is_pending());
                    total_out_len = tot;
                    let ranges = partition_ranges(&seg_out_lens, tot, t);
                    {
                        let mut st = ro_shared.write().unwrap();
                        st.path = path;
                        st.enter_states = enter_states;
                        st.ranges = ranges;
                        round_scratch = round_scratch.max(st.dict_bytes + code_bytes);
                    }
                    round_qf4 += qf4_c;
                    round_segs += n_segs;
                } else {
                    let mut follower = [ANCHORS; ANCHORS];
                    unified_pool.clear();
                    let mut qf4_c = 0usize;
                    let mut staging_b = 0usize;
                    for i in 0..ANCHORS {
                        let mut sl = fs_slots[i].lock().unwrap();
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
                    let path = trace_cycle_from_root(&follower).expect("cycle trace");
                    let n_segs = path.len();
                    let mut repaired_heads = vec![None; n_segs];
                    let mut seg_final_lens = vec![0usize; n_segs];
                    let mut cur_st = RleState::IDLE;
                    let mut crc_reg = !0u32;
                    let mut tot = 0usize;
                    let mut rep_c = 0usize;
                    for (pos, &id) in path.iter().enumerate() {
                        let sl = fs_slots[id].lock().unwrap();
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
                    final_crc = !crc_reg;
                    total_out_len = tot;
                    let ranges = partition_ranges(&seg_final_lens, tot, t);
                    {
                        let mut st = ro_shared.write().unwrap();
                        st.path = path;
                        st.repaired_heads = repaired_heads;
                        st.ranges = ranges;
                    }
                    let meta = unified_pool.len() * 16 + ANCHORS * 24 + t * LANES_PER_THREAD * 3072;
                    round_scratch = round_scratch.max(staging_b + meta);
                    round_qf4 += qf4_c;
                    round_segs += n_segs;
                    round_rep += rep_c;
                }

                bar.wait(&mut sense);
                if is_org2 || contig_out {
                    let st = ro_shared.read().unwrap();
                    let (seg_s, seg_e, byte_off, _) = st.ranges[0];
                    if is_org2 {
                        let res = worker_org2_phase2(
                            g,
                            &st.path,
                            &st.enter_states,
                            seg_s,
                            seg_e,
                            byte_off,
                            &df_slots,
                            &out_words,
                            &mut raw_buf,
                            &mut exp_buf,
                            k,
                        );
                        *thread_crcs[0].lock().unwrap() = res;
                    } else {
                        let scraps = worker_org3_phase2_copy(
                            &st.path,
                            &st.repaired_heads,
                            seg_s,
                            seg_e,
                            byte_off,
                            &fs_slots,
                            &out_words,
                        );
                        *thread_crcs[0].lock().unwrap() = (0, 0, scraps);
                    }
                }
                bar.wait(&mut sense);

                if is_org2 || contig_out {
                    let mut scraps = Vec::with_capacity(t);
                    let mut crc_reg = !0u32;
                    for tid in 0..t {
                        let (c0, clen, sc) = *thread_crcs[tid].lock().unwrap();
                        scraps.push(sc);
                        if is_org2 {
                            crc_reg = crc_combine_raw(crc_reg, c0, clen);
                        }
                    }
                    merge_boundary_scraps(&out_words, &scraps);
                    if is_org2 {
                        final_crc = !crc_reg;
                    }
                }

                total_ns_round += t0.elapsed().as_nanos() as u64;

                assert_eq!(final_crc, g.expected_crc, "{} K={} blk {} CRC mismatch", arm.name(), t, bi);
                assert_eq!(total_out_len, g.expected_out.len(), "{} K={} blk {} len mismatch", arm.name(), t, bi);
                if is_org2 || contig_out {
                    assert!(
                        verify_atomic_out_eq(&out_words, &g.expected_out),
                        "{} K={} blk {} byte mismatch!",
                        arm.name(),
                        t,
                        bi
                    );
                }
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
    OpenBenchStats {
        median_us: times_ns[times_ns.len() / 2] as f64 / 1000.0,
        min_us: times_ns[0] as f64 / 1000.0,
        max_us: times_ns[times_ns.len() - 1] as f64 / 1000.0,
        peak_scratch_bytes: last_scratch,
        qf4_segments: last_qf4,
        total_segments: last_segs,
        repaired_seams: last_rep,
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

#[allow(clippy::too_many_arguments)]
fn worker_org2_phase1(
    g: &OpenBlockGraph,
    links: &[u32],
    initial: &[u32; ANCHORS],
    stop: u32,
    use_hybrid: bool,
    hyb_tags: &[u32],
    word_raw_lens: &[u32],
    hyb_cold: &[TwoTrackNF],
    tt_words: &[TwoTrackNF],
    next_anchor: &AtomicUsize,
    df_slots: &[Mutex<DirectFoldSlot>],
    codes: &mut [Vec<u16>; LANES_PER_THREAD],
) {
    let m = g.m;
    let bits = g.bits;
    let mask = (1u32 << bits) - 1;
    let root = g.mark as usize;
    let mut owner = [ANCHORS; LANES_PER_THREAD];
    let mut state = [0u32; LANES_PER_THREAD];
    let mut acc_qf4 = [true; LANES_PER_THREAD];
    let mut acc_bits = [0u32; LANES_PER_THREAD];
    let mut acc_raw = [0u32; LANES_PER_THREAD];
    let mut acc_nf = [TwoTrackNF::EMPTY; LANES_PER_THREAD];
    let mut active = 0usize;

    for l in 0..LANES_PER_THREAD {
        codes[l].clear();
        let id = next_anchor.fetch_add(1, Ordering::Relaxed);
        if id < ANCHORS {
            owner[l] = id;
            state[l] = initial[id];
            active += 1;
        }
    }
    let mut batch = [[0u16; QUANTUM]; LANES_PER_THREAD];
    while active > 0 {
        if active == LANES_PER_THREAD {
            // Fast branchless 8-lane chase!
            for step in 0..QUANTUM {
                for l in 0..LANES_PER_THREAD {
                    let x = state[l];
                    batch[l][step] = (x >> bits) as u16;
                    state[l] = links[(x & mask) as usize];
                }
            }
        } else {
            for step in 0..QUANTUM {
                for l in 0..LANES_PER_THREAD {
                    if owner[l] == ANCHORS {
                        continue;
                    }
                    let x = state[l];
                    batch[l][step] = (x >> bits) as u16;
                    state[l] = links[(x & mask) as usize];
                }
            }
        }
        for l in 0..LANES_PER_THREAD {
            let part = owner[l];
            if part == ANCHORS {
                continue;
            }
            let done = (state[l] >> bits) == stop;
            let len = if done {
                batch[l]
                    .iter()
                    .position(|&c| c == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            let slice = &batch[l][..len];
            codes[l].extend_from_slice(slice);

            if use_hybrid {
                for &c in slice {
                    let ci = c as usize;
                    HybridSummary::compose_into_acc(
                        &mut acc_qf4[l],
                        &mut acc_bits[l],
                        &mut acc_raw[l],
                        &mut acc_nf[l],
                        hyb_tags[ci],
                        word_raw_lens[ci],
                        hyb_cold,
                    );
                }
            } else {
                for &c in slice {
                    let ci = c as usize;
                    acc_nf[l] = acc_nf[l].compose(&tt_words[ci]);
                    acc_raw[l] += word_raw_lens[ci];
                    acc_qf4[l] = false;
                }
            }

            if done {
                let x = (state[l] & mask) as usize;
                let offset = (x + m - root) % m;
                let fol = (offset * ANCHORS).div_ceil(m);
                {
                    let mut sl = df_slots[part].lock().unwrap();
                    sl.codes.clear();
                    sl.codes.extend_from_slice(&codes[l]);
                    sl.follower = fol;
                    sl.is_qf4 = acc_qf4[l];
                    sl.qf4_bits = acc_bits[l];
                    sl.raw_len = acc_raw[l];
                    sl.nf = acc_nf[l];
                }
                codes[l].clear();
                acc_qf4[l] = true;
                acc_bits[l] = 0;
                acc_raw[l] = 0;
                acc_nf[l] = TwoTrackNF::EMPTY;

                let next_id = next_anchor.fetch_add(1, Ordering::Relaxed);
                if next_id < ANCHORS {
                    owner[l] = next_id;
                    state[l] = initial[next_id];
                } else {
                    owner[l] = ANCHORS;
                    active -= 1;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn worker_org2_phase2(
    g: &OpenBlockGraph,
    path: &[usize],
    enter_states: &[RleState],
    seg_s: usize,
    seg_e: usize,
    byte_off: usize,
    df_slots: &[Mutex<DirectFoldSlot>],
    out_words: &[AtomicU64],
    raw_buf: &mut Vec<u8>,
    exp_buf: &mut Vec<u8>,
    k: Kernels,
) -> (u32, usize, BoundaryScraps) {
    let mut writer = AtomicContigWriter::new(out_words, byte_off);
    let mut local_crc0 = 0u32;
    let mut written = 0usize;
    for p in seg_s..seg_e {
        let sl = df_slots[path[p]].lock().unwrap();
        let est = enter_states[p];
        let raw_len = spell_u16_codes_fast(&sl.codes, &g.inline16, &g.lens, &g.spelling, raw_buf);
        let raw = &raw_buf[..raw_len];
        if sl.is_qf4 && est.classify(raw[0]) == 0 {
            writer.write(raw);
            local_crc0 = crc::update_with(local_crc0, raw, k);
            written += raw_len;
        } else {
            exp_buf.clear();
            let _ = unrle_from_state(raw, est, exp_buf, k);
            writer.write(exp_buf);
            local_crc0 = crc::update_with(local_crc0, exp_buf, k);
            written += exp_buf.len();
        }
    }
    (local_crc0, written, writer.finish())
}

#[allow(clippy::too_many_arguments)]
fn worker_org3_phase1(
    g: &OpenBlockGraph,
    links: &[u32],
    initial: &[u32; ANCHORS],
    stop: u32,
    use_hybrid: bool,
    next_anchor: &AtomicUsize,
    fs_slots: &[Mutex<FusedSpecSlot>],
    codes: &mut [Vec<u16>; LANES_PER_THREAD],
    exp_scratch: &mut Vec<u8>,
    k: Kernels,
) {
    let m = g.m;
    let bits = g.bits;
    let mask = (1u32 << bits) - 1;
    let root = g.mark as usize;
    let mut owner = [ANCHORS; LANES_PER_THREAD];
    let mut state = [0u32; LANES_PER_THREAD];
    let mut active = 0usize;

    for l in 0..LANES_PER_THREAD {
        codes[l].clear();
        let id = next_anchor.fetch_add(1, Ordering::Relaxed);
        if id < ANCHORS {
            owner[l] = id;
            state[l] = initial[id];
            active += 1;
        }
    }
    let mut batch = [[0u16; QUANTUM]; LANES_PER_THREAD];
    while active > 0 {
        if active == LANES_PER_THREAD {
            for step in 0..QUANTUM {
                for l in 0..LANES_PER_THREAD {
                    let x = state[l];
                    batch[l][step] = (x >> bits) as u16;
                    state[l] = links[(x & mask) as usize];
                }
            }
        } else {
            for step in 0..QUANTUM {
                for l in 0..LANES_PER_THREAD {
                    if owner[l] == ANCHORS {
                        continue;
                    }
                    let x = state[l];
                    batch[l][step] = (x >> bits) as u16;
                    state[l] = links[(x & mask) as usize];
                }
            }
        }
        for l in 0..LANES_PER_THREAD {
            let part = owner[l];
            if part == ANCHORS {
                continue;
            }
            let done = (state[l] >> bits) == stop;
            let len = if done {
                batch[l]
                    .iter()
                    .position(|&c| c == stop as u16)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            codes[l].extend_from_slice(&batch[l][..len]);

            if done {
                let x = (state[l] & mask) as usize;
                let offset = (x + m - root) % m;
                let fol = (offset * ANCHORS).div_ceil(m);

                // ZERO-MALLOC, ZERO-REDUNDANT-COPY: spell directly into `sl.out_bytes` and settle IN PLACE!
                {
                    let mut sl_guard = fs_slots[part].lock().unwrap();
                    let sl = &mut *sl_guard;
                    sl.follower = fol;
                    let raw_len = spell_u16_codes_fast(
                        &codes[l],
                        &g.inline16,
                        &g.lens,
                        &g.spelling,
                        &mut sl.out_bytes,
                    );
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
                codes[l].clear();
                let next_id = next_anchor.fetch_add(1, Ordering::Relaxed);
                if next_id < ANCHORS {
                    owner[l] = next_id;
                    state[l] = initial[next_id];
                } else {
                    owner[l] = ANCHORS;
                    active -= 1;
                }
            }
        }
    }
}

fn worker_org3_phase2_copy(
    path: &[usize],
    repaired_heads: &[Option<Vec<u8>>],
    seg_s: usize,
    seg_e: usize,
    byte_off: usize,
    fs_slots: &[Mutex<FusedSpecSlot>],
    out_words: &[AtomicU64],
) -> BoundaryScraps {
    let mut writer = AtomicContigWriter::new(out_words, byte_off);
    for p in seg_s..seg_e {
        let sl = fs_slots[path[p]].lock().unwrap();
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

pub struct Org3SubstageDissection {
    pub anchor_prep_us: f64,
    pub chase_us: f64,
    pub spell_us: f64,
    pub settle_us: f64,
    pub glue_us: f64,
    pub copy_us: f64,
    pub total_us: f64,
    pub qf4_segments: usize,
    pub total_segments: usize,
    pub repaired_seams: usize,
}

/// Exact single-thread (K=1) sub-stage microsecond breakdown of Org3A/Org3B to quantify
/// (1) safe chase + spell overhead vs 0.5.40 `out_tail_tour`, and
/// (2) exact settle savings of `Hybrid(QF4|2T)` + AVX2+PCLMULQDQ vs `TwoTrackNF`.
pub fn dissect_org3_substage(
    graphs: &[OpenBlockGraph],
    use_hybrid: bool,
    reps: usize,
    k: Kernels,
) -> Org3SubstageDissection {
    let mut links = Vec::new();
    let mut initial = [0u32; ANCHORS];
    let mut slots: Vec<FusedSpecSlot> = (0..ANCHORS).map(|_| FusedSpecSlot::default()).collect();
    let mut seg_codes: Vec<Vec<u16>> = (0..ANCHORS).map(|_| Vec::with_capacity(2048)).collect();
    let mut exp_scratch = Vec::with_capacity(32768);
    let mut unified_pool: Vec<TwoTrackNF> = Vec::with_capacity(ANCHORS);
    let max_out = graphs
        .iter()
        .map(|g| g.expected_out.len().max(g.n))
        .max()
        .unwrap_or(0)
        + 64;
    let out_words: Vec<AtomicU64> = (0..max_out.div_ceil(8))
        .map(|_| AtomicU64::new(0))
        .collect();

    let mut t_prep = Vec::with_capacity(reps);
    let mut t_chase = Vec::with_capacity(reps);
    let mut t_spell = Vec::with_capacity(reps);
    let mut t_settle = Vec::with_capacity(reps);
    let mut t_glue = Vec::with_capacity(reps);
    let mut t_copy = Vec::with_capacity(reps);
    let mut last_qf4 = 0usize;
    let mut last_segs = 0usize;
    let mut last_rep = 0usize;

    for r in 0..=reps {
        let (mut ns_prep, mut ns_chase, mut ns_spell, mut ns_settle, mut ns_glue, mut ns_copy) =
            (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut qf4_c, mut seg_c, mut rep_c) = (0usize, 0usize, 0usize);

        for g in graphs {
            // 1. Anchor prep
            let t0 = Instant::now();
            let stop = prepare_anchors_into(g, &mut links, &mut initial).expect("anchors");
            ns_prep += t0.elapsed().as_nanos() as u64;

            // 2. 8-lane safe pointer chase
            let t1 = Instant::now();
            let m = g.m;
            let bits = g.bits;
            let mask = (1u32 << bits) - 1;
            let root = g.mark as usize;
            let mut next_id = 0usize;
            let mut owner = [ANCHORS; LANES_PER_THREAD];
            let mut state = [0u32; LANES_PER_THREAD];
            let mut active = 0usize;
            for l in 0..LANES_PER_THREAD {
                if next_id < ANCHORS {
                    owner[l] = next_id;
                    state[l] = initial[next_id];
                    seg_codes[next_id].clear();
                    next_id += 1;
                    active += 1;
                }
            }
            let mut batch = [[0u16; QUANTUM]; LANES_PER_THREAD];
            while active > 0 {
                if active == LANES_PER_THREAD {
                    for step in 0..QUANTUM {
                        for l in 0..LANES_PER_THREAD {
                            let x = state[l];
                            batch[l][step] = (x >> bits) as u16;
                            state[l] = links[(x & mask) as usize];
                        }
                    }
                } else {
                    for step in 0..QUANTUM {
                        for l in 0..LANES_PER_THREAD {
                            if owner[l] == ANCHORS {
                                continue;
                            }
                            let x = state[l];
                            batch[l][step] = (x >> bits) as u16;
                            state[l] = links[(x & mask) as usize];
                        }
                    }
                }
                for l in 0..LANES_PER_THREAD {
                    let part = owner[l];
                    if part == ANCHORS {
                        continue;
                    }
                    let done = (state[l] >> bits) == stop;
                    let len = if done {
                        batch[l]
                            .iter()
                            .position(|&c| c == stop as u16)
                            .unwrap_or(QUANTUM)
                    } else {
                        QUANTUM
                    };
                    seg_codes[part].extend_from_slice(&batch[l][..len]);
                    if done {
                        let x = (state[l] & mask) as usize;
                        let offset = (x + m - root) % m;
                        slots[part].follower = (offset * ANCHORS).div_ceil(m);
                        if next_id < ANCHORS {
                            owner[l] = next_id;
                            state[l] = initial[next_id];
                            seg_codes[next_id].clear();
                            next_id += 1;
                        } else {
                            owner[l] = ANCHORS;
                            active -= 1;
                        }
                    }
                }
            }
            ns_chase += t1.elapsed().as_nanos() as u64;

            // 3. Spell + 4. Settle (timed per-segment so L1/L2 locality matches fused Org3!)
            for part in 0..ANCHORS {
                let sl = &mut slots[part];
                let ts0 = Instant::now();
                let raw_len = spell_u16_codes_fast(
                    &seg_codes[part],
                    &g.inline16,
                    &g.lens,
                    &g.spelling,
                    &mut sl.out_bytes,
                );
                let ts1 = Instant::now();
                let (summary, crc0_idle, head_idle_out_len, out_len, is_qf4) =
                    speculative_settle_into(
                        &mut sl.out_bytes,
                        raw_len,
                        &mut exp_scratch,
                        &mut sl.head_raw,
                        use_hybrid,
                        &mut sl.cold_nf,
                        k,
                    );
                let ts2 = Instant::now();
                sl.summary = summary;
                sl.crc0_idle = crc0_idle;
                sl.head_idle_out_len = head_idle_out_len;
                sl.out_len = out_len;
                sl.is_qf4 = is_qf4;
                ns_spell += ts1.duration_since(ts0).as_nanos() as u64;
                ns_settle += ts2.duration_since(ts1).as_nanos() as u64;
            }

            // 5. Glue (cycle trace + summary scan + seam repair + GF(2) CRC combine)
            let tg0 = Instant::now();
            let mut follower = [ANCHORS; ANCHORS];
            unified_pool.clear();
            for i in 0..ANCHORS {
                let sl = &mut slots[i];
                follower[i] = sl.follower;
                if let Some(nf) = sl.cold_nf {
                    let idx = unified_pool.len() as u32;
                    unified_pool.push(nf);
                    sl.summary.tag_or_bits = PROMOTED_TAG | idx;
                }
                if sl.is_qf4 {
                    qf4_c += 1;
                }
            }
            let path = trace_cycle_from_root(&follower).expect("cycle trace");
            let n_segs = path.len();
            seg_c += n_segs;
            let mut repaired_heads = vec![None; n_segs];
            let mut cur_st = RleState::IDLE;
            let mut crc_reg = !0u32;
            for (pos, &id) in path.iter().enumerate() {
                let sl = &slots[id];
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
                cur_st = nst;
            }
            assert!(!cur_st.is_pending());
            let final_crc = !crc_reg;
            ns_glue += tg0.elapsed().as_nanos() as u64;
            assert_eq!(final_crc, g.expected_crc);

            // 6. Contiguous copy
            let tc0 = Instant::now();
            let mut writer = AtomicContigWriter::new(&out_words, 0);
            for (pos, &id) in path.iter().enumerate() {
                let sl = &slots[id];
                let slice = &sl.out_bytes[..sl.out_len];
                if let Some(ref head) = repaired_heads[pos] {
                    writer.write(head);
                    writer.write(&slice[sl.head_idle_out_len as usize..]);
                } else {
                    writer.write(slice);
                }
            }
            let sc = writer.finish();
            merge_boundary_scraps(&out_words, &[sc]);
            ns_copy += tc0.elapsed().as_nanos() as u64;
            assert!(verify_atomic_out_eq(&out_words, &g.expected_out));
        }

        if r > 0 {
            t_prep.push(ns_prep);
            t_chase.push(ns_chase);
            t_spell.push(ns_spell);
            t_settle.push(ns_settle);
            t_glue.push(ns_glue);
            t_copy.push(ns_copy);
        }
        last_qf4 = qf4_c;
        last_segs = seg_c;
        last_rep = rep_c;
    }

    let med = |v: &mut Vec<u64>| {
        v.sort_unstable();
        v[v.len() / 2] as f64 / 1000.0
    };
    let anchor_prep_us = med(&mut t_prep);
    let chase_us = med(&mut t_chase);
    let spell_us = med(&mut t_spell);
    let settle_us = med(&mut t_settle);
    let glue_us = med(&mut t_glue);
    let copy_us = med(&mut t_copy);
    Org3SubstageDissection {
        anchor_prep_us,
        chase_us,
        spell_us,
        settle_us,
        glue_us,
        copy_us,
        total_us: anchor_prep_us + chase_us + spell_us + settle_us + glue_us + copy_us,
        qf4_segments: last_qf4,
        total_segments: last_segs,
        repaired_seams: last_rep,
    }
}
