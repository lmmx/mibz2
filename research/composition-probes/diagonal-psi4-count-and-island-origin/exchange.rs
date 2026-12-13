//! Width-`h` forward-`Psi` strip constructors with `Psi^4(Q)` pinned thin rows:
//! 1. `build_reduced_elim`: Exact forward-`Psi` Rauzy-Veech interval-exchange elimination with
//!    spiral squaring and rule-memoized flat pool (ZERO dense LF, ZERO `HashMap`, ZERO `Cursor::classify`),
//! 2. `build_reduced_trace`: Un-eliminated tile-trace ablation (demonstrating the 4.2x pool blowup),
//! plus consumers:
//! - Arm A1: Economical island + sparse-count `Tape` construction -> `Cursor::direct`,
//! - Arm A2: Zero-tape 1-lane direct-to-final-output emission (single packed `u64` edge/step),
//! - Arm A3: Zero-tape 4-lane anchored direct-to-final-output emission (fixed 4-lane 4 KiB L1d slabs).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use crate::psi4::{CountSite, Psi4Result};

const PAGE: usize = 64;
const TERMINAL: u16 = 256;

/// Single packed `u64` edge per retained thin row `j in 0..m`:
/// - bits  0..20 (20b): `next_thin` (`0..m <= 900,000 < 2^20`)
/// - bit  20     ( 1b): `COUNT_BIT` (pinned `Psi^4(Q)` count site)
/// - bit  21     ( 1b): `ANCHOR_BIT` (4-lane anchor tag)
/// - bits 22..30 ( 8b): literal byte `F[y_j]`
/// - bits 30..64 (34b): `word_idx` into `words: Vec<(u32, u32)>` (`0` = empty excursion)
const NEXT_MASK: u64 = 0x000F_FFFF;
const COUNT_BIT: u64 = 1u64 << 20;
const ANCHOR_BIT: u64 = 1u64 << 21;

#[inline(always)]
fn pack_edge(next: u32, is_count: bool, byte: u8, word_idx: u32) -> u64 {
    (next as u64)
        | (if is_count { COUNT_BIT } else { 0 })
        | ((byte as u64) << 22)
        | ((word_idx as u64) << 30)
}

#[inline(always)]
fn edge_next(e: u64) -> usize {
    (e & NEXT_MASK) as usize
}

#[inline(always)]
fn edge_byte(e: u64) -> u8 {
    ((e >> 22) & 0xFF) as u8
}

#[inline(always)]
fn edge_word(e: u64) -> usize {
    (e >> 30) as usize
}

/// One thick `Psi`-strip `[f_lo, f_lo + width) -> [l_lo, l_lo + width)` emitting `byte`.
#[derive(Clone, Copy)]
struct Strip {
    f_lo: u32,
    l_lo: u32,
    width: u32,
    byte: u8,
}

/// One contiguous run of retained thin `F`-rows `[f_lo, f_lo + len)` mapping to `[l_lo, l_lo + len)`.
#[derive(Clone, Copy)]
struct ThinSpan {
    f_lo: u32,
    l_lo: u32,
    len: u32,
    byte: u8,
}

/// One tile partitioning `[0, n)` in `F`-coordinates (for `tile_trace` ablation).
#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    symbol: u16,
}

/// Compact per-block width-`h` reduced graph with `Psi^4(Q)` count sites pinned as thin rows.
pub struct ReducedBlock {
    pub n: usize,
    pub m: usize,
    pub start_thin: u32,
    pub exact_len: Option<usize>,
    pub upper_len: usize,
    pub hazard_free: bool,
    /// Flattened wide-excursion spelling pool (deduplicated by grammar rule ID, ZERO `HashMap`).
    pub pool: Vec<u8>,
    /// Word table: `words[0] = (0, 0)` (empty), `words[id] = (pool_off, pool_len)`.
    pub words: Vec<(u32, u32)>,
    /// One packed `u64` edge per retained thin row `0..m` (single cache-line access per step).
    pub edges: Vec<u64>,
    /// Sorted `(thin_idx, rep, count)` for pinned `Psi^4(Q)` count rows.
    pub pinned_counts: Vec<(u32, u8, u8)>,
    pub stats: ExchangeStats,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ExchangeStats {
    pub thick_strips: usize,
    pub thin_rows: usize,
    pub pinned_splits: usize,
    pub elim_steps: usize,
    pub unique_words: usize,
    pub pool_bytes: usize,
}

/// One grammar rule in the interval-exchange DAG:
/// - `id == 0`: empty word
/// - `1 <= id <= 256`: 1-byte literal `(id - 1) as u8`
/// - `id > 256`: binary concatenation `(left, right, len)` stored at `rules[id - 257]`.
#[derive(Clone, Copy)]
struct Rule {
    left: u32,
    right: u32,
    len: u32,
    /// Cached index into `ReducedBlock::words` once flattened (`0` = not yet flattened).
    flat_word_idx: u32,
}

/// One raw L-ordered interval (either thin or thick) before splitting by `pi` on L-side.
#[derive(Clone, Copy)]
struct RawInterval {
    l_lo: u32,
    f_lo: u32,
    width: u32,
    word: u32, // 0 if thin, literal(byte) if thick
}

/// One `F`-coordinate segment mapping `[f_lo, f_end)` to `pi`-space by `pi_delta`.
#[derive(Clone, Copy)]
struct FSeg {
    f_end: u32,
    pi_delta: u32,
}

/// One split interval ready for Rauzy-Veech elimination.
#[derive(Clone, Copy)]
struct ElimInit {
    dom_pi: u32,
    cod_pi: u32,
    width: u32,
    word: u32,
}

/// Reusable scratch for building `ReducedBlock`.
pub struct ExchangeScratch {
    strips_by_sym: [Vec<Strip>; 256],
    thin_by_sym: [Vec<ThinSpan>; 256],
    pins: Vec<(u32, Option<(u8, u8)>)>,
    // For `build_reduced_trace` ablation:
    tiles: Vec<Tile>,
    dir: Vec<u32>,
    // For `build_reduced_elim`:
    raw_l: Vec<RawInterval>,
    f_segs: Vec<FSeg>,
    inits: Vec<ElimInit>,
    order0: Vec<u32>,
    order1: Vec<u32>,
    prev0: Vec<u32>,
    next0: Vec<u32>,
    prev1: Vec<u32>,
    next1: Vec<u32>,
    node_w: Vec<u32>,
    node_word: Vec<u32>,
    node_cod: Vec<u32>,
    rules: Vec<Rule>,
    stack: Vec<u32>,
    thin_bytes: Vec<u8>,
}

impl Default for ExchangeScratch {
    fn default() -> Self {
        Self {
            strips_by_sym: std::array::from_fn(|_| Vec::new()),
            thin_by_sym: std::array::from_fn(|_| Vec::new()),
            pins: Vec::new(),
            tiles: Vec::new(),
            dir: Vec::new(),
            raw_l: Vec::new(),
            f_segs: Vec::new(),
            inits: Vec::new(),
            order0: Vec::new(),
            order1: Vec::new(),
            prev0: Vec::new(),
            next0: Vec::new(),
            prev1: Vec::new(),
            next1: Vec::new(),
            node_w: Vec::new(),
            node_word: Vec::new(),
            node_cod: Vec::new(),
            rules: Vec::new(),
            stack: Vec::new(),
            thin_bytes: Vec::new(),
        }
    }
}

#[inline(always)]
fn lit_rule(b: u8) -> u32 {
    (b as u32) + 1
}

#[inline(always)]
fn rule_len(rules: &[Rule], id: u32) -> u32 {
    if id == 0 {
        0
    } else if id <= 256 {
        1
    } else {
        rules[(id - 257) as usize].len
    }
}

#[inline(always)]
fn join_rules(rules: &mut Vec<Rule>, a: u32, b: u32) -> u32 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }
    let len = rule_len(rules, a).saturating_add(rule_len(rules, b));
    let id = 257 + rules.len() as u32;
    rules.push(Rule {
        left: a,
        right: b,
        len,
        flat_word_idx: 0,
    });
    id
}

