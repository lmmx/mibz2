//! Count-pinned Open construction, anchor-rooted K-lane literal-island contraction,
//! reduced-cycle direct post-RLE1 emission, and `#3053` Tape+Cursor export.
//!
//! Compiled as `src/open/anchor_islands.rs` inside the isolated scratch overlay build;
//! zero modifications to repository `src/`.

#![forbid(unsafe_code)]

use super::{
    emit, long_word, maximal, outq, starts, wire_fwd_edges, Cap, Counts, First, Kernel, INLINE,
    LIMIT, LONG,
};

pub const NO_ANCHOR: u32 = u32::MAX;
pub const NO_COUNT: u16 = u16::MAX;
const COUNT_BIT: u32 = 1 << 31;
const MAX_ISLAND_BYTES: usize = 240;
const MAX_ISLAND_STEPS: usize = 256;

/// Compact 16-byte contracted anchor record (4 records per 64-byte cache line).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct AnchorRec {
    /// Open dictionary code for this anchor's outgoing wide spell (or literal).
    pub code: u32,
    /// Byte offset of this anchor's contracted literal island in `literal_pool`.
    pub island_off: u32,
    /// Index of the next anchor in the reduced cycle (`0..num_anchors`).
    pub next_anchor: u32,
    /// Length in bytes of the literal island (`0..=256`).
    pub island_len: u16,
    /// If `next_anchor` is an accepted RLE1 count singleton, its count value (`0..=255`);
    /// otherwise `NO_COUNT` (`0xFFFF`).
    pub count_val: u16,
}

/// Statistics for one block's contraction (for structural census and cost ledger).
#[derive(Clone, Copy, Debug, Default)]
pub struct ContractStats {
    pub m: usize,
    pub num_anchors: usize,
    pub dynamic_continuations: usize,
    pub literal_bytes: usize,
    pub dict_bytes: usize,
    pub num_words: usize,
    pub count_pins: usize,
    pub reduced_steps: usize,
    pub peak_scratch_bytes: usize,
}

/// Reusable scratch buffers for anchor-rooted contraction across blocks.
#[derive(Default)]
pub struct AnchorScratch {
    pub anchor_id: Vec<u32>,
    pub anchor_rows: Vec<u32>,
    /// Count value per retained row for count-tagged anchors (indexed by anchor_id).
    pub anchor_count_val: Vec<u16>,
    pub anchors: Vec<AnchorRec>,
    pub literal_pool: Vec<u8>,
    pub count_marks: Vec<(u32, u8)>,
    pub code_pool_off: Vec<u32>,
}

/// Exported `#3053`-compatible Tape + Cursor representation for apples-to-apples comparison.
#[derive(Clone, Default)]
pub struct ExportedTape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u32)>,
    pub n: usize,
    pub exact_out_len: usize,
}

impl ExportedTape {
    /// Exact `#3053` `Cursor::direct_into` evaluator (guarded 32-byte overlapping stores + sparse fills).
    pub fn eval_into(&self, out: &mut Vec<u8>) {
        out.resize(self.exact_out_len.max(self.n) + 32, 0);
        let mut x = 0usize;
        let mut start = 0usize;
        for &(stop, count_off) in &self.stops {
            let stop = stop as usize;
            x = burst32(&self.ops[start..stop], &self.pool, out, x);
            let rep = out[x - 1];
            let cnt = self.pool[count_off as usize] as usize;
            out[x..x + cnt].fill(rep);
            x += cnt;
            start = stop;
        }
        x = burst32(&self.ops[start..], &self.pool, out, x);
        out.truncate(x);
    }

    pub fn total_bytes(&self) -> usize {
        self.pool.len() + self.ops.len() * 4 + self.stops.len() * 8
    }
}