#[inline]
fn power_rule(rules: &mut Vec<Rule>, mut base: u32, mut exp: u32) -> u32 {
    if base == 0 || exp == 0 {
        return 0;
    }
    let mut acc = 0u32;
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = join_rules(rules, acc, base);
        }
        exp >>= 1;
        if exp > 0 {
            base = join_rules(rules, base, base);
        }
    }
    acc
}

/// Flatten rule `id` into `buf` (cleared first), using already-cached `words` when available.
fn flatten_rule_into(
    id: u32,
    rules: &[Rule],
    stack: &mut Vec<u32>,
    pool: &[u8],
    words: &[(u32, u32)],
    buf: &mut Vec<u8>,
) {
    buf.clear();
    if id == 0 {
        return;
    }
    stack.clear();
    stack.push(id);
    while let Some(cur) = stack.pop() {
        if cur == 0 {
            continue;
        }
        if cur <= 256 {
            buf.push((cur - 1) as u8);
        } else {
            let ri = (cur - 257) as usize;
            let cached = rules[ri].flat_word_idx;
            if cached != 0 {
                let (co, cl) = words[cached as usize];
                buf.extend_from_slice(&pool[co as usize..(co + cl) as usize]);
            } else {
                stack.push(rules[ri].right);
                stack.push(rules[ri].left);
            }
        }
    }
}

/// Flatten rule `id` into `pool` with reverse-lex single-slot prefix deduplication (ZERO `HashMap`!).
/// Because `Side 0` is walked in reverse lexicographical order within each `F`-bucket, any excursion
/// that equals or is a prefix of ANY earlier excursion in that bucket MUST be a prefix of the
/// immediately preceding emitted excursion `(last_off, last_len)`.
#[allow(clippy::too_many_arguments)]
fn flatten_rule_revlex(
    id: u32,
    rules: &mut [Rule],
    stack: &mut Vec<u32>,
    tmp: &mut Vec<u8>,
    pool: &mut Vec<u8>,
    words: &mut Vec<(u32, u32)>,
    lit_cache: &mut [u32; 256],
    last_off: &mut u32,
    last_len: &mut u32,
) -> u32 {
    if id == 0 {
        return 0;
    }
    if id <= 256 {
        let b = (id - 1) as usize;
        if lit_cache[b] != 0 {
            let idx = lit_cache[b];
            let (co, cl) = words[idx as usize];
            *last_off = co;
            *last_len = cl;
            return idx;
        }
        if *last_len >= 1 && pool[*last_off as usize] == b as u8 {
            let idx = words.len() as u32;
            words.push((*last_off, 1));
            lit_cache[b] = idx;
            return idx;
        }
        let off = pool.len() as u32;
        pool.push(b as u8);
        let idx = words.len() as u32;
        words.push((off, 1));
        lit_cache[b] = idx;
        *last_off = off;
        *last_len = 1;
        return idx;
    }
    let r_idx = (id - 257) as usize;
    if rules[r_idx].flat_word_idx != 0 {
        let idx = rules[r_idx].flat_word_idx;
        let (co, cl) = words[idx as usize];
        // Update last_off/last_len to this word (for reverse-lex prefix sharing of following nodes).
        *last_off = co;
        *last_len = cl;
        return idx;
    }
    flatten_rule_into(id, rules, stack, pool, words, tmp);
    let len = tmp.len() as u32;
    let off = if len <= *last_len
        && &pool[*last_off as usize..(*last_off + len) as usize] == tmp.as_slice()
    {
        // Exact prefix match against immediately preceding reverse-lex excursion: ZERO new pool bytes!
        *last_off
    } else {
        let new_off = pool.len() as u32;
        pool.extend_from_slice(tmp);
        *last_off = new_off;
        *last_len = len;
        new_off
    };
    let idx = words.len() as u32;
    words.push((off, len));
    rules[r_idx].flat_word_idx = idx;
    idx
}

/// Shared step: build sorted `pins` and partition maximal L-runs into `strips_by_sym` & `thin_by_sym`,
/// plus L-ordered `raw_l` intervals for `build_reduced_elim`.
fn partition_runs(
    records: &[u16],
    orig_ptr: u32,
    psi4: &Psi4Result,
    h: u32,
    scratch: &mut ExchangeScratch,
    emit_raw_l: bool,
) -> usize {
    let n = psi4.n;
    let col = psi4.col;

    scratch.pins.clear();
    scratch.pins.reserve(psi4.sites.len() + 1);
    let mut inserted_orig = false;
    for &CountSite { row, rep, count } in &psi4.sites {
        if !inserted_orig && orig_ptr < row {
            scratch.pins.push((orig_ptr, None));
            inserted_orig = true;
        }
        if orig_ptr == row {
            scratch.pins.push((row, Some((rep, count))));
            inserted_orig = true;
        } else {
            scratch.pins.push((row, Some((rep, count))));
        }
    }
    if !inserted_orig && n > 0 {
        scratch.pins.push((orig_ptr, None));
    }

    for v in &mut scratch.strips_by_sym {
        v.clear();
    }
    for v in &mut scratch.thin_by_sym {
        v.clear();
    }
    if emit_raw_l {
        scratch.raw_l.clear();
    }

    let mut f_cur = [0u32; 256];
    f_cur.copy_from_slice(&col[..256]);
    let mut pinned_splits = 0usize;

    let mut pos = 0u32;
    let mut ri = 0usize;
    while ri < records.len() {
        let rec = records[ri];
        let a = (rec >> 8) as usize;
        let a_hi = rec & 0xFF00;
        let mut w = (rec & 0xFF) as u32;
        ri += 1;
        while ri < records.len() && (records[ri] & 0xFF00) == a_hi {
            w += (records[ri] & 0xFF) as u32;
            ri += 1;
        }
        let to = f_cur[a];
        f_cur[a] = to + w;

        if w <= h {
            scratch.thin_by_sym[a].push(ThinSpan {
                f_lo: to,
                l_lo: pos,
                len: w,
                byte: a as u8,
            });
            if emit_raw_l {
                scratch.raw_l.push(RawInterval {
                    l_lo: pos,
                    f_lo: to,
                    width: w,
                    word: 0,
                });
            }
        } else {
            let p_start = scratch.pins.partition_point(|&(pr, _)| pr < to);
            if p_start == scratch.pins.len() || scratch.pins[p_start].0 >= to + w {
                scratch.strips_by_sym[a].push(Strip {
                    f_lo: to,
                    l_lo: pos,
                    width: w,
                    byte: a as u8,
                });
                if emit_raw_l {
                    scratch.raw_l.push(RawInterval {
                        l_lo: pos,
                        f_lo: to,
                        width: w,
                        word: lit_rule(a as u8),
                    });
                }
            } else {
                let mut cur_f = to;
                let mut cur_l = pos;
                let mut pi = p_start;
                while pi < scratch.pins.len() && scratch.pins[pi].0 < to + w {
                    let pin_f = scratch.pins[pi].0;
                    if pin_f > cur_f {
                        let seg_w = pin_f - cur_f;
                        scratch.strips_by_sym[a].push(Strip {
                            f_lo: cur_f,
                            l_lo: cur_l,
                            width: seg_w,
                            byte: a as u8,
                        });
                        if emit_raw_l {
                            scratch.raw_l.push(RawInterval {
                                l_lo: cur_l,
                                f_lo: cur_f,
                                width: seg_w,
                                word: lit_rule(a as u8),
                            });
                        }
                    }
                    let pin_l = cur_l + (pin_f - cur_f);
                    scratch.thin_by_sym[a].push(ThinSpan {
                        f_lo: pin_f,
                        l_lo: pin_l,
                        len: 1,
                        byte: a as u8,
                    });
                    if emit_raw_l {
                        scratch.raw_l.push(RawInterval {
                            l_lo: pin_l,
                            f_lo: pin_f,
                            width: 1,
                            word: 0,
                        });
                    }
                    pinned_splits += 1;
                    cur_f = pin_f + 1;
                    cur_l = pin_l + 1;
                    pi += 1;
                }
                if cur_f < to + w {
                    let seg_w = (to + w) - cur_f;
                    scratch.strips_by_sym[a].push(Strip {
                        f_lo: cur_f,
                        l_lo: cur_l,
                        width: seg_w,
                        byte: a as u8,
                    });
                    if emit_raw_l {
                        scratch.raw_l.push(RawInterval {
                            l_lo: cur_l,
                            f_lo: cur_f,
                            width: seg_w,
                            word: lit_rule(a as u8),
                        });
                    }
                }
            }
        }
        pos += w;
    }
    debug_assert_eq!(pos as usize, n);
    pinned_splits
}