#[inline(always)]
fn burst32(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

/// Split a maximal run `(c, pos, width)` at `p` (primary) and at all `pins` falling inside
/// `[pos, pos + width)`.
/// - If `width <= limit`, the whole run is retained; we simply record `mark` and any `count_marks`.
/// - If `width > limit`, any `p` or pin inside `[pos, pos + width)` is carved out as a retained
///   singleton, while the remaining sub-intervals stay thick strips.
#[inline]
#[allow(clippy::too_many_arguments)]
fn take_pinned_run(
    pass: &mut super::Pass<'_>,
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    pins: &[(u32, u8)],
    pin_idx: &mut usize,
    count_marks: &mut Vec<(u32, u8)>,
) {
    let end = pos + width;
    let has_p = p.wrapping_sub(pos) < width;
    let has_pin = *pin_idx < pins.len() && pins[*pin_idx].0 < end;

    if !has_pin {
        pass.take::<true>(c, pos, width, p, limit);
        return;
    }

    if width <= limit {
        // Whole run is retained (`keep = true`); record every pin's retained rank!
        let m_base = pass.f.m;
        while *pin_idx < pins.len() && pins[*pin_idx].0 < end {
            let (r5, val) = pins[*pin_idx];
            debug_assert!(r5 >= pos && r5 < end);
            debug_assert_eq!(val, c);
            count_marks.push((m_base + (r5 - pos), val));
            *pin_idx += 1;
        }
        pass.f.runs += 1;
        pass.piece::<true>(c, pos, width, true, p);
        return;
    }

    // Thick run containing at least one count pin (and possibly `p` as well).
    pass.f.runs += 1;
    let mut cur = pos;
    let mut p_done = !has_p;
    while cur < end {
        let next_pin = if *pin_idx < pins.len() && pins[*pin_idx].0 < end {
            pins[*pin_idx].0
        } else {
            u32::MAX
        };
        let next_p = if !p_done { p } else { u32::MAX };
        let cut = next_pin.min(next_p);
        if cut == u32::MAX {
            pass.piece::<true>(c, cur, end - cur, false, p);
            break;
        }
        if cur < cut {
            pass.piece::<true>(c, cur, cut - cur, false, p);
        }
        // Emit singleton at `cut` (retained!)
        let m_sing = pass.f.m;
        if cut == next_pin {
            let (r5, val) = pins[*pin_idx];
            debug_assert_eq!(r5, cut);
            debug_assert_eq!(val, c);
            count_marks.push((m_sing, val));
            *pin_idx += 1;
        }
        if cut == next_p {
            p_done = true;
        }
        pass.piece::<true>(c, cut, 1, true, p);
        cur = cut + 1;
    }
}

/// Outcome of constructing a count-pinned Open graph on one block.
#[derive(Clone, Copy, Debug)]
pub struct PinnedGraphMeta {
    pub stats: Counts,
    pub mark: u32,
    pub bits: u32,
    pub wide: bool,
}

impl Kernel {
    /// Construct Open's retained forward-edge graph with `count_rows` (`(r5, count_val)`, sorted
    /// ascending by `r5`) pinned as retained singletons alongside `p`.
    /// Always wires forward edges (never XOR), so both direct emission and anchor contraction
    /// can read `edges[u] = (code << bits) | next_u` directly.
    #[allow(clippy::too_many_arguments)]
    pub fn construct_pinned(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        count_rows: &[(u32, u8)],
        out: &mut Vec<u8>,
        count_marks: &mut Vec<(u32, u8)>,
    ) -> PinnedGraphMeta {
        count_marks.clear();
        out.resize(n as usize + INLINE, 0);

        let (f, ns, heads) = if count_rows.is_empty() && injective && limit == LIMIT {
            let (f, ns, heads, over) =
                self.construct_first_slot8(records, p, Cap::NONE, &mut out[..]);
            assert!(!over);
            (f, ns, heads)
        } else {
            let mut pass = self.begin(&mut out[..], Cap::NONE.m, Cap::NONE.strips);
            let mut pin_idx = 0usize;
            maximal(records, |c, pos, width| {
                take_pinned_run(
                    &mut pass,
                    c,
                    pos,
                    width,
                    p,
                    limit,
                    count_rows,
                    &mut pin_idx,
                    count_marks,
                );
            });
            debug_assert_eq!(pin_idx, count_rows.len());
            let ns = pass.ns;
            let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
            assert!(!over);
            (f, ns, heads)
        };

        // Run Open's exact induction + forward edge wiring (identical to `Kernel::finish`, but
        // always wiring forward edges even when `lanes::fits` would be false).
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte: _,
            runs,
        } = f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);
        let need = self.arena_words(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        self.tiles.clear();
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        self.offsets.clear();
        let cursors = self.induced(ns, n, &thin, &mut stats);
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
            &out[..],
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );
        // Ensure count_marks are sorted by retained rank `u` for fast lookup.
        count_marks.sort_unstable_by_key(|&(u, _)| u);
        PinnedGraphMeta {
            stats,
            mark,
            bits,
            wide,
        }
    }

    /// Arm `A_direct`: uncontracted 1-pass direct post-RLE1 emission from the count-pinned
    /// Open graph. Returns `true` if completed cleanly (non-periodic), `false` if periodic
    /// short cycle detected (caller falls back to raw emit + `rle::unrle`).
    pub fn emit_direct_rle1(
        &mut self,
        meta: PinnedGraphMeta,
        count_marks: &[(u32, u8)],
        exact_out_len: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = meta.stats.retained;
        let n = meta.stats.n;
        let bits = meta.bits;
        let mask = (1u32 << bits) - 1;
        let can_tag = !meta.wide && (self.lens.len() - 1) <= ((u32::MAX >> 1) >> bits) as usize;

        out.resize(exact_out_len.max(n) + 32, 0);
        let mut at = 0usize;
        let mut raw_written = 0usize;

        if can_tag {
            for &(u, _) in count_marks {
                self.edges[u as usize] |= COUNT_BIT;
            }
            let mut j = meta.mark;
            let mut edge = self.edges[j as usize] & !COUNT_BIT;
            for _ in 0..m {
                let code = (edge >> bits) as usize;
                let next = edge & mask;
                let len = self.lens[code];
                if len != LONG {
                    out[at..at + INLINE].copy_from_slice(&self.inline16[code]);
                    let l = usize::from(len);
                    at += l;
                    raw_written += l;
                } else {
                    let word = long_word(&self.inline16[code], &self.spelling);
                    let l = word.len();
                    out[at..at + l].copy_from_slice(word);
                    at += l;
                    raw_written += l;
                }
                let next_edge = self.edges[next as usize];
                if (next_edge & COUNT_BIT) != 0 {
                    // Cold branch (~28 times per block): drop trailing count byte, fill repeats.
                    let idx = count_marks
                        .binary_search_by_key(&next, |&(u, _)| u)
                        .expect("tagged count mark");
                    let cnt = count_marks[idx].1 as usize;
                    at -= 1;
                    let rep = out[at - 1];
                    out[at..at + cnt].fill(rep);
                    at += cnt;
                }
                j = next;
                edge = next_edge & !COUNT_BIT;
                if j == meta.mark || raw_written >= n {
                    break;
                }
            }
            for &(u, _) in count_marks {
                self.edges[u as usize] &= !COUNT_BIT;
            }
        } else {
            // Wide/fallback path: check `count_marks` via binary search only when non-empty.
            let mut j = meta.mark;
            for _ in 0..m {
                let edge = self.edges[j as usize];
                let code = if meta.wide {
                    self.extra[j as usize] as usize
                } else {
                    (edge >> bits) as usize
                };
                let next = edge & mask;
                let len = self.lens[code];
                if len != LONG {
                    out[at..at + INLINE].copy_from_slice(&self.inline16[code]);
                    let l = usize::from(len);
                    at += l;
                    raw_written += l;
                } else {
                    let word = long_word(&self.inline16[code], &self.spelling);
                    let l = word.len();
                    out[at..at + l].copy_from_slice(word);
                    at += l;
                    raw_written += l;
                }
                if !count_marks.is_empty() {
                    if let Ok(idx) = count_marks.binary_search_by_key(&next, |&(u, _)| u) {
                        let cnt = count_marks[idx].1 as usize;
                        at -= 1;
                        let rep = out[at - 1];
                        out[at..at + cnt].fill(rep);
                        at += cnt;
                    }
                }
                j = next;
                if j == meta.mark || raw_written >= n {
                    break;
                }
            }
        }

        if raw_written < n {
            // Periodic short cycle: caller falls back to raw emit + repeat + unrle.
            return false;
        }
        debug_assert_eq!(raw_written, n);
        debug_assert_eq!(at, exact_out_len);
        out.truncate(at);
        true
    }

    /// Raw pre-RLE1 emission fallback for periodic blocks (`raw_written < n`).
    pub fn emit_raw_fallback(&self, meta: PinnedGraphMeta, out: &mut Vec<u8>) {
        emit(
            &self.edges[..meta.stats.retained],
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            meta.stats.n,
            meta.mark,
            meta.bits,
            out,
        );
    }

    /// Phase 1: Anchor-rooted K-lane parallel literal-island contraction directly on Open's
    /// retained graph. Constructs L2-hot literal islands and the reduced anchor cycle `pi_S`
    /// without enumerating the full inverse geometry (`Lap`) or using `HashMap` interning.
    #[allow(clippy::too_many_arguments)]
    pub fn contract_anchors<const K: usize>(
        &self,
        meta: PinnedGraphMeta,
        count_marks: &[(u32, u8)],
        l_min: u8,
        scratch: &mut AnchorScratch,
    ) -> (u32, ContractStats) {
        let m = meta.stats.retained;
        let bits = meta.bits;
        let mask = (1u32 << bits) - 1;
        let edges = &self.edges[..m];
        let extra = &self.extra;
        let inline16 = &self.inline16;
        let lens = &self.lens;

        // 1. Identify anchor rows S = {mark} U {count singletons} U {u : word_len(u) >= l_min}.
        scratch.anchor_id.clear();
        scratch.anchor_id.resize(m, NO_ANCHOR);
        scratch.anchor_rows.clear();
        scratch.anchor_count_val.clear();
        scratch.literal_pool.clear();

        // Always anchor `mark` at ID 0!
        scratch.anchor_id[meta.mark as usize] = 0;
        scratch.anchor_rows.push(meta.mark);
        scratch.anchor_count_val.push(NO_COUNT);

        // Anchor all count singletons (note: `mark` itself could be a count singleton!).
        for &(u, val) in count_marks {
            let aid = scratch.anchor_id[u as usize];
            if aid != NO_ANCHOR {
                scratch.anchor_count_val[aid as usize] = u16::from(val);
            } else {
                let id = scratch.anchor_rows.len() as u32;
                scratch.anchor_id[u as usize] = id;
                scratch.anchor_rows.push(u);
                scratch.anchor_count_val.push(u16::from(val));
            }
        }

        // Single linear pass over `edges[0..m]` to anchor every row whose thick spell has len >= l_min.
        if !meta.wide {
            for (u, &edge) in edges.iter().enumerate() {
                let code = (edge >> bits) as usize;
                if code >= 256 {
                    let l = lens[code];
                    if l >= l_min || l == LONG {
                        if scratch.anchor_id[u] == NO_ANCHOR {
                            let id = scratch.anchor_rows.len() as u32;
                            scratch.anchor_id[u] = id;
                            scratch.anchor_rows.push(u as u32);
                            scratch.anchor_count_val.push(NO_COUNT);
                        }
                    }
                }
            }
        } else {
            for (u, &code_u32) in extra.iter().enumerate() {
                let code = code_u32 as usize;
                if code >= 256 {
                    let l = lens[code];
                    if l >= l_min || l == LONG {
                        if scratch.anchor_id[u] == NO_ANCHOR {
                            let id = scratch.anchor_rows.len() as u32;
                            scratch.anchor_id[u] = id;
                            scratch.anchor_rows.push(u as u32);
                            scratch.anchor_count_val.push(NO_COUNT);
                        }
                    }
                }
            }
        }

        let initial_anchors = scratch.anchor_rows.len();
        scratch.anchors.clear();
        scratch
            .anchors
            .resize(initial_anchors, AnchorRec::default());

        // 2. Unordered K-lane parallel contraction of short non-anchor paths.
        #[derive(Clone)]
        struct Lane {
            active: bool,
            aid: u32,
            code: u32,
            cur: u32,
            len: usize,
            steps: usize,
            buf: [u8; 272],
        }
        impl Default for Lane {
            fn default() -> Self {
                Self {
                    active: false,
                    aid: 0,
                    code: 0,
                    cur: 0,
                    len: 0,
                    steps: 0,
                    buf: [0; 272],
                }
            }
        }

        let mut lanes: [Lane; K] = std::array::from_fn(|_| Lane::default());
        let mut next_root = 0usize;
        let mut active_count = 0usize;

        // Helper closure to seed an idle lane with the next uncontracted anchor.
        let seed_lane = |lane: &mut Lane,
                         next_root: &mut usize,
                         active_count: &mut usize,
                         scratch: &mut AnchorScratch| {
            while *next_root < scratch.anchor_rows.len() {
                let aid = *next_root as u32;
                let u = scratch.anchor_rows[*next_root];
                *next_root += 1;
                let edge = edges[u as usize];
                let code = if meta.wide {
                    extra[u as usize]
                } else {
                    edge >> bits
                };
                let nxt = edge & mask;
                let nxt_aid = scratch.anchor_id[nxt as usize];
                if nxt_aid != NO_ANCHOR {
                    // Immediate anchor-to-anchor transition (empty literal island!).
                    scratch.anchors[aid as usize] = AnchorRec {
                        code,
                        island_off: 0,
                        next_anchor: nxt_aid,
                        island_len: 0,
                        count_val: scratch.anchor_count_val[nxt_aid as usize],
                    };
                    continue;
                }
                lane.active = true;
                lane.aid = aid;
                lane.code = code;
                lane.cur = nxt;
                lane.len = 0;
                lane.steps = 0;
                *active_count += 1;
                return;
            }
            lane.active = false;
        };

        for lane in &mut lanes {
            seed_lane(lane, &mut next_root, &mut active_count, scratch);
        }

        while active_count > 0 {
            // Issue K independent `edges[cur]` loads per outer iteration!
            let mut fetched = [0u32; K];
            for k in 0..K {
                if lanes[k].active {
                    fetched[k] = edges[lanes[k].cur as usize];
                }
            }
            for k in 0..K {
                if !lanes[k].active {
                    continue;
                }
                let lane = &mut lanes[k];
                let edge = fetched[k];
                let code = if meta.wide {
                    extra[lane.cur as usize] as usize
                } else {
                    (edge >> bits) as usize
                };
                let nxt = edge & mask;
                let l = usize::from(lens[code]);
                // Non-anchor nodes strictly have `len < l_min <= 16` (so never LONG!).
                debug_assert!(lens[code] != LONG && lane.len + INLINE <= lane.buf.len());
                lane.buf[lane.len..lane.len + INLINE].copy_from_slice(&inline16[code]);
                lane.len += l;
                lane.steps += 1;
                lane.cur = nxt;

                let mut hit = scratch.anchor_id[nxt as usize];
                if hit == NO_ANCHOR
                    && (lane.len >= MAX_ISLAND_BYTES || lane.steps >= MAX_ISLAND_STEPS)
                {
                    // Promote `nxt` to a dynamic continuation anchor to keep islands <= 256 B
                    // and guarantee termination on any disjoint short cycle.
                    let new_id = scratch.anchor_rows.len() as u32;
                    scratch.anchor_id[nxt as usize] = new_id;
                    scratch.anchor_rows.push(nxt);
                    scratch.anchor_count_val.push(NO_COUNT);
                    scratch.anchors.push(AnchorRec::default());
                    hit = new_id;
                }

                if hit != NO_ANCHOR {
                    let off = scratch.literal_pool.len() as u32;
                    scratch
                        .literal_pool
                        .extend_from_slice(&lane.buf[..lane.len]);
                    scratch.anchors[lane.aid as usize] = AnchorRec {
                        code: lane.code,
                        island_off: off,
                        next_anchor: hit,
                        island_len: lane.len as u16,
                        count_val: scratch.anchor_count_val[hit as usize],
                    };
                    lane.active = false;
                    active_count -= 1;
                    seed_lane(lane, &mut next_root, &mut active_count, scratch);
                }
            }
        }

        // Pad literal pool with 32 zero bytes for guarded 32-byte overlapping stores in Phase 2.
        let literal_bytes = scratch.literal_pool.len();
        scratch.literal_pool.extend_from_slice(&[0u8; 32]);

        let num_anchors = scratch.anchors.len();
        let stats = ContractStats {
            m,
            num_anchors,
            dynamic_continuations: num_anchors - initial_anchors,
            literal_bytes,
            dict_bytes: self.spelling.len() + self.inline16.len() * INLINE,
            num_words: self.lens.len().saturating_sub(256),
            count_pins: count_marks.len(),
            reduced_steps: 0,
            peak_scratch_bytes: scratch.anchors.len() * std::mem::size_of::<AnchorRec>()
                + literal_bytes
                + m * 4,
        };
        (0u32, stats)
    }

    /// Phase 2: Reduced-cycle direct post-RLE1 emission from contracted anchors into final `out`.
    /// Returns `Some(steps)` on normal completion, or `None` if a periodic short cycle is detected.
    pub fn emit_contracted_direct(
        &self,
        meta: PinnedGraphMeta,
        mark_aid: u32,
        scratch: &AnchorScratch,
        exact_out_len: usize,
        out: &mut Vec<u8>,
    ) -> Option<usize> {
        let n = meta.stats.n;
        let anchors = &scratch.anchors;
        let pool = &scratch.literal_pool;
        let inline16 = &self.inline16;
        let lens = &self.lens;
        let spelling = &self.spelling;

        out.resize(exact_out_len.max(n) + 32, 0);
        let mut at = 0usize;
        let mut raw_written = 0usize;
        let mut aid = mark_aid;
        let mut steps = 0usize;

        for _ in 0..anchors.len() {
            let rec = anchors[aid as usize];
            steps += 1;

            // 1. Emit anchor's wide spell directly from Open's dictionary (zero copy into pool!).
            let code = rec.code as usize;
            let l = lens[code];
            if l != LONG {
                out[at..at + INLINE].copy_from_slice(&inline16[code]);
                let wl = usize::from(l);
                at += wl;
                raw_written += wl;
            } else {
                let word = long_word(&inline16[code], spelling);
                let wl = word.len();
                out[at..at + wl].copy_from_slice(word);
                at += wl;
                raw_written += wl;
            }

            // 2. Emit contracted literal island using guarded 32-byte overlapping stores.
            let ilen = usize::from(rec.island_len);
            if ilen > 0 {
                let mut p = rec.island_off as usize;
                let mut rem = ilen;
                while rem > 32 {
                    out[at..at + 32].copy_from_slice(&pool[p..p + 32]);
                    at += 32;
                    p += 32;
                    rem -= 32;
                }
                out[at..at + 32].copy_from_slice(&pool[p..p + 32]);
                at += rem;
                raw_written += ilen;
            }

            // 3. Sparse count action (cold: fires ~28 times per block!).
            if rec.count_val != NO_COUNT {
                at -= 1;
                let rep = out[at - 1];
                let cnt = usize::from(rec.count_val);
                out[at..at + cnt].fill(rep);
                at += cnt;
            }

            aid = rec.next_anchor;
            if aid == mark_aid || raw_written >= n {
                break;
            }
        }

        if raw_written < n {
            return None;
        }
        debug_assert_eq!(raw_written, n);
        debug_assert_eq!(at, exact_out_len);
        out.truncate(at);
        Some(steps)
    }

    /// Export a `#3053`-compatible `ExportedTape` (`Tape + Cursor`) directly from contracted
    /// anchors, using Open's already-deduplicated dictionary codes (ZERO `HashMap` interning!).
    pub fn export_island_tape(
        &self,
        meta: PinnedGraphMeta,
        mark_aid: u32,
        scratch: &mut AnchorScratch,
        exact_out_len: usize,
    ) -> Option<ExportedTape> {
        let n = meta.stats.n;
        let anchors = &scratch.anchors;
        let lpool = &scratch.literal_pool;
        let inline16 = &self.inline16;
        let lens = &self.lens;
        let spelling = &self.spelling;

        scratch.code_pool_off.clear();
        scratch.code_pool_off.resize(lens.len(), u32::MAX);

        let mut tape = ExportedTape {
            pool: Vec::with_capacity(scratch.literal_pool.len() + self.spelling.len() + 64),
            ops: Vec::with_capacity(anchors.len() * 2),
            stops: Vec::new(),
            n,
            exact_out_len,
        };

        let mut raw_written = 0usize;
        let mut aid = mark_aid;

        for _ in 0..anchors.len() {
            let rec = anchors[aid as usize];
            let has_stop = rec.count_val != NO_COUNT;
            let ilen = usize::from(rec.island_len);

            // 1. Wide spell from Open's deduplicated code table (indexed O(1) by `code`).
            let code = rec.code as usize;
            let l = lens[code];
            let word: &[u8] = if l != LONG {
                &inline16[code][..usize::from(l)]
            } else {
                long_word(&inline16[code], spelling)
            };
            let wlen = word.len();
            raw_written += wlen + ilen;

            // Emit wide spell ops (if count stop lands at end of wide spell because ilen == 0,
            // omit the final count byte from ops and record a stop pointing to it in `pool`).
            let spell_emit_len = if has_stop && ilen == 0 {
                wlen - 1
            } else {
                wlen
            };
            let spell_off = {
                let existing = scratch.code_pool_off[code];
                if existing != u32::MAX {
                    existing
                } else {
                    let off = tape.pool.len() as u32;
                    tape.pool.extend_from_slice(word);
                    scratch.code_pool_off[code] = off;
                    off
                }
            };
            push_ops(&mut tape.ops, spell_off, spell_emit_len);

            if ilen > 0 {
                let island_emit_len = if has_stop { ilen - 1 } else { ilen };
                let ioff = tape.pool.len() as u32;
                let src_off = rec.island_off as usize;
                tape.pool.extend_from_slice(&lpool[src_off..src_off + ilen]);
                push_ops(&mut tape.ops, ioff, island_emit_len);
                if has_stop {
                    tape.stops
                        .push((tape.ops.len() as u32, ioff + island_emit_len as u32));
                }
            } else if has_stop {
                tape.stops
                    .push((tape.ops.len() as u32, spell_off + spell_emit_len as u32));
            }

            aid = rec.next_anchor;
            if aid == mark_aid || raw_written >= n {
                break;
            }
        }

        if raw_written < n {
            return None;
        }
        tape.pool.extend_from_slice(&[0u8; 32]);
        Some(tape)
    }

    /// Rescue 1: Fuse diagonal-run capture (`L == F`) directly into Open's Pass 1 (zero
    /// separate Pass A, zero `seen[256]` array: uses Open's own `Slot8` thin counts +
    /// `thick_rows`). Immediately finishes Pass B/C1/C2, maps count rows to retained ranks
    /// via `r5 - thick_before` in O(#strips + #counts), and falls back cleanly to
    /// `construct_pinned` only on the rare block where an accepted count sits inside a thick strip.
    /// Returns `(meta, exact_out_len, fell_back_to_pinned, diag_finish_ns_placeholder)`.
    #[allow(clippy::too_many_arguments)]
    pub fn construct_fused_pinned(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
        diag_scratch: &mut super::diag_counts::DiagScratch,
        count_marks: &mut Vec<(u32, u8)>,
    ) -> (PinnedGraphMeta, usize, bool) {
        count_marks.clear();
        out.resize(n as usize + INLINE, 0);

        let mut first_bkt = [0u32; 257];
        for a in 0..256 {
            first_bkt[a + 1] = first_bkt[a] + counts[a];
        }
        diag_scratch.reset_for_fused();

        // Fused Pass 1: Open's `Slot8` queues + strips + diagonal-run capture (`a == cur_f`).
        let mut slots = [outq::Slot8::default(); 256];
        let mut meta_q = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            &mut self.spill,
            Cap::NONE.m,
        );
        let mut st = super::StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: Cap::NONE.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };

        let mut cur_f = 0usize;
        while cur_f < 256 && first_bkt[cur_f + 1] == 0 {
            cur_f += 1;
        }
        let mut f_end = first_bkt[cur_f + 1];
        diag_scratch.set_base_rank(cur_f, 0);

        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();

        if injective && limit == LIMIT {
            const BATCH: usize = 256;
            while i < total_recs {
                let end_i = (i + BATCH).min(total_recs);
                let chunk_recs = (end_i - i) as u32;
                let max_span = chunk_recs * 127;
                let same_bucket = pos + max_span <= f_end;
                let no_mark = pos > p || (p - pos) >= max_span;
                let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;

                if same_bucket && no_mark && no_epoch {
                    // Ultra-hot fused batch: stays inside single F-bucket `cur_f`, no mark, no epoch!
                    let cf = cur_f;
                    let slice = &records[..end_i];
                    while i < slice.len() {
                        let rec = slice[i];
                        let w = u32::from(rec & 0xFF);
                        let a = usize::from(rec >> 8);
                        i += 1;
                        if w <= LIMIT {
                            if a == cf {
                                let seen_a = meta_q.thin_of(&slots, a) + st.thick_rows[a];
                                diag_scratch.push_diag_run(a, pos, w, seen_a);
                            }
                            let s = slots[a];
                            let next_cur = s.cur + (w << 1);
                            if next_cur <= s.end {
                                let cur = s.cur as usize;
                                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                                slots[a].cur = next_cur;
                            } else {
                                meta_q.push_slow(out, &mut slots, a, m, w);
                            }
                            m += w;
                            pos += w;
                        } else {
                            let mut width = w;
                            if width == 127 {
                                let c_hi = rec & 0xFF00;
                                while i < records.len() && (records[i] & 0xFF00) == c_hi {
                                    width += u32::from(records[i] & 0xFF);
                                    i += 1;
                                    st.merged += 1;
                                }
                            }
                            let thin_a = meta_q.thin_of(&slots, a);
                            let seen_a = thin_a + st.thick_rows[a];
                            if pos + width <= f_end {
                                if a == cf {
                                    diag_scratch.push_diag_run(a, pos, width, seen_a);
                                }
                            } else {
                                let mut dpos = pos;
                                let mut drem = width;
                                let mut dseen = seen_a;
                                while drem > 0 {
                                    let take = drem.min(f_end - dpos);
                                    if a == cur_f {
                                        diag_scratch.push_diag_run(a, dpos, take, dseen);
                                    }
                                    dseen += take;
                                    dpos += take;
                                    drem -= take;
                                    if dpos == f_end && dpos < n {
                                        cur_f += 1;
                                        while cur_f < 256 && first_bkt[cur_f + 1] == f_end {
                                            cur_f += 1;
                                        }
                                        f_end = first_bkt[cur_f + 1];
                                        let bseen = if cur_f == a {
                                            dseen
                                        } else {
                                            meta_q.thin_of(&slots, cur_f) + st.thick_rows[cur_f]
                                        };
                                        diag_scratch.set_base_rank(cur_f, bseen);
                                    }
                                }
                            }
                            if p.wrapping_sub(pos) >= width {
                                st.push_strip(a as u8, pos, width, thin_a);
                            } else {
                                let end = pos + width;
                                if pos < p {
                                    st.push_strip(a as u8, pos, p - pos, thin_a);
                                }
                                st.mark = m;
                                st.mark_byte = a as u8;
                                meta_q.push_slow(out, &mut slots, a, m, 1);
                                m += 1;
                                if p + 1 < end {
                                    let thin_a2 = meta_q.thin_of(&slots, a);
                                    st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
                                }
                            }
                            pos += width;
                            if cur_f != cf {
                                break;
                            }
                        }
                    }
                } else {
                    // Boundary/mark/epoch batch: exact bucket straddle handling.
                    let slice = &records[..end_i];
                    while i < slice.len() {
                        let rec = slice[i];
                        let w0 = u32::from(rec & 0xFF);
                        let a = usize::from(rec >> 8);
                        i += 1;
                        let mut width = w0;
                        if width > LIMIT && width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < records.len() && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                                st.merged += 1;
                            }
                        }
                        let thin_a = meta_q.thin_of(&slots, a);
                        let seen_a_before = thin_a + st.thick_rows[a];
                        // Record any diagonal portion of `[pos, pos + width)`
                        {
                            let mut dpos = pos;
                            let mut drem = width;
                            let mut dseen = seen_a_before;
                            while drem > 0 {
                                let take = drem.min(f_end - dpos);
                                if a == cur_f {
                                    diag_scratch.push_diag_run(a, dpos, take, dseen);
                                }
                                dseen += take;
                                dpos += take;
                                drem -= take;
                                if dpos == f_end && dpos < n {
                                    cur_f += 1;
                                    while cur_f < 256 && first_bkt[cur_f + 1] == f_end {
                                        cur_f += 1;
                                    }
                                    f_end = first_bkt[cur_f + 1];
                                    let bseen = if cur_f == a {
                                        dseen
                                    } else {
                                        meta_q.thin_of(&slots, cur_f) + st.thick_rows[cur_f]
                                    };
                                    diag_scratch.set_base_rank(cur_f, bseen);
                                }
                            }
                        }
                        // Now perform Open's exact Pass 1 action on `(a, pos, width)`
                        if width <= LIMIT {
                            if p.wrapping_sub(pos) < width {
                                st.mark = m + (p - pos);
                                st.mark_byte = a as u8;
                            }
                            let s = slots[a];
                            let next_cur = s.cur + (width << 1);
                            let epoch_ok = (m & (outq::EPOCH - 1)) + width < outq::EPOCH;
                            if next_cur <= s.end && epoch_ok {
                                let cur = s.cur as usize;
                                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                                slots[a].cur = next_cur;
                            } else {
                                meta_q.push_slow(out, &mut slots, a, m, width);
                            }
                            m += width;
                            pos += width;
                        } else if p.wrapping_sub(pos) >= width {
                            st.push_strip(a as u8, pos, width, thin_a);
                            pos += width;
                        } else {
                            let end = pos + width;
                            if pos < p {
                                st.push_strip(a as u8, pos, p - pos, thin_a);
                            }
                            st.mark = m;
                            st.mark_byte = a as u8;
                            meta_q.push_slow(out, &mut slots, a, m, 1);
                            m += 1;
                            if p + 1 < end {
                                let thin_a2 = meta_q.thin_of(&slots, a);
                                st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
                            }
                            pos += width;
                        }
                    }
                }
            }
        } else {
            // Non-injective or non-default LIMIT: fall back to clean separate diag + construct_pinned
            let d = diag_scratch.acquire_from_runs(records, counts, n, p, true);
            let ext = d.exact_extent.expect("valid extent");
            let meta = self.construct_pinned(
                records,
                injective,
                n,
                p,
                limit,
                &d.count_rows,
                out,
                count_marks,
            );
            return (meta, ext, true);
        }

        let thin = meta_q.all_thin(&slots);
        let heads = meta_q.heads();
        assert!(!meta_q.over());
        let ns = st.ns;
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };

        // Finish Pass B + Pass C1 + Pass C2 using the ALREADY-COLLECTED `diag_runs`!
        let d = diag_scratch.finish_from_diag(records, &first_bkt, n, p, true);
        let ext = d.exact_extent.expect("valid extent");

        // Map every `r5` in `d.count_rows` to its retained rank `r5 - thick_before` by merging
        // with `self.edges[0..3*ns]` (sorted ascending by `from`).
        let mut hit_thick = false;
        if !d.count_rows.is_empty() {
            let mut si = 0usize;
            let mut thick_before = 0u32;
            for &(r5, val) in &d.count_rows {
                while si < ns {
                    let s_from = self.edges[3 * si];
                    let s_w = self.edges[3 * si + 2] >> 8;
                    if s_from + s_w <= r5 {
                        thick_before += s_w;
                        si += 1;
                    } else {
                        if r5 >= s_from {
                            hit_thick = true;
                        }
                        break;
                    }
                }
                if hit_thick {
                    break;
                }
                count_marks.push((r5 - thick_before, val));
            }
        }

        if hit_thick {
            // Rare fallback: a count byte fell inside a thick strip; re-run pinned Pass 1!
            let meta = self.construct_pinned(
                records,
                injective,
                n,
                p,
                limit,
                &d.count_rows,
                out,
                count_marks,
            );
            return (meta, ext, true);
        }

        // Fast path: finish `induced` + `wire_fwd_edges` ONCE!
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte: _,
            runs,
        } = f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        let first = starts(all);
        let mut write = starts(thick);
        let need = self.arena_words(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        self.tiles.clear();
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for si in 0..ns {
                let sw = &mut strips_raw[3 * si..3 * si + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = si as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        self.offsets.clear();
        let cursors = self.induced(ns, n, &thin, &mut stats);
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
            &out[..],
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );
        count_marks.sort_unstable_by_key(|&(u, _)| u);
        (
            PinnedGraphMeta {
                stats,
                mark,
                bits,
                wide,
            },
            ext,
            false,
        )
    }

    /// Rescue 2: `ANCHOR_BIT`-tagged single-load K-lane literal-island contraction.
    /// Packs `ANCHOR_BIT = 1 << 31` directly into `self.edges[u]` so the inner K-lane loop
    /// issues ONLY ONE random memory load (`edges[nxt]`) per step (zero `anchor_id[nxt]`
    /// random accesses inside the loop!) and fast-paths 1-byte thin literals (`code < 256`).
    #[allow(clippy::too_many_arguments)]
    pub fn contract_anchors_tagged<const K: usize>(
        &mut self,
        meta: PinnedGraphMeta,
        count_marks: &[(u32, u8)],
        l_min: u8,
        scratch: &mut AnchorScratch,
    ) -> (u32, ContractStats) {
        let m = meta.stats.retained;
        let bits = meta.bits;
        let can_tag = !meta.wide && (self.lens.len() - 1) <= ((u32::MAX >> 1) >> bits) as usize;
        if !can_tag {
            return self.contract_anchors::<K>(meta, count_marks, l_min, scratch);
        }

        const ANCHOR_BIT: u32 = 1 << 31;
        let mask = (1u32 << bits) - 1;
        let edges = &mut self.edges[..m];
        let inline16 = &self.inline16;
        let lens = &self.lens;

        scratch.anchor_id.clear();
        scratch.anchor_id.resize(m, NO_ANCHOR);
        scratch.anchor_rows.clear();
        scratch.anchor_count_val.clear();
        scratch.literal_pool.clear();

        // Anchor `mark` at ID 0.
        scratch.anchor_id[meta.mark as usize] = 0;
        scratch.anchor_rows.push(meta.mark);
        scratch.anchor_count_val.push(NO_COUNT);
        edges[meta.mark as usize] |= ANCHOR_BIT;

        for &(u, val) in count_marks {
            let aid = scratch.anchor_id[u as usize];
            if aid != NO_ANCHOR {
                scratch.anchor_count_val[aid as usize] = u16::from(val);
            } else {
                let id = scratch.anchor_rows.len() as u32;
                scratch.anchor_id[u as usize] = id;
                scratch.anchor_rows.push(u);
                scratch.anchor_count_val.push(u16::from(val));
                edges[u as usize] |= ANCHOR_BIT;
            }
        }

        // Single linear pass over `edges[0..m]` to tag wide-spell anchors directly in bit 31.
        for u in 0..m {
            let e = edges[u];
            if (e & ANCHOR_BIT) != 0 {
                continue;
            }
            let code = (e >> bits) as usize;
            if code >= 256 {
                let l = lens[code];
                if l >= l_min || l == LONG {
                    let id = scratch.anchor_rows.len() as u32;
                    scratch.anchor_id[u] = id;
                    scratch.anchor_rows.push(u as u32);
                    scratch.anchor_count_val.push(NO_COUNT);
                    edges[u] = e | ANCHOR_BIT;
                }
            }
        }

        let initial_anchors = scratch.anchor_rows.len();
        scratch.anchors.clear();
        scratch
            .anchors
            .resize(initial_anchors, AnchorRec::default());

        #[derive(Clone)]
        struct Lane {
            active: bool,
            aid: u32,
            code: u32,
            cur: u32,
            edge: u32,
            len: usize,
            steps: usize,
            buf: [u8; 272],
        }
        impl Default for Lane {
            fn default() -> Self {
                Self {
                    active: false,
                    aid: 0,
                    code: 0,
                    cur: 0,
                    edge: 0,
                    len: 0,
                    steps: 0,
                    buf: [0; 272],
                }
            }
        }

        let mut lanes: [Lane; K] = std::array::from_fn(|_| Lane::default());
        let mut next_root = 0usize;
        let mut active_count = 0usize;

        let seed_lane = |lane: &mut Lane,
                         next_root: &mut usize,
                         active_count: &mut usize,
                         edges: &[u32],
                         scratch: &mut AnchorScratch| {
            while *next_root < scratch.anchor_rows.len() {
                let aid = *next_root as u32;
                let u = scratch.anchor_rows[*next_root];
                *next_root += 1;
                let edge0 = edges[u as usize] & !ANCHOR_BIT;
                let code = edge0 >> bits;
                let nxt = edge0 & mask;
                let ne = edges[nxt as usize];
                if (ne & ANCHOR_BIT) != 0 {
                    let hit = scratch.anchor_id[nxt as usize];
                    scratch.anchors[aid as usize] = AnchorRec {
                        code,
                        island_off: 0,
                        next_anchor: hit,
                        island_len: 0,
                        count_val: scratch.anchor_count_val[hit as usize],
                    };
                    continue;
                }
                lane.active = true;
                lane.aid = aid;
                lane.code = code;
                lane.cur = nxt;
                lane.edge = ne;
                lane.len = 0;
                lane.steps = 0;
                *active_count += 1;
                return;
            }
            lane.active = false;
        };

        for lane in &mut lanes {
            seed_lane(lane, &mut next_root, &mut active_count, edges, scratch);
        }

        while active_count > 0 {
            // Step A: consume already-loaded `lane.edge` (fast 1-byte literal path!) and compute `nxt`.
            let mut nxts = [0u32; K];
            for k in 0..K {
                let lane = &mut lanes[k];
                if !lane.active {
                    continue;
                }
                let e = lane.edge;
                let code = (e >> bits) as usize;
                let nxt = e & mask;
                if code < 256 {
                    lane.buf[lane.len] = code as u8;
                    lane.len += 1;
                } else {
                    let l = usize::from(lens[code]);
                    lane.buf[lane.len..lane.len + INLINE].copy_from_slice(&inline16[code]);
                    lane.len += l;
                }
                lane.steps += 1;
                lane.cur = nxt;
                nxts[k] = nxt;
            }

            // Step B: issue K independent `edges[nxt]` loads in parallel (SINGLE array per step!).
            let mut fetched = [0u32; K];
            for k in 0..K {
                if lanes[k].active {
                    fetched[k] = edges[nxts[k] as usize];
                }
            }

            // Step C: check `ANCHOR_BIT` from the already-fetched `edge` (ZERO `anchor_id` loads on non-anchors!).
            for k in 0..K {
                if !lanes[k].active {
                    continue;
                }
                let ne = fetched[k];
                let lane = &mut lanes[k];
                lane.edge = ne;
                if (ne & ANCHOR_BIT) != 0 {
                    let hit = scratch.anchor_id[lane.cur as usize];
                    let off = scratch.literal_pool.len() as u32;
                    scratch
                        .literal_pool
                        .extend_from_slice(&lane.buf[..lane.len]);
                    scratch.anchors[lane.aid as usize] = AnchorRec {
                        code: lane.code,
                        island_off: off,
                        next_anchor: hit,
                        island_len: lane.len as u16,
                        count_val: scratch.anchor_count_val[hit as usize],
                    };
                    lane.active = false;
                    active_count -= 1;
                    seed_lane(lane, &mut next_root, &mut active_count, edges, scratch);
                } else if lane.len >= MAX_ISLAND_BYTES || lane.steps >= MAX_ISLAND_STEPS {
                    let cur = lane.cur;
                    let new_id = scratch.anchor_rows.len() as u32;
                    scratch.anchor_id[cur as usize] = new_id;
                    scratch.anchor_rows.push(cur);
                    scratch.anchor_count_val.push(NO_COUNT);
                    scratch.anchors.push(AnchorRec::default());
                    edges[cur as usize] |= ANCHOR_BIT;
                    let off = scratch.literal_pool.len() as u32;
                    scratch
                        .literal_pool
                        .extend_from_slice(&lane.buf[..lane.len]);
                    scratch.anchors[lane.aid as usize] = AnchorRec {
                        code: lane.code,
                        island_off: off,
                        next_anchor: new_id,
                        island_len: lane.len as u16,
                        count_val: NO_COUNT,
                    };
                    lane.active = false;
                    active_count -= 1;
                    seed_lane(lane, &mut next_root, &mut active_count, edges, scratch);
                }
            }
        }

        // Clear ANCHOR_BIT from all anchored edges.
        for &u in &scratch.anchor_rows {
            edges[u as usize] &= !ANCHOR_BIT;
        }

        let literal_bytes = scratch.literal_pool.len();
        scratch.literal_pool.extend_from_slice(&[0u8; 32]);
        let num_anchors = scratch.anchors.len();
        let stats = ContractStats {
            m,
            num_anchors,
            dynamic_continuations: num_anchors - initial_anchors,
            literal_bytes,
            dict_bytes: self.spelling.len() + self.inline16.len() * INLINE,
            num_words: self.lens.len().saturating_sub(256),
            count_pins: count_marks.len(),
            reduced_steps: 0,
            peak_scratch_bytes: scratch.anchors.len() * std::mem::size_of::<AnchorRec>()
                + literal_bytes
                + m * 4,
        };
        (0u32, stats)
    }
}

#[inline]
fn push_ops(ops: &mut Vec<u32>, mut off: u32, mut len: usize) {
    while len > 0 {
        let take = len.min(32);
        ops.push((off << 6) | (take as u32));
        off += take as u32;
        len -= take;
    }
}

/// Expose `OpenCells::cap` admission check for exact 233-block Open vs 198-block non-Open split.
pub fn open_admits(records: usize, n: usize, p: u32) -> bool {
    super::OpenCells::cap(records, n, p).is_some()
}