/// Primary constructor: Exact forward-`Psi` Rauzy-Veech interval-exchange elimination with
/// spiral squaring, `Psi^4(Q)` pinned thin rows, rule-memoized flat pool (ZERO `HashMap`),
/// and single packed `u64` edges.
pub fn build_reduced_elim(
    records: &[u16],
    orig_ptr: u32,
    psi4: &Psi4Result,
    h: u32,
    scratch: &mut ExchangeScratch,
) -> ReducedBlock {
    let n = psi4.n;
    let pinned_splits = partition_runs(records, orig_ptr, psi4, h, scratch, true);
    let mut stats = ExchangeStats {
        pinned_splits,
        ..ExchangeStats::default()
    };

    if n == 0 {
        return ReducedBlock {
            n: 0,
            m: 0,
            start_thin: 0,
            exact_len: Some(0),
            upper_len: 0,
            hazard_free: true,
            pool: vec![0u8; 32],
            words: vec![(0, 0)],
            edges: Vec::new(),
            pinned_counts: Vec::new(),
            stats,
        };
    }

    // 1. Compute total thin rows `m` and build `f_segs` mapping F-space [0, n) -> pi-space [0, n),
    //    putting all thin F-rows in [0, m) and all thick F-rows in [m, n).
    let mut m_u32 = 0u32;
    let mut thick_total = 0u32;
    for a in 0..256 {
        for &s in &scratch.strips_by_sym[a] {
            thick_total += s.width;
            stats.thick_strips += 1;
        }
        for &t in &scratch.thin_by_sym[a] {
            m_u32 += t.len;
        }
    }
    debug_assert_eq!((m_u32 + thick_total) as usize, n);
    let m = m_u32 as usize;
    stats.thin_rows = m;

    // Build `f_segs`, `thin_bytes`, `start_thin`, and `pinned_counts` in ascending F-order.
    scratch.f_segs.clear();
    scratch.thin_bytes.clear();
    scratch.thin_bytes.resize(m, 0);
    let mut pinned_counts = Vec::with_capacity(psi4.sites.len());
    let mut start_thin = 0u32;

    let mut cur_f = 0u32;
    let mut cur_thin = 0u32;
    let mut cur_thick = m_u32;
    let mut pin_cursor = 0usize;

    for a in 0..256 {
        // Merge `strips_by_sym[a]` and `thin_by_sym[a]` (both already sorted by `f_lo` inside bucket `a`!)
        let strips = &scratch.strips_by_sym[a];
        let thins = &scratch.thin_by_sym[a];
        let (mut si, mut ti) = (0usize, 0usize);
        while si < strips.len() || ti < thins.len() {
            let take_strip = if si < strips.len() && ti < thins.len() {
                strips[si].f_lo < thins[ti].f_lo
            } else {
                si < strips.len()
            };
            if take_strip {
                let s = strips[si];
                debug_assert_eq!(s.f_lo, cur_f);
                let end_f = cur_f + s.width;
                scratch.f_segs.push(FSeg {
                    f_end: end_f,
                    pi_delta: cur_thick.wrapping_sub(cur_f),
                });
                cur_thick += s.width;
                cur_f = end_f;
                si += 1;
            } else {
                let t = thins[ti];
                debug_assert_eq!(t.f_lo, cur_f);
                let end_f = cur_f + t.len;
                let j_base = cur_thin;
                scratch.thin_bytes[j_base as usize..(j_base + t.len) as usize].fill(t.byte);

                while pin_cursor < scratch.pins.len() && scratch.pins[pin_cursor].0 < cur_f {
                    pin_cursor += 1;
                }
                while pin_cursor < scratch.pins.len() && scratch.pins[pin_cursor].0 < end_f {
                    let (pin_f, opt_cnt) = scratch.pins[pin_cursor];
                    let j_pin = j_base + (pin_f - cur_f);
                    if pin_f == orig_ptr {
                        start_thin = j_pin;
                    }
                    if let Some((rep, count)) = opt_cnt {
                        pinned_counts.push((j_pin, rep, count));
                    }
                    pin_cursor += 1;
                }

                // Coalesce adjacent thin FSegs if contiguous in both F and pi!
                let delta = j_base.wrapping_sub(cur_f);
                if let Some(last) = scratch.f_segs.last_mut() {
                    if last.pi_delta == delta {
                        last.f_end = end_f;
                    } else {
                        scratch.f_segs.push(FSeg {
                            f_end: end_f,
                            pi_delta: delta,
                        });
                    }
                } else {
                    scratch.f_segs.push(FSeg {
                        f_end: end_f,
                        pi_delta: delta,
                    });
                }
                cur_thin += t.len;
                cur_f = end_f;
                ti += 1;
            }
        }
    }
    debug_assert_eq!(cur_f as usize, n);
    debug_assert_eq!(cur_thin, m_u32);
    debug_assert_eq!(cur_thick as usize, n);

    // 2. Map every `RawInterval` (already in ascending `l_lo` order!) into `pi`-coordinates on
    //    BOTH domain and codomain by linearly merging `raw_l` against `f_segs`!
    //    Wait: `raw_l[i].f_lo` is already wholly inside one `f_seg` (since every `Strip` and `ThinSpan`
    //    lies wholly in one `f_seg`), so we only need `pi(f_lo)` (binary search in `f_segs` or cached)
    //    and linear scan of `l_lo` against `f_segs`!
    scratch.inits.clear();
    scratch.inits.reserve(scratch.raw_l.len() + scratch.f_segs.len());
    let f_segs = &scratch.f_segs;
    let mut l_seg_idx = 0usize;

    for &raw in &scratch.raw_l {
        // Find `pi(raw.f_lo)` once for this raw interval.
        let fi = f_segs.partition_point(|s| s.f_end <= raw.f_lo);
        let f_pi_delta = f_segs[fi].pi_delta;

        let mut cur_l = raw.l_lo;
        let end_l = raw.l_lo + raw.width;
        let mut cur_dom_pi = raw.f_lo.wrapping_add(f_pi_delta);

        while cur_l < end_l {
            while f_segs[l_seg_idx].f_end <= cur_l {
                l_seg_idx += 1;
            }
            let seg = f_segs[l_seg_idx];
            let take = (end_l - cur_l).min(seg.f_end - cur_l);
            let cod_pi = cur_l.wrapping_add(seg.pi_delta);
            scratch.inits.push(ElimInit {
                dom_pi: cur_dom_pi,
                cod_pi,
                width: take,
                word: raw.word,
            });
            cur_dom_pi += take;
            cur_l += take;
        }
    }

    let num_nodes = scratch.inits.len();
    // Node IDs are `1..=num_nodes`, sentinel is `0`.
    scratch.order0.clear();
    scratch.order0.extend(1..=(num_nodes as u32));
    scratch
        .order0
        .sort_unstable_by_key(|&id| scratch.inits[(id - 1) as usize].dom_pi);

    scratch.order1.clear();
    scratch.order1.extend(1..=(num_nodes as u32));
    scratch
        .order1
        .sort_unstable_by_key(|&id| scratch.inits[(id - 1) as usize].cod_pi);

    let total_slots = num_nodes + 1;
    scratch.prev0.clear();
    scratch.prev0.resize(total_slots, 0);
    scratch.next0.clear();
    scratch.next0.resize(total_slots, 0);
    scratch.prev1.clear();
    scratch.prev1.resize(total_slots, 0);
    scratch.next1.clear();
    scratch.next1.resize(total_slots, 0);
    scratch.node_w.clear();
    scratch.node_w.resize(total_slots, 0);
    scratch.node_word.clear();
    scratch.node_word.resize(total_slots, 0);

    for (i, init) in scratch.inits.iter().enumerate() {
        let id = i + 1;
        scratch.node_w[id] = init.width;
        scratch.node_word[id] = init.word;
    }

    // Link circular doubly-linked lists on Side 0 and Side 1 through sentinel 0.
    {
        let mut p = 0u32;
        for &id in &scratch.order0 {
            scratch.next0[p as usize] = id;
            scratch.prev0[id as usize] = p;
            p = id;
        }
        scratch.next0[p as usize] = 0;
        scratch.prev0[0] = p;

        let mut p = 0u32;
        for &id in &scratch.order1 {
            scratch.next1[p as usize] = id;
            scratch.prev1[id as usize] = p;
            p = id;
        }
        scratch.next1[p as usize] = 0;
        scratch.prev1[0] = p;
    }

    // 3. Rauzy-Veech elimination loop (eliminating `[m, n)`, width `left = thick_total`).
    scratch.rules.clear();
    let prev0 = &mut scratch.prev0;
    let next0 = &mut scratch.next0;
    let prev1 = &mut scratch.prev1;
    let next1 = &mut scratch.next1;
    let node_w = &mut scratch.node_w;
    let node_word = &mut scratch.node_word;
    let rules = &mut scratch.rules;

    let mut left = thick_total;
    let mut elim_steps = 0usize;

    while left > 0 {
        let x = prev0[0] as usize; // rightmost on Side 0 (thick!)
        let y = prev1[0] as usize; // rightmost on Side 1 (lands in thick!)
        let aw = node_w[x];
        let bw = node_w[y];

        if x == y {
            // Unlink x from both Side 0 tail and Side 1 tail.
            let px0 = prev0[x] as usize;
            next0[px0] = 0;
            prev0[0] = px0 as u32;
            let px1 = prev1[x] as usize;
            next1[px1] = 0;
            prev1[0] = px1 as u32;
            left -= aw;
            elim_steps += 1;
            continue;
        }

        // Spiral contractions:
        if aw > bw && prev1[y] as usize == x && (aw - 1) / bw >= 2 {
            let q = (aw - 1) / bw;
            let pw = power_rule(rules, node_word[x], q);
            node_word[y] = join_rules(rules, node_word[y], pw);
            node_w[x] = aw - q * bw;
            left -= q * bw;
            elim_steps += 1;
            continue;
        }
        if aw < bw && prev0[x] as usize == y && (bw - 1) / aw >= 2 {
            let q = (bw - 1) / aw;
            let pw = power_rule(rules, node_word[y], q);
            node_word[x] = join_rules(rules, pw, node_word[x]);
            node_w[y] = bw - q * aw;
            left -= q * aw;
            elim_steps += 1;
            continue;
        }

        let w = aw.min(bw);
        left -= w;
        elim_steps += 1;
        let nw = join_rules(rules, node_word[y], node_word[x]);

        if aw <= bw {
            // Pop x from Side 0 tail:
            let px0 = prev0[x] as usize;
            next0[px0] = 0;
            prev0[0] = px0 as u32;
            // Insert x immediately AFTER y on Side 0:
            let ny0 = next0[y] as usize;
            next0[y] = x as u32;
            prev0[x] = y as u32;
            next0[x] = ny0 as u32;
            prev0[ny0] = x as u32;

            node_word[x] = nw;
            if aw == bw {
                // Unlink y from Side 0:
                let py0 = prev0[y] as usize;
                let ny0_now = next0[y] as usize;
                next0[py0] = ny0_now as u32;
                prev0[ny0_now] = py0 as u32;
                // Pop y from Side 1 tail:
                let py1 = prev1[y] as usize;
                next1[py1] = 0;
                prev1[0] = py1 as u32;
            } else {
                node_w[y] = bw - w;
            }
        } else {
            // Pop y from Side 1 tail:
            let py1 = prev1[y] as usize;
            next1[py1] = 0;
            prev1[0] = py1 as u32;
            // Insert y immediately AFTER x on Side 1:
            let nx1 = next1[x] as usize;
            next1[x] = y as u32;
            prev1[y] = x as u32;
            next1[y] = nx1 as u32;
            prev1[nx1] = y as u32;

            node_word[y] = nw;
            node_w[x] = aw - w;
        }
    }
    stats.elim_steps = elim_steps;

    // 4. Assign codomain starts in `[0, m)` along Side 1.
    scratch.node_cod.clear();
    scratch.node_cod.resize(total_slots, 0);
    {
        let mut cur = scratch.next1[0] as usize;
        let mut acc = 0u32;
        while cur != 0 {
            scratch.node_cod[cur] = acc;
            acc += scratch.node_w[cur];
            cur = scratch.next1[cur] as usize;
        }
        debug_assert_eq!(acc, m_u32);
    }

    // 5. Walk Side 0 in REVERSE lexicographical order (`m -> 0`) using single-slot reverse-lex
    //    prefix deduplication (ZERO HashMap!) and emit packed `u64` edges!
    let mut edges = vec![0u64; m];
    let mut pool = Vec::with_capacity(n / 16 + 64);
    let mut words = Vec::with_capacity(1024);
    words.push((0u32, 0u32)); // index 0 = empty excursion
    let mut lit_cache = [0u32; 256];
    let mut tmp = Vec::with_capacity(256);
    let mut last_off = 0u32;
    let mut last_len = 0u32;

    {
        let mut cur = scratch.prev0[0] as usize;
        let mut dom = m_u32;
        while cur != 0 {
            let w = scratch.node_w[cur];
            dom -= w;
            let cod = scratch.node_cod[cur];
            let rule_id = scratch.node_word[cur];
            let word_idx = flatten_rule_revlex(
                rule_id,
                &mut scratch.rules,
                &mut scratch.stack,
                &mut tmp,
                &mut pool,
                &mut words,
                &mut lit_cache,
                &mut last_off,
                &mut last_len,
            );
            let base = dom as usize;
            for k in 0..w as usize {
                let byte = scratch.thin_bytes[base + k];
                edges[base + k] = pack_edge(cod + k as u32, false, byte, word_idx);
            }
            cur = scratch.prev0[cur] as usize;
        }
        debug_assert_eq!(dom, 0);
    }

    // Set `COUNT_BIT` on all pinned count-site thin rows.
    pinned_counts.sort_unstable_by_key(|&(j, _, _)| j);
    for &(j_pin, _, _) in &pinned_counts {
        edges[j_pin as usize] |= COUNT_BIT;
    }

    pool.extend_from_slice(&[0u8; 32]);
    stats.unique_words = words.len();
    stats.pool_bytes = pool.len();

    ReducedBlock {
        n,
        m,
        start_thin,
        exact_len: psi4.exact_len,
        upper_len: psi4.upper_len,
        hazard_free: psi4.hazards.none(),
        pool,
        words,
        edges,
        pinned_counts,
        stats,
    }
}

/// Ablation constructor: un-eliminated tile-trace with slack bundling (no grammar sharing).
/// Preserved to measure the 4.2x pool blowup when thick strips are not eliminated.
pub fn build_reduced_trace(
    records: &[u16],
    orig_ptr: u32,
    psi4: &Psi4Result,
    h: u32,
    scratch: &mut ExchangeScratch,
) -> ReducedBlock {
    let n = psi4.n;
    let pinned_splits = partition_runs(records, orig_ptr, psi4, h, scratch, false);
    let mut stats = ExchangeStats {
        pinned_splits,
        ..ExchangeStats::default()
    };

    scratch.tiles.clear();
    let mut m = 0u32;
    let mut cursor = 0u32;
    for a in 0..256 {
        for &s in &scratch.strips_by_sym[a] {
            if s.f_lo > cursor {
                let gap = s.f_lo - cursor;
                scratch.tiles.push(Tile {
                    end: s.f_lo,
                    delta: m.wrapping_sub(cursor),
                    symbol: TERMINAL,
                });
                m += gap;
            }
            scratch.tiles.push(Tile {
                end: s.f_lo + s.width,
                delta: s.l_lo.wrapping_sub(s.f_lo),
                symbol: s.byte as u16,
            });
            stats.thick_strips += 1;
            cursor = s.f_lo + s.width;
        }
    }
    if (cursor as usize) < n {
        let gap = (n as u32) - cursor;
        scratch.tiles.push(Tile {
            end: n as u32,
            delta: m.wrapping_sub(cursor),
            symbol: TERMINAL,
        });
        m += gap;
    }

    let m_usize = m as usize;
    stats.thin_rows = m_usize;

    let pages = (n + PAGE - 1) / PAGE;
    scratch.dir.clear();
    scratch.dir.resize(pages.max(1), 0);
    let mut ti = 0usize;
    for page in 0..pages {
        let x = (page * PAGE) as u32;
        while ti + 1 < scratch.tiles.len() && scratch.tiles[ti].end <= x {
            ti += 1;
        }
        scratch.dir[page] = ti as u32;
    }

    let mut edges = vec![0u64; m_usize];
    let mut pool = Vec::with_capacity(n / 4 + 64);
    let mut words = Vec::with_capacity(1024);
    words.push((0u32, 0u32));
    let mut pinned_counts = Vec::with_capacity(psi4.sites.len());
    let mut start_thin = 0u32;

    let tiles = &scratch.tiles;
    let dir = &scratch.dir;
    let pins = &scratch.pins;
    let mut pin_cursor = 0usize;
    let mut thin_j = 0u32;

    for a in 0..256 {
        for &span in &scratch.thin_by_sym[a] {
            let j_base = thin_j;
            thin_j += span.len;

            while pin_cursor < pins.len() && pins[pin_cursor].0 < span.f_lo {
                pin_cursor += 1;
            }
            while pin_cursor < pins.len() && pins[pin_cursor].0 < span.f_lo + span.len {
                let (pin_f, opt_cnt) = pins[pin_cursor];
                let j_pin = j_base + (pin_f - span.f_lo);
                if pin_f == orig_ptr {
                    start_thin = j_pin;
                }
                if let Some((rep, count)) = opt_cnt {
                    pinned_counts.push((j_pin, rep, count));
                }
                pin_cursor += 1;
            }

            let mut off = 0u32;
            while off < span.len {
                let mut width = span.len - off;
                let mut x = span.l_lo + off;
                let w_start = pool.len();

                let exit_thin = loop {
                    let mut q = dir[(x as usize) / PAGE] as usize;
                    while x >= tiles[q].end {
                        q += 1;
                    }
                    let t = tiles[q];
                    width = width.min(t.end - x);
                    x = x.wrapping_add(t.delta);
                    if t.symbol == TERMINAL {
                        break x;
                    }
                    pool.push(t.symbol as u8);
                    stats.elim_steps += 1;
                };

                let w_len = (pool.len() - w_start) as u32;
                let word_idx = if w_len == 0 {
                    0
                } else {
                    let idx = words.len() as u32;
                    words.push((w_start as u32, w_len));
                    idx
                };

                let base_idx = (j_base + off) as usize;
                for k in 0..width as usize {
                    edges[base_idx + k] = pack_edge(exit_thin + k as u32, false, span.byte, word_idx);
                }
                off += width;
            }
        }
    }
    debug_assert_eq!(thin_j, m);

    pinned_counts.sort_unstable_by_key(|&(j, _, _)| j);
    for &(j_pin, _, _) in &pinned_counts {
        edges[j_pin as usize] |= COUNT_BIT;
    }

    pool.extend_from_slice(&[0u8; 32]);
    stats.unique_words = words.len();
    stats.pool_bytes = pool.len();

    ReducedBlock {
        n,
        m: m_usize,
        start_thin,
        exact_len: psi4.exact_len,
        upper_len: psi4.upper_len,
        hazard_free: psi4.hazards.none(),
        pool,
        words,
        edges,
        pinned_counts,
        stats,
    }
}

/// Island + sparse-count-cursor programme (exact `island-loans-i9` evaluator format) built WITHOUT
/// dense LF, WITHOUT `HashMap` interning, and WITHOUT `Cursor::classify`.
pub struct DirectIslandTape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u32)>,
    pub n: usize,
}

impl ReducedBlock {
    /// Arm A1: Construct an `island-loans-i9`-compatible `(pool, ops, stops)` programme directly
    /// from the reduced graph (ZERO dense LF, ZERO `HashMap`, ZERO `Cursor::classify`).
    pub fn build_island_tape(&self, min_excursion: usize) -> DirectIslandTape {
        if self.n == 0 {
            return DirectIslandTape {
                pool: vec![0u8; 32],
                ops: Vec::new(),
                stops: Vec::new(),
                n: 0,
            };
        }

        let wide_pool_len = self.pool.len().saturating_sub(32);
        let mut pool = Vec::with_capacity(wide_pool_len + self.m * 2 + 64);
        pool.extend_from_slice(&self.pool[..wide_pool_len]);

        let mut ops = Vec::with_capacity(self.n / 20 + 16);
        let mut stops = Vec::with_capacity(self.pinned_counts.len());

        #[inline]
        fn emit_chunks(ops: &mut Vec<u32>, mut off: usize, mut len: usize) {
            while len > 0 {
                let take = len.min(32);
                ops.push(((off as u32) << 6) | (take as u32));
                off += take;
                len -= take;
            }
        }

        let mut j = self.start_thin as usize;
        let mut emitted = 0usize;
        let mut island_start = pool.len();
        let mut next_allowed = 4usize;

        while emitted < self.n {
            let e = self.edges[j];
            let is_count = (e & COUNT_BIT) != 0;
            let b = edge_byte(e);

            if is_count && (self.hazard_free || emitted >= next_allowed) {
                let island_len = pool.len() - island_start;
                if island_len > 0 {
                    emit_chunks(&mut ops, island_start, island_len);
                }
                let count_off = pool.len() as u32;
                pool.push(b);
                stops.push((ops.len() as u32, count_off));
                island_start = pool.len();
                next_allowed = emitted + 5;
            } else {
                pool.push(b);
            }
            emitted += 1;

            let w_idx = edge_word(e);
            if w_idx != 0 {
                let (w_off, w_len) = self.words[w_idx];
                let take = (w_len as usize).min(self.n - emitted);
                if take >= min_excursion {
                    let island_len = pool.len() - island_start;
                    if island_len > 0 {
                        emit_chunks(&mut ops, island_start, island_len);
                    }
                    emit_chunks(&mut ops, w_off as usize, take);
                    island_start = pool.len();
                } else {
                    pool.extend_from_slice(&self.pool[w_off as usize..w_off as usize + take]);
                }
                emitted += take;
            }

            j = edge_next(e);
        }

        let island_len = pool.len() - island_start;
        if island_len > 0 {
            emit_chunks(&mut ops, island_start, island_len);
        }
        pool.extend_from_slice(&[0u8; 32]);

        DirectIslandTape {
            pool,
            ops,
            stops,
            n: self.n,
        }
    }

    /// Arm A2: Joint zero-tape 1-lane direct-to-final-output emission (1 packed `u64` load/step).
    pub fn emit_direct_1lane(&self, out: &mut Vec<u8>) {
        out.clear();
        if self.n == 0 {
            return;
        }
        out.reserve(self.exact_len.unwrap_or(self.upper_len));

        let mut j = self.start_thin as usize;
        let mut emitted = 0usize;
        let mut next_allowed = 4usize;

        while emitted < self.n {
            let e = self.edges[j];
            if (e & COUNT_BIT) == 0 {
                out.push(edge_byte(e));
            } else if self.hazard_free || emitted >= next_allowed {
                let idx = self
                    .pinned_counts
                    .binary_search_by_key(&(j as u32), |&(k, _, _)| k)
                    .unwrap();
                let (_, rep, count) = self.pinned_counts[idx];
                if count > 0 {
                    out.resize(out.len() + count as usize, rep);
                }
                next_allowed = emitted + 5;
            } else {
                out.push(edge_byte(e));
            }
            emitted += 1;

            let w_idx = edge_word(e);
            if w_idx != 0 {
                let (w_off, w_len) = self.words[w_idx];
                let take = (w_len as usize).min(self.n - emitted);
                out.extend_from_slice(&self.pool[w_off as usize..w_off as usize + take]);
                emitted += take;
            }

            j = edge_next(e);
        }
        if let Some(el) = self.exact_len {
            debug_assert_eq!(out.len(), el);
        }
    }
}

/// Exact `island-loans-i9` sparse-count evaluator (`Cursor::direct`) over `DirectIslandTape`.
pub fn eval_island_tape(tape: &DirectIslandTape, out: &mut Vec<u8>) {
    out.resize(tape.n + 32, 0);
    let mut i = 0usize;
    let mut start = 0usize;
    let mut growth = 0isize;
    for &(stop, offset) in &tape.stops {
        let stop = stop as usize;
        i = burst(&tape.ops[start..stop], &tape.pool, out, i);
        let byte = out[i - 1];
        let n = tape.pool[offset as usize] as usize;
        growth += n as isize - 1;
        let need = (tape.n as isize + growth) as usize + 32;
        if out.len() < need {
            out.resize(need, 0);
        }
        out[i..i + n].fill(byte);
        i += n;
        start = stop;
    }
    i = burst(&tape.ops[start..], &tape.pool, out, i);
    out.truncate(i);
}

#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

// ================================================================================================
// Arm A3: Fixed 4-lane anchored direct-to-final-output emission (4 KiB L1d slabs, 1 u64 load/step)
// ================================================================================================

const ANCHORS: usize = 16;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MIN_ROWS_4LANE: usize = 256;

pub struct Lane4Arena {
    slabs: [Box<[u8; SLAB]>; LANES],
    scratch_slab: Box<[u8; SLAB]>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Default for Lane4Arena {
    fn default() -> Self {
        Self {
            slabs: std::array::from_fn(|_| vec![0u8; SLAB].into_boxed_slice().try_into().unwrap()),
            scratch_slab: vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
        }
    }
}

#[inline(always)]
fn push_byte_slab(
    slab: &mut [u8; SLAB],
    pos: &mut usize,
    seg: u8,
    chunks: &mut u32,
    b: u8,
    out: &mut Vec<u8>,
    chunk_seg: &mut Vec<u8>,
) {
    slab[*pos] = b;
    *pos += 1;
    if *pos == SLAB {
        out.extend_from_slice(&slab[..]);
        chunk_seg.push(seg);
        *chunks += 1;
        *pos = 0;
    }
}

#[inline]
fn push_slice_slab(
    slab: &mut [u8; SLAB],
    pos: &mut usize,
    seg: u8,
    chunks: &mut u32,
    mut src: &[u8],
    out: &mut Vec<u8>,
    chunk_seg: &mut Vec<u8>,
) {
    while !src.is_empty() {
        let space = SLAB - *pos;
        let take = src.len().min(space);
        slab[*pos..*pos + take].copy_from_slice(&src[..take]);
        *pos += take;
        src = &src[take..];
        if *pos == SLAB {
            out.extend_from_slice(&slab[..]);
            chunk_seg.push(seg);
            *chunks += 1;
            *pos = 0;
        }
    }
}

#[inline]
fn push_repeat_slab(
    slab: &mut [u8; SLAB],
    pos: &mut usize,
    seg: u8,
    chunks: &mut u32,
    byte: u8,
    mut count: usize,
    out: &mut Vec<u8>,
    chunk_seg: &mut Vec<u8>,
) {
    while count > 0 {
        let space = SLAB - *pos;
        let take = count.min(space);
        slab[*pos..*pos + take].fill(byte);
        *pos += take;
        count -= take;
        if *pos == SLAB {
            out.extend_from_slice(&slab[..]);
            chunk_seg.push(seg);
            *chunks += 1;
            *pos = 0;
        }
    }
}

impl ReducedBlock {
    /// Arm A3: Fixed 4-lane anchored direct-to-final-output emission (1 packed `u64` load per step,
    /// checking `ANCHOR_BIT` on the SAME already-loaded edge word `e` — zero extra random loads!).
    pub fn emit_direct_4lane(&mut self, out: &mut Vec<u8>, arena: &mut Lane4Arena) {
        let Some(exact_len) = self.exact_len else {
            self.emit_direct_1lane(out);
            return;
        };
        if !self.hazard_free || self.m < MIN_ROWS_4LANE || self.n == 0 {
            self.emit_direct_1lane(out);
            return;
        }

        let mut anchors = [0usize; ANCHORS];
        anchors[0] = self.start_thin as usize;
        let mut k = 1usize;
        let step = self.m / ANCHORS;
        for idx in 1..ANCHORS {
            let cand = (self.start_thin as usize + idx * step) % self.m;
            if !anchors[..k].contains(&cand) {
                anchors[k] = cand;
                k += 1;
            }
        }
        if k < LANES {
            self.emit_direct_1lane(out);
            return;
        }

        for &a in &anchors[..k] {
            self.edges[a] |= ANCHOR_BIT;
        }

        arena.chunk_seg.clear();
        arena.tails.clear();
        out.clear();
        out.reserve(exact_len);

        let mut seg_next_anchor = [0u8; ANCHORS];
        let mut seg_tail_off = [0u32; ANCHORS];
        let mut seg_tail_len = [0u16; ANCHORS];
        let mut seg_chunks = [0u32; ANCHORS];

        let mut lane_j = [0usize; LANES];
        let mut lane_pos = [0usize; LANES];
        let mut lane_seg = [0u8; LANES];
        let mut lane_chunks = [0u32; LANES];
        let mut lane_first = [true; LANES];
        let mut lane_alive = [true; LANES];
        let mut alive_count = LANES;
        let mut next_seg = LANES;
        for l in 0..LANES {
            lane_j[l] = anchors[l];
            lane_seg[l] = l as u8;
        }

        let mut total_steps = 0usize;
        let mut fallback = false;
        let edges = &self.edges;
        let words = &self.words;
        let pool = &self.pool;

        'walk: while alive_count > 0 {
            // Unrolled 4-lane lockstep pass: load all 4 edges so OOO hardware issues 4 independent loads!
            for l in 0..LANES {
                if !lane_alive[l] {
                    continue;
                }
                let j = lane_j[l];
                let e = edges[j];

                // Check ANCHOR_BIT on the SAME already-loaded word `e` (not on step 0)!
                if !lane_first[l] && (e & ANCHOR_BIT) != 0 {
                    let seg = lane_seg[l] as usize;
                    let end_anchor = anchors[..k].iter().position(|&a| a == j).unwrap();
                    seg_next_anchor[seg] = end_anchor as u8;
                    seg_chunks[seg] = lane_chunks[l];
                    seg_tail_off[seg] = arena.tails.len() as u32;
                    seg_tail_len[seg] = lane_pos[l] as u16;
                    arena
                        .tails
                        .extend_from_slice(&arena.slabs[l][..lane_pos[l]]);

                    if next_seg < k {
                        lane_j[l] = anchors[next_seg];
                        lane_pos[l] = 0;
                        lane_seg[l] = next_seg as u8;
                        lane_chunks[l] = 0;
                        lane_first[l] = true;
                        next_seg += 1;
                    } else {
                        lane_alive[l] = false;
                        alive_count -= 1;
                    }
                    continue;
                }
                lane_first[l] = false;

                if (e & COUNT_BIT) == 0 {
                    push_byte_slab(
                        &mut arena.slabs[l],
                        &mut lane_pos[l],
                        lane_seg[l],
                        &mut lane_chunks[l],
                        edge_byte(e),
                        out,
                        &mut arena.chunk_seg,
                    );
                } else {
                    let s_idx = self
                        .pinned_counts
                        .binary_search_by_key(&(j as u32), |&(p, _, _)| p)
                        .unwrap();
                    let (_, rep, count) = self.pinned_counts[s_idx];
                    if count > 0 {
                        push_repeat_slab(
                            &mut arena.slabs[l],
                            &mut lane_pos[l],
                            lane_seg[l],
                            &mut lane_chunks[l],
                            rep,
                            count as usize,
                            out,
                            &mut arena.chunk_seg,
                        );
                    }
                }

                let w_idx = edge_word(e);
                if w_idx != 0 {
                    let (w_off, w_len) = words[w_idx];
                    push_slice_slab(
                        &mut arena.slabs[l],
                        &mut lane_pos[l],
                        lane_seg[l],
                        &mut lane_chunks[l],
                        &pool[w_off as usize..(w_off + w_len) as usize],
                        out,
                        &mut arena.chunk_seg,
                    );
                }

                lane_j[l] = edge_next(e);
                total_steps += 1;
                if total_steps > self.m {
                    fallback = true;
                    break 'walk;
                }
            }
        }

        for &a in &anchors[..k] {
            self.edges[a] &= !ANCHOR_BIT;
        }

        if fallback || total_steps != self.m {
            self.emit_direct_1lane(out);
            return;
        }

        let mut seg_order = [0u8; ANCHORS];
        let mut cur = 0usize;
        let mut seen_segs = 0usize;
        let mut total_bytes = 0usize;
        loop {
            if seen_segs >= k {
                self.emit_direct_1lane(out);
                return;
            }
            seg_order[seen_segs] = cur as u8;
            total_bytes += seg_chunks[cur] as usize * SLAB + seg_tail_len[cur] as usize;
            seen_segs += 1;
            cur = seg_next_anchor[cur] as usize;
            if cur == 0 {
                break;
            }
        }
        if seen_segs != k || total_bytes != exact_len {
            self.emit_direct_1lane(out);
            return;
        }

        let n_chunks = arena.chunk_seg.len();
        let mut seg_chunk_start = [0usize; ANCHORS];
        let mut acc = 0usize;
        for &s in &seg_order[..k] {
            seg_chunk_start[s as usize] = acc;
            acc += seg_chunks[s as usize] as usize;
        }
        debug_assert_eq!(acc, n_chunks);

        let mut seg_chunk_cur = seg_chunk_start;
        arena.order.clear();
        arena.order.resize(n_chunks, 0);
        for (src_idx, &seg) in arena.chunk_seg.iter().enumerate() {
            let dst_idx = seg_chunk_cur[seg as usize];
            seg_chunk_cur[seg as usize] += 1;
            arena.order[dst_idx] = src_idx as u16;
        }

        arena.visited.clear();
        arena.visited.resize(n_chunks, false);
        let tmp = &mut arena.scratch_slab;
        for start in 0..n_chunks {
            if arena.visited[start] || arena.order[start] as usize == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut hole = start;
            loop {
                arena.visited[hole] = true;
                let src = arena.order[hole] as usize;
                if src == start {
                    out[hole * SLAB..(hole + 1) * SLAB].copy_from_slice(&tmp[..]);
                    break;
                }
                let (src_lo, dst_lo) = (src * SLAB, hole * SLAB);
                out.copy_within(src_lo..src_lo + SLAB, dst_lo);
                hole = src;
            }
        }

        out.resize(exact_len, 0);
        let mut write_end = exact_len;
        for &s_u8 in seg_order[..k].iter().rev() {
            let s = s_u8 as usize;
            let tlen = seg_tail_len[s] as usize;
            let toff = seg_tail_off[s] as usize;
            write_end -= tlen;
            if tlen > 0 {
                out[write_end..write_end + tlen].copy_from_slice(&arena.tails[toff..toff + tlen]);
            }
            let c_cnt = seg_chunks[s] as usize;
            if c_cnt > 0 {
                let bytes = c_cnt * SLAB;
                let src_start = seg_chunk_start[s] * SLAB;
                write_end -= bytes;
                if src_start != write_end {
                    out.copy_within(src_start..src_start + bytes, write_end);
                }
            }
        }
        debug_assert_eq!(write_end, 0);
    }
}
