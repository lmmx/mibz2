mod proto;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{Cells, InverseBwt, LazyCells};
use mibz2::runs::{front, Runs};
use mibz2::Kernels;
use proto::{EagerArm, LazyArm, ProtoKernel};
use std::collections::HashMap;
use std::fs::File;
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

struct LoadedBlock {
    id: usize,
    window: String,
    window_block: usize,
    n: usize,
    p: u32,
    runs: Runs,
    recs: Vec<u16>,
    eager_admitted: bool,
    lazy_admitted: bool,
    eager_cells: usize,
    lazy_cells: usize,
}

fn decode_mtf_runs(seq_to_unseq: &[u8; 256], syms: &[u16], eob: u16) -> (Vec<u16>, usize) {
    let mut mtf = *seq_to_unseq;
    let mut recs: Vec<u16> = Vec::with_capacity(syms.len());
    let mut n = 0usize;
    let mut push_run = |byte: u8, mut len: usize| {
        n += len;
        while len > 0 {
            let chunk = len.min(127);
            if let Some(last) = recs.last_mut() {
                if (*last >> 8) as u8 == byte && ((*last & 0xFF) as usize + chunk) <= 127 {
                    *last += chunk as u16;
                    len -= chunk;
                    continue;
                }
            }
            recs.push(((byte as u16) << 8) | (chunk as u16));
            len -= chunk;
        }
    };
    let mut i = 0;
    while i < syms.len() {
        let s = syms[i];
        if s == eob {
            break;
        }
        if s <= 1 {
            let mut run = 0usize;
            let mut power = 1usize;
            while i < syms.len() && syms[i] <= 1 {
                run += (syms[i] as usize + 1) * power;
                power <<= 1;
                i += 1;
            }
            push_run(mtf[0], run);
        } else {
            let idx = (s - 1) as usize;
            let byte = mtf[idx];
            mtf.copy_within(0..idx, 1);
            mtf[0] = byte;
            push_run(byte, 1);
            i += 1;
        }
    }
    (recs, n)
}

fn load_wikidata_blocks(windows_dir: &Path) -> Vec<LoadedBlock> {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut eager_probe = Cells::default();
    let mut lazy_probe = LazyCells::default();
    let mut out = Vec::new();

    for w_idx in 0..12 {
        let name = format!("w{w_idx:02}");
        let path = windows_dir.join(format!("{name}.bin"));
        let data = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut syms = Vec::new();
        let mut w_blk = 0usize;
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let mut r = Runs::default();
                    let n = front(&b, &mut r, k)
                        .unwrap_or_else(|e| panic!("{name} block {w_blk}: runs::front: {e}"));
                    let (recs, n2) = decode_mtf_runs(&b.seq_to_unseq, &b.syms, b.eob);
                    assert_eq!(n, n2, "MTF run decode length mismatch");
                    let p = b.orig_ptr;

                    let prev_ea = eager_probe.counts();
                    out.clear();
                    assert!(eager_probe.invert_runs(&r, n, p, &mut out, k));
                    let post_ea = eager_probe.counts();
                    let eager_admitted = post_ea.admitted > prev_ea.admitted;
                    let eager_cells = post_ea.cells - prev_ea.cells;

                    let prev_la = lazy_probe.counts();
                    let mut out_l = Vec::new();
                    assert!(lazy_probe.invert_runs(&r, n, p, &mut out_l, k));
                    let post_la = lazy_probe.counts();
                    let lazy_admitted = post_la.admitted > prev_la.admitted;
                    let lazy_cells = post_la.cells - prev_la.cells;
                    assert_eq!(out, out_l, "eager vs lazy mismatch on {name} block {w_blk}");

                    blocks.push(LoadedBlock {
                        id: blocks.len(),
                        window: name.clone(),
                        window_block: w_blk,
                        n,
                        p,
                        runs: r,
                        recs,
                        eager_admitted,
                        lazy_admitted,
                        eager_cells,
                        lazy_cells,
                    });
                    syms = b.syms;
                    bit = end;
                    w_blk += 1;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((e, _)) => panic!("{name} at bit {bit}: {e}"),
            }
        }
    }
    blocks
}

#[derive(Default, Clone)]
struct BlockCensus {
    id: usize,
    window: String,
    window_block: usize,
    n: usize,
    letters: usize,
    eager_admitted: bool,
    lazy_admitted: bool,
    steps: u64,
    t_wins: u64,
    b_wins: u64,
    eq_cuts: u64,
    short_cuts: u64,
    long_cuts: u64,
    // Same-winner strict unmarked phases (matching 02:12Z same_winner_phases.py)
    phases_ge2: u64,
    phases_t_ge2: u64,
    phases_b_ge2: u64,
    phase_splices_saved: u64,
    phase_t_splices_saved: u64,
    phase_b_splices_saved: u64,
    phase_splices_ge8: u64,
    phase_max_len: u64,
    // Full streak (strict prefix + terminal cut by same winner, e.g. T^k E)
    streak_splices_saved: u64,
    // Inside strict phases: short vs long word constructions
    phase_short_saved: u64,
    phase_long_saved: u64,
    // Equal-loser cohorts inside strict phases (canonical word equality)
    eq_loser_canon_saved_ge2: u64,
    eq_loser_canon_saved_ge8: u64,
    eq_loser_canon_inline_saved_ge2: u64,
    eq_loser_canon_inline_saved_ge8: u64,
    eq_loser_canon_long_saved_ge2: u64,
    // Equal-loser streaks with ZERO-HASH raw physical handle equality (bw == prev_bw / aw == prev_aw)
    eq_loser_phys_saved_ge2: u64,
    eq_loser_phys_inline_saved_ge2: u64,
    eq_loser_phys_t_inline_saved: u64,
    eq_loser_phys_b_inline_saved: u64,
    // Global vs per-phase word deduplication
    fresh_words: u64,
    fresh_long: u64,
    per_phase_words: u64,
    per_phase_long: u64,
    global_canon_words: u64,
    global_canon_long: u64,
    // Phase-native long grammar <U; V_1..V_k>
    // For each phase, count consecutive/grouped long cuts sharing U
    phase_long_rules_total: u64,
    phase_long_groups_ge2: u64,
    phase_long_u_saved: u64, // number of redundant 8-byte U slots eliminated
    // Width monotonicity inside phases of k >= 3 (Q2 of 02:12Z)
    phases_ge3: u64,
    phases_ge3_nondec: u64,
    phases_ge3_noninc: u64,
    phases_ge3_const: u64,
    phases_ge3_unimodal: u64,
    width_transitions_ge3: u64,
    width_up_ge3: u64,
    width_down_ge3: u64,
    width_eq_ge3: u64,
}

fn check_unimodal(ws: &[u32]) -> bool {
    // non-decreasing then non-increasing, or non-increasing then non-decreasing
    let mut i = 0;
    while i + 1 < ws.len() && ws[i] <= ws[i + 1] {
        i += 1;
    }
    while i + 1 < ws.len() && ws[i] >= ws[i + 1] {
        i += 1;
    }
    if i + 1 == ws.len() {
        return true;
    }
    let mut j = 0;
    while j + 1 < ws.len() && ws[j] >= ws[j + 1] {
        j += 1;
    }
    while j + 1 < ws.len() && ws[j] <= ws[j + 1] {
        j += 1;
    }
    j + 1 == ws.len()
}

/// Exact marked right-end induction simulator matching `src/cells.rs` (`slots` + `induce_cells`)
/// letter-for-letter and cut-for-cut, collecting phase, cohort, interning, grammar and width stats.
fn run_block_census(blk: &LoadedBlock) -> BlockCensus {
    let recs = &blk.recs;
    let n = blk.n;
    let p = blk.p;

    // Build initial letters identically to `src/cells.rs::slots`
    let mut row = 0u32;
    let mut prev = 256usize;
    let mut start = 0u32;
    let mut at = 0usize;
    let mut at_start = 0u32;
    for (i, &rec) in recs.iter().enumerate() {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        if c != prev {
            start = row;
        }
        prev = c;
        if p.wrapping_sub(row) < len {
            at = i;
            at_start = start;
        }
        row += len;
    }
    assert_eq!(row as usize, n);
    let cz = (recs[at] >> 8) as usize;
    let mut ia = at;
    let mut ib = at + 1;
    while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
        ia -= 1;
    }
    while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
        ib += 1;
    }
    let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
    let off = p - at_start;

    let mut top_order: Vec<usize> = Vec::new();
    let mut width: Vec<u32> = Vec::new();
    let mut word_len: Vec<u32> = Vec::new();
    let mut marked: Vec<bool> = Vec::new();
    let mut canon_id: Vec<u32> = Vec::new();
    let mut phys_id: Vec<u32> = Vec::new();
    let mut by_byte: [Vec<usize>; 256] = std::array::from_fn(|_| Vec::new());

    let mut add_letter = |lam: u32, c: usize, is_mark: bool| {
        let id = width.len();
        top_order.push(id);
        width.push(lam);
        word_len.push(1);
        marked.push(is_mark);
        canon_id.push(c as u32);
        phys_id.push(c as u32); // Initial single-byte letters share canonical byte handle in Cells!
        by_byte[c].push(id);
    };

    let mut i = 0;
    while i < recs.len() {
        if i == ia {
            if off > 0 {
                add_letter(off, cz, false);
            }
            add_letter(1, cz, true);
            if total - off > 1 {
                add_letter(total - off - 1, cz, false);
            }
            i = ib;
            continue;
        }
        let c = (recs[i] >> 8) as usize;
        let mut lam = (recs[i] & 0xFF) as u32;
        i += 1;
        while i < recs.len() && (recs[i] >> 8) as usize == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        add_letter(lam, c, false);
    }

    let letters = width.len();
    let mut bot_order: Vec<usize> = Vec::with_capacity(letters);
    for bucket in &by_byte {
        bot_order.extend_from_slice(bucket);
    }
    assert_eq!(bot_order.len(), letters);

    // Linked lists for top and bottom orders, matching src/cells.rs slot recycling
    // Each letter id has prev_t, next_t, prev_b, next_b (or simply prev links, since cells are inserted
    // right after their surviving partner — exact same pointers as src/cells.rs!)
    // Actually we only need prev links (`t_prev`, `b_prev`), because in src/cells.rs a cell cut from A
    // is inserted at A's bottom slot `bs` (shifting `bs` to the promised slot `fb`, which points to `b_prev[bs]`)!
    // Let's use exact `src/cells.rs` slot pointers so the sequence of cuts is 100% identical!
    const NONE: usize = usize::MAX;
    let mut t_prev = vec![NONE; letters];
    let mut b_prev = vec![NONE; letters];
    let mut t_other = vec![0usize; letters]; // top slot -> bottom slot
    let mut b_top = vec![0usize; letters]; // bottom slot -> top slot

    for (idx, &lid) in top_order.iter().enumerate() {
        if idx > 0 {
            t_prev[lid] = top_order[idx - 1];
        }
    }
    for (idx, &lid) in bot_order.iter().enumerate() {
        if idx > 0 {
            b_prev[lid] = bot_order[idx - 1];
        }
        // Initially letter `lid` uses top slot `lid` and bottom slot `lid`
        t_other[lid] = lid;
        b_top[lid] = lid;
    }

    let mut sa = *top_order.last().unwrap();
    let mut sb = *bot_order.last().unwrap();

    let mut census = BlockCensus {
        id: blk.id,
        window: blk.window.clone(),
        window_block: blk.window_block,
        n,
        letters,
        eager_admitted: blk.eager_admitted,
        lazy_admitted: blk.lazy_admitted,
        ..Default::default()
    };

    let mut global_canon_map: HashMap<(u32, u32), u32> = HashMap::with_capacity(letters);
    let mut next_canon_id = 256u32;
    let mut next_phys_id = 256u32;

    // Phase tracking state
    // key: Some((dir, winner_slot)) where dir: 0 = T (top wins), 1 = B (bottom wins)
    let mut cur_phase: Option<(u8, usize)> = None;
    let mut cur_phase_len: u64 = 0;
    let mut cur_phase_widths: Vec<u32> = Vec::new();
    let mut cur_phase_short: u64 = 0;
    let mut cur_phase_long: u64 = 0;
    let mut cur_phase_canon_seen: HashMap<u32, ()> = HashMap::new();
    let mut cur_phase_canon_long_seen: HashMap<u32, ()> = HashMap::new();
    // Equal-loser streak tracking within current strict phase
    let mut cur_eq_canon_key: Option<(u32, bool)> = None; // (loser_canon, is_inline_result)
    let mut cur_eq_canon_len: u64 = 0;
    let mut cur_eq_phys_key: Option<(u32, bool, u8)> = None; // (loser_phys, is_inline_result, dir)
    let mut cur_eq_phys_len: u64 = 0;

    // Full streak tracking (including terminal E cut with same winner)
    let mut cur_streak_key: Option<(u8, usize)> = None;
    let mut cur_streak_len: u64 = 0;

    let flush_eq_canon = |key: &mut Option<(u32, bool)>, len: &mut u64, c: &mut BlockCensus| {
        if let Some((_, is_inline)) = *key {
            if *len >= 2 {
                let saved = *len - 1;
                c.eq_loser_canon_saved_ge2 += saved;
                if *len >= 8 {
                    c.eq_loser_canon_saved_ge8 += saved;
                }
                if is_inline {
                    c.eq_loser_canon_inline_saved_ge2 += saved;
                    if *len >= 8 {
                        c.eq_loser_canon_inline_saved_ge8 += saved;
                    }
                } else {
                    c.eq_loser_canon_long_saved_ge2 += saved;
                }
            }
        }
        *key = None;
        *len = 0;
    };

    let flush_eq_phys = |key: &mut Option<(u32, bool, u8)>, len: &mut u64, c: &mut BlockCensus| {
        if let Some((_, is_inline, dir)) = *key {
            if *len >= 2 {
                let saved = *len - 1;
                c.eq_loser_phys_saved_ge2 += saved;
                if is_inline {
                    c.eq_loser_phys_inline_saved_ge2 += saved;
                    if dir == 0 {
                        c.eq_loser_phys_t_inline_saved += saved;
                    } else {
                        c.eq_loser_phys_b_inline_saved += saved;
                    }
                }
            }
        }
        *key = None;
        *len = 0;
    };

    let flush_phase = |cur: &mut Option<(u8, usize)>,
                       plen: &mut u64,
                       pwidths: &mut Vec<u32>,
                       pshort: &mut u64,
                       plong: &mut u64,
                       pseen: &mut HashMap<u32, ()>,
                       plong_seen: &mut HashMap<u32, ()>,
                       eq_c_k: &mut Option<(u32, bool)>,
                       eq_c_l: &mut u64,
                       eq_p_k: &mut Option<(u32, bool, u8)>,
                       eq_p_l: &mut u64,
                       c: &mut BlockCensus| {
        flush_eq_canon(eq_c_k, eq_c_l, c);
        flush_eq_phys(eq_p_k, eq_p_l, c);
        if let Some((dir, _)) = *cur {
            let k = *plen;
            if k >= 2 {
                c.phases_ge2 += 1;
                let saved = k - 1;
                c.phase_splices_saved += saved;
                if dir == 0 {
                    c.phases_t_ge2 += 1;
                    c.phase_t_splices_saved += saved;
                } else {
                    c.phases_b_ge2 += 1;
                    c.phase_b_splices_saved += saved;
                }
                if k >= 8 {
                    c.phase_splices_ge8 += saved;
                }
                if k > c.phase_max_len {
                    c.phase_max_len = k;
                }
                // Proportional split of saved splices: if all k are short, k-1 short; if mixed, count (pshort-1).max(0) etc.
                // Exact accounting: cuts in phases >= 2 are `k`; saved splices are `k - 1`.
                // For short/long: count short cuts & long cuts in phases >= 2 minus 1 per phase (attributed to first cut).
                if *pshort > 0 {
                    c.phase_short_saved +=
                        (*pshort).saturating_sub(if *plong == 0 { 1 } else { 0 });
                }
                if *plong > 0 {
                    c.phase_long_saved += (*plong).saturating_sub(1);
                }
            }
            if *plong >= 2 {
                c.phase_long_groups_ge2 += 1;
                c.phase_long_u_saved += *plong - 1;
            }
            c.phase_long_rules_total += *plong;
            c.per_phase_words += pseen.len() as u64;
            c.per_phase_long += plong_seen.len() as u64;

            if k >= 3 {
                c.phases_ge3 += 1;
                let mut nondec = true;
                let mut noninc = true;
                let mut all_eq = true;
                for w in pwidths.windows(2) {
                    c.width_transitions_ge3 += 1;
                    if w[1] > w[0] {
                        noninc = false;
                        all_eq = false;
                        c.width_up_ge3 += 1;
                    } else if w[1] < w[0] {
                        nondec = false;
                        all_eq = false;
                        c.width_down_ge3 += 1;
                    } else {
                        c.width_eq_ge3 += 1;
                    }
                }
                if nondec {
                    c.phases_ge3_nondec += 1;
                }
                if noninc {
                    c.phases_ge3_noninc += 1;
                }
                if all_eq {
                    c.phases_ge3_const += 1;
                }
                if check_unimodal(pwidths) {
                    c.phases_ge3_unimodal += 1;
                }
            }
        }
        *cur = None;
        *plen = 0;
        pwidths.clear();
        *pshort = 0;
        *plong = 0;
        pseen.clear();
        plong_seen.clear();
    };

    'fresh: loop {
        let mut na = t_prev[sa];
        let mut ra = width[sa];
        let mut a_len = word_len[sa];
        let mut a_mark = marked[sa];
        let mut a_canon = canon_id[sa];
        let mut a_phys = phys_id[sa];
        let mut bs = t_other[sa];

        let mut nb = b_prev[sb];
        let mut ts = b_top[sb];
        let mut rb = width[ts];
        let mut b_len = word_len[ts];
        let mut b_mark = marked[ts];
        let mut b_canon = canon_id[ts];
        let mut b_phys = phys_id[ts];

        let mut fa = sa;
        let mut fb = sb;

        if bs == sb {
            // Closed cycle
            if a_mark {
                break 'fresh;
            }
            flush_phase(
                &mut cur_phase,
                &mut cur_phase_len,
                &mut cur_phase_widths,
                &mut cur_phase_short,
                &mut cur_phase_long,
                &mut cur_phase_canon_seen,
                &mut cur_phase_canon_long_seen,
                &mut cur_eq_canon_key,
                &mut cur_eq_canon_len,
                &mut cur_eq_phys_key,
                &mut cur_eq_phys_len,
                &mut census,
            );
            if cur_streak_len >= 2 {
                census.streak_splices_saved += cur_streak_len - 1;
            }
            cur_streak_key = None;
            cur_streak_len = 0;
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            census.steps += 1;
            let c_len = a_len + b_len;
            let c_mark = a_mark || b_mark;
            let is_small = !c_mark && c_len <= 16;
            if is_small {
                census.short_cuts += 1;
            } else {
                census.long_cuts += 1;
            }
            census.fresh_words += 1;
            if !is_small {
                census.fresh_long += 1;
            }

            let c_canon = if c_mark {
                let id = next_canon_id;
                next_canon_id += 1;
                census.global_canon_words += 1;
                census.global_canon_long += 1;
                id
            } else {
                *global_canon_map
                    .entry((a_canon, b_canon))
                    .or_insert_with(|| {
                        let id = next_canon_id;
                        next_canon_id += 1;
                        census.global_canon_words += 1;
                        if !is_small {
                            census.global_canon_long += 1;
                        }
                        id
                    })
            };
            let c_phys = next_phys_id;
            next_phys_id += 1;

            // Phase classification (strict, unmarked, matching 02:12Z same_winner_phases.py)
            let pkey = if !c_mark && ra > rb {
                Some((0u8, fa))
            } else if !c_mark && rb > ra {
                Some((1u8, fb))
            } else {
                None
            };

            // Full streak classification (includes terminal E cut continuing same winner)
            if let Some(pk) = pkey {
                if cur_streak_key == Some(pk) {
                    cur_streak_len += 1;
                } else {
                    if cur_streak_len >= 2 {
                        census.streak_splices_saved += cur_streak_len - 1;
                    }
                    cur_streak_key = Some(pk);
                    cur_streak_len = 1;
                }
            } else if ra == rb && !c_mark {
                // E-cut: continues current streak if either fa or fb matches cur_streak_key!
                if cur_streak_key == Some((0, fa)) || cur_streak_key == Some((1, fb)) {
                    cur_streak_len += 1;
                }
                if cur_streak_len >= 2 {
                    census.streak_splices_saved += cur_streak_len - 1;
                }
                cur_streak_key = None;
                cur_streak_len = 0;
            } else {
                if cur_streak_len >= 2 {
                    census.streak_splices_saved += cur_streak_len - 1;
                }
                cur_streak_key = None;
                cur_streak_len = 0;
            }

            if let Some((dir, wslot)) = pkey {
                let loser_w = if dir == 0 { rb } else { ra };
                let loser_canon = if dir == 0 { b_canon } else { a_canon };
                let loser_phys = if dir == 0 { b_phys } else { a_phys };
                if cur_phase != Some((dir, wslot)) {
                    flush_phase(
                        &mut cur_phase,
                        &mut cur_phase_len,
                        &mut cur_phase_widths,
                        &mut cur_phase_short,
                        &mut cur_phase_long,
                        &mut cur_phase_canon_seen,
                        &mut cur_phase_canon_long_seen,
                        &mut cur_eq_canon_key,
                        &mut cur_eq_canon_len,
                        &mut cur_eq_phys_key,
                        &mut cur_eq_phys_len,
                        &mut census,
                    );
                    cur_phase = Some((dir, wslot));
                }
                cur_phase_len += 1;
                cur_phase_widths.push(loser_w);
                if is_small {
                    cur_phase_short += 1;
                } else {
                    cur_phase_long += 1;
                }
                cur_phase_canon_seen.insert(loser_canon, ());
                if !is_small {
                    cur_phase_canon_long_seen.insert(loser_canon, ());
                }

                // Equal-loser canonical cohort
                let ck = Some((loser_canon, is_small));
                if cur_eq_canon_key == ck {
                    cur_eq_canon_len += 1;
                } else {
                    flush_eq_canon(&mut cur_eq_canon_key, &mut cur_eq_canon_len, &mut census);
                    cur_eq_canon_key = ck;
                    cur_eq_canon_len = 1;
                }

                // Equal-loser physical-handle cohort (zero hash!)
                let pk_phys = Some((loser_phys, is_small, dir));
                if cur_eq_phys_key == pk_phys {
                    cur_eq_phys_len += 1;
                } else {
                    flush_eq_phys(&mut cur_eq_phys_key, &mut cur_eq_phys_len, &mut census);
                    cur_eq_phys_key = pk_phys;
                    cur_eq_phys_len = 1;
                }
            } else {
                flush_phase(
                    &mut cur_phase,
                    &mut cur_phase_len,
                    &mut cur_phase_widths,
                    &mut cur_phase_short,
                    &mut cur_phase_long,
                    &mut cur_phase_canon_seen,
                    &mut cur_phase_canon_long_seen,
                    &mut cur_eq_canon_key,
                    &mut cur_eq_canon_len,
                    &mut cur_eq_phys_key,
                    &mut cur_eq_phys_len,
                    &mut census,
                );
                // Non-phase cut counts as 1 word in per-phase policy
                census.per_phase_words += 1;
                if !is_small {
                    census.per_phase_long += 1;
                }
            }

            // Execute exact Cells slot transition
            if ra == rb {
                census.eq_cuts += 1;
                width[ts] = ra;
                word_len[ts] = c_len;
                marked[ts] = c_mark;
                canon_id[ts] = c_canon;
                phys_id[ts] = c_phys;
                t_other[ts] = bs;
                b_top[bs] = ts;
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                census.t_wins += 1;
                width[ts] = rb;
                word_len[ts] = c_len;
                marked[ts] = c_mark;
                canon_id[ts] = c_canon;
                phys_id[ts] = c_phys;
                t_other[ts] = bs;
                b_prev[fb] = b_prev[bs];
                b_prev[bs] = fb;
                b_top[bs] = ts;
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                nb = b_prev[s];
                ts = b_top[s];
                rb = width[ts];
                b_len = word_len[ts];
                b_mark = marked[ts];
                b_canon = canon_id[ts];
                b_phys = phys_id[ts];
            } else {
                census.b_wins += 1;
                b_top[bs] = ts;
                t_prev[fa] = t_prev[ts];
                t_prev[ts] = fa;
                width[ts] = ra;
                word_len[ts] = c_len;
                marked[ts] = c_mark;
                canon_id[ts] = c_canon;
                phys_id[ts] = c_phys;
                t_other[ts] = bs;
                ts = fa;
                rb -= ra;

                let s = na;
                fa = s;
                na = t_prev[s];
                ra = width[s];
                a_len = word_len[s];
                a_mark = marked[s];
                a_canon = canon_id[s];
                a_phys = phys_id[s];
                bs = t_other[s];
            }
        }
    }

    flush_phase(
        &mut cur_phase,
        &mut cur_phase_len,
        &mut cur_phase_widths,
        &mut cur_phase_short,
        &mut cur_phase_long,
        &mut cur_phase_canon_seen,
        &mut cur_phase_canon_long_seen,
        &mut cur_eq_canon_key,
        &mut cur_eq_canon_len,
        &mut cur_eq_phys_key,
        &mut cur_eq_phys_len,
        &mut census,
    );
    if cur_streak_len >= 2 {
        census.streak_splices_saved += cur_streak_len - 1;
    }

    // Verify exact step count match with shipped Cells/LazyCells!
    if blk.eager_admitted {
        assert_eq!(
            census.steps as usize, blk.eager_cells,
            "step count mismatch vs shipped eager Cells on block {}",
            blk.id
        );
    }
    if blk.lazy_admitted {
        assert_eq!(
            census.steps as usize, blk.lazy_cells,
            "step count mismatch vs shipped lazy Cells on block {}",
            blk.id
        );
    }
    census
}

fn summarize(label: &str, rows: &[&BlockCensus]) {
    let n_blk = rows.len();
    let tot_n: u64 = rows.iter().map(|r| r.n as u64).sum();
    let tot_let: u64 = rows.iter().map(|r| r.letters as u64).sum();
    let tot_steps: u64 = rows.iter().map(|r| r.steps).sum();
    let tot_t: u64 = rows.iter().map(|r| r.t_wins).sum();
    let tot_b: u64 = rows.iter().map(|r| r.b_wins).sum();
    let tot_e: u64 = rows.iter().map(|r| r.eq_cuts).sum();
    let tot_short: u64 = rows.iter().map(|r| r.short_cuts).sum();
    let tot_long: u64 = rows.iter().map(|r| r.long_cuts).sum();
    let ph_ge2: u64 = rows.iter().map(|r| r.phases_ge2).sum();
    let ph_t_ge2: u64 = rows.iter().map(|r| r.phases_t_ge2).sum();
    let ph_b_ge2: u64 = rows.iter().map(|r| r.phases_b_ge2).sum();
    let sp_saved: u64 = rows.iter().map(|r| r.phase_splices_saved).sum();
    let sp_t_saved: u64 = rows.iter().map(|r| r.phase_t_splices_saved).sum();
    let sp_b_saved: u64 = rows.iter().map(|r| r.phase_b_splices_saved).sum();
    let sp_ge8: u64 = rows.iter().map(|r| r.phase_splices_ge8).sum();
    let max_ph: u64 = rows.iter().map(|r| r.phase_max_len).max().unwrap_or(0);
    let streak_saved: u64 = rows.iter().map(|r| r.streak_splices_saved).sum();
    let eq_c2: u64 = rows.iter().map(|r| r.eq_loser_canon_saved_ge2).sum();
    let eq_c8: u64 = rows.iter().map(|r| r.eq_loser_canon_saved_ge8).sum();
    let eq_ci2: u64 = rows.iter().map(|r| r.eq_loser_canon_inline_saved_ge2).sum();
    let eq_ci8: u64 = rows.iter().map(|r| r.eq_loser_canon_inline_saved_ge8).sum();
    let eq_cl2: u64 = rows.iter().map(|r| r.eq_loser_canon_long_saved_ge2).sum();
    let eq_p2: u64 = rows.iter().map(|r| r.eq_loser_phys_saved_ge2).sum();
    let eq_pi2: u64 = rows.iter().map(|r| r.eq_loser_phys_inline_saved_ge2).sum();
    let eq_pti: u64 = rows.iter().map(|r| r.eq_loser_phys_t_inline_saved).sum();
    let eq_pbi: u64 = rows.iter().map(|r| r.eq_loser_phys_b_inline_saved).sum();
    let fresh_w: u64 = rows.iter().map(|r| r.fresh_words).sum();
    let fresh_l: u64 = rows.iter().map(|r| r.fresh_long).sum();
    let pp_w: u64 = rows.iter().map(|r| r.per_phase_words).sum();
    let pp_l: u64 = rows.iter().map(|r| r.per_phase_long).sum();
    let gl_w: u64 = rows.iter().map(|r| r.global_canon_words).sum();
    let gl_l: u64 = rows.iter().map(|r| r.global_canon_long).sum();
    let pl_tot: u64 = rows.iter().map(|r| r.phase_long_rules_total).sum();
    let pl_grp: u64 = rows.iter().map(|r| r.phase_long_groups_ge2).sum();
    let pl_usav: u64 = rows.iter().map(|r| r.phase_long_u_saved).sum();
    let p3: u64 = rows.iter().map(|r| r.phases_ge3).sum();
    let p3_nd: u64 = rows.iter().map(|r| r.phases_ge3_nondec).sum();
    let p3_ni: u64 = rows.iter().map(|r| r.phases_ge3_noninc).sum();
    let p3_eq: u64 = rows.iter().map(|r| r.phases_ge3_const).sum();
    let p3_uni: u64 = rows.iter().map(|r| r.phases_ge3_unimodal).sum();
    let wt: u64 = rows.iter().map(|r| r.width_transitions_ge3).sum();
    let wu: u64 = rows.iter().map(|r| r.width_up_ge3).sum();
    let wd: u64 = rows.iter().map(|r| r.width_down_ge3).sum();
    let we: u64 = rows.iter().map(|r| r.width_eq_ge3).sum();

    let pct = |a: u64, b: u64| {
        if b == 0 {
            0.0
        } else {
            100.0 * a as f64 / b as f64
        }
    };
    println!(
        "=== {label} ({n_blk} blocks, n={tot_n}, letters={tot_let}, r/n={:.4}) ===",
        tot_let as f64 / tot_n as f64
    );
    println!(
        "  steps={tot_steps} (T={tot_t} {:.2}%, B={tot_b} {:.2}%, E={tot_e} {:.2}%)",
        pct(tot_t, tot_steps),
        pct(tot_b, tot_steps),
        pct(tot_e, tot_steps)
    );
    println!(
        "  short(<=16B)={tot_short} ({:.2}%), long(>16B|mark)={tot_long} ({:.2}%)",
        pct(tot_short, tot_steps),
        pct(tot_long, tot_steps)
    );
    println!("  same-winner strict phases (k>=2): count={ph_ge2} (T={ph_t_ge2}, B={ph_b_ge2}), max_k={max_ph}");
    println!("  splices saved (strict k>=2): {sp_saved} ({:.2}% of steps; T={sp_t_saved} {:.2}%, B={sp_b_saved} {:.2}%)", pct(sp_saved, tot_steps), pct(sp_t_saved, tot_steps), pct(sp_b_saved, tot_steps));
    println!("  splices saved (strict k>=8): {sp_ge8} ({:.2}% of steps); full streak incl terminal E: {streak_saved} ({:.2}%)", pct(sp_ge8, tot_steps), pct(streak_saved, tot_steps));
    println!("  equal-loser cohorts (canonical): k>=2 saved={eq_c2} ({:.2}%), k>=8 saved={eq_c8} ({:.2}%)", pct(eq_c2, tot_steps), pct(eq_c8, tot_steps));
    println!("    of which W16 inline: k>=2 saved={eq_ci2} ({:.2}%), k>=8 saved={eq_ci8} ({:.2}%); long k>=2 saved={eq_cl2} ({:.2}%)", pct(eq_ci2, tot_steps), pct(eq_ci8, tot_steps), pct(eq_cl2, tot_steps));
    println!("  equal-loser cohorts (ZERO-HASH phys handle): k>=2 saved={eq_p2} ({:.2}%), inline={eq_pi2} ({:.2}%: T={eq_pti}, B={eq_pbi})", pct(eq_p2, tot_steps), pct(eq_pi2, tot_steps));
    println!("  words built (all / long): fresh={fresh_w}/{fresh_l}, per-phase={pp_w}/{pp_l} ({:.1}%/{:.1}% saved), global={gl_w}/{gl_l} ({:.1}%/{:.1}% saved)",
        pct(fresh_w - pp_w, fresh_w), pct(fresh_l - pp_l, fresh_l),
        pct(fresh_w - gl_w, fresh_w), pct(fresh_l - gl_l, fresh_l));
    println!("  phase-native long grammar <U; V1..Vk>: long cuts in phases={pl_tot} ({:.2}% of long), groups(>=2)={pl_grp}, redundant 8B U-slots={pl_usav} ({:.2}% of long rules, {:.2}% of rule bytes)",
        pct(pl_tot, tot_long), pct(pl_usav, tot_long), pct(pl_usav, 2 * tot_long));
    println!("  phase width monotonicity (k>=3, count={p3}): nondec={p3_nd} ({:.1}%), noninc={p3_ni} ({:.1}%), const={p3_eq} ({:.1}%), unimodal={p3_uni} ({:.1}%)",
        pct(p3_nd, p3), pct(p3_ni, p3), pct(p3_eq, p3), pct(p3_uni, p3));
    println!("  width transitions (k>=3, total={wt}): up={wu} ({:.1}%), down={wd} ({:.1}%), eq={we} ({:.1}%)",
        pct(wu, wt), pct(wd, wt), pct(we, wt));
}

struct FastBlock {
    id: usize,
    n: usize,
    p: u32,
    runs: Runs,
}

fn load_admitted_runs_only(
    windows_dir: &Path,
    csv_path: &Path,
    want_lazy: bool,
    stride: usize,
) -> Vec<FastBlock> {
    let csv = std::fs::read_to_string(csv_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", csv_path.display()));
    let mut admit = Vec::new();
    for line in csv.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() < 7 {
            continue;
        }
        let ea = cols[5] == "1";
        let la = cols[6] == "1";
        admit.push(if want_lazy { la } else { ea });
    }

    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut gid = 0usize;
    let mut adm_idx = 0usize;

    for w_idx in 0..12 {
        let name = format!("w{w_idx:02}");
        let path = windows_dir.join(format!("{name}.bin"));
        let data = std::fs::read(&path).unwrap();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let take = admit.get(gid).copied().unwrap_or(false);
                    if take {
                        if adm_idx.is_multiple_of(stride) {
                            let mut r = Runs::default();
                            let n = front(&b, &mut r, k).unwrap();
                            blocks.push(FastBlock {
                                id: gid,
                                n,
                                p: b.orig_ptr,
                                runs: r,
                            });
                        }
                        adm_idx += 1;
                    }
                    gid += 1;
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((e, _)) => panic!("{name} at bit {bit}: {e}"),
            }
        }
    }
    blocks
}

#[inline(never)]
fn measure_shipped_eager(blocks: &[FastBlock], reps: usize) -> (usize, usize, u64) {
    let k = Kernels::detect();
    let mut cells = Cells::default();
    let mut out = Vec::with_capacity(900_000 + 64);
    let mut checksum = 0u64;
    for _ in 0..reps {
        for b in blocks {
            assert!(cells.invert_runs(&b.runs, b.n, b.p, &mut out, k));
            checksum = checksum.wrapping_add(out[0] as u64 + out[b.n - 1] as u64 + b.id as u64);
        }
    }
    let c = cells.counts();
    (c.admitted, c.cells, black_box(checksum))
}

#[inline(never)]
fn measure_shipped_lazy(blocks: &[FastBlock], reps: usize) -> (usize, usize, u64) {
    let k = Kernels::detect();
    let mut cells = LazyCells::default();
    let mut out = Vec::with_capacity(900_000 + 64);
    let mut checksum = 0u64;
    for _ in 0..reps {
        for b in blocks {
            assert!(cells.invert_runs(&b.runs, b.n, b.p, &mut out, k));
            checksum = checksum.wrapping_add(out[0] as u64 + out[b.n - 1] as u64 + b.id as u64);
        }
    }
    let c = cells.counts();
    (c.admitted, c.cells, black_box(checksum))
}

struct FastRecsBlock {
    id: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
}

fn load_admitted_recs_only(
    windows_dir: &Path,
    csv_path: &Path,
    want_lazy: bool,
    stride: usize,
) -> Vec<FastRecsBlock> {
    let csv = std::fs::read_to_string(csv_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", csv_path.display()));
    let mut admit = Vec::new();
    for line in csv.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() < 7 {
            continue;
        }
        admit.push(if want_lazy {
            cols[6] == "1"
        } else {
            cols[5] == "1"
        });
    }
    let mut blocks = Vec::new();
    let mut gid = 0usize;
    let mut adm_idx = 0usize;
    for w_idx in 0..12 {
        let name = format!("w{w_idx:02}");
        let path = windows_dir.join(format!("{name}.bin"));
        let data = std::fs::read(&path).unwrap();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    if admit.get(gid).copied().unwrap_or(false) {
                        if adm_idx.is_multiple_of(stride) {
                            let (recs, n) = decode_mtf_runs(&b.seq_to_unseq, &b.syms, b.eob);
                            blocks.push(FastRecsBlock {
                                id: gid,
                                n,
                                p: b.orig_ptr,
                                recs,
                            });
                        }
                        adm_idx += 1;
                    }
                    gid += 1;
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((e, _)) => panic!("{name} at bit {bit}: {e}"),
            }
        }
    }
    blocks
}

#[inline(never)]
fn measure_proto_eager(blocks: &[FastRecsBlock], arm: EagerArm, reps: usize) -> (usize, u64) {
    let mut k = ProtoKernel::default();
    let mut out = Vec::with_capacity(900_000 + 64);
    let mut tot_cells = 0usize;
    let mut checksum = 0u64;
    for _ in 0..reps {
        for b in blocks {
            tot_cells += k.run_eager(arm, &b.recs, b.n, b.p, &mut out);
            checksum = checksum.wrapping_add(out[0] as u64 + out[b.n - 1] as u64 + b.id as u64);
        }
    }
    (tot_cells, black_box(checksum))
}

#[inline(never)]
fn measure_proto_lazy(blocks: &[FastRecsBlock], arm: LazyArm, reps: usize) -> (usize, u64) {
    let mut k = ProtoKernel::default();
    let mut out = Vec::with_capacity(900_000 + 64);
    let mut tot_cells = 0usize;
    let mut checksum = 0u64;
    for _ in 0..reps {
        for b in blocks {
            tot_cells += k.run_lazy(arm, &b.recs, b.n, b.p, &mut out);
            checksum = checksum.wrapping_add(out[0] as u64 + out[b.n - 1] as u64 + b.id as u64);
        }
    }
    (tot_cells, black_box(checksum))
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let m = vals.len();
    if m % 2 == 1 {
        vals[m / 2]
    } else {
        0.5 * (vals[m / 2 - 1] + vals[m / 2])
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <census|shipped-eager|shipped-lazy|proto-verify|proto-bench|proto-cg> <windows_dir> ...", args[0]);
        std::process::exit(2);
    }
    let mode = &args[1];
    let windows_dir = PathBuf::from(&args[2]);

    match mode.as_str() {
        "census" => {
            let blocks = load_wikidata_blocks(&windows_dir);
            eprintln!(
                "Loaded {} Wikidata blocks (large>=64K: {}, eager admitted: {}, lazy admitted: {})",
                blocks.len(),
                blocks.iter().filter(|b| b.n >= 65536).count(),
                blocks.iter().filter(|b| b.eager_admitted).count(),
                blocks.iter().filter(|b| b.lazy_admitted).count()
            );
            let csv_path = args.get(3).map(PathBuf::from);
            let t0 = Instant::now();
            let results: Vec<BlockCensus> = blocks.iter().map(run_block_census).collect();
            eprintln!(
                "Census complete on {} blocks in {:.2}s",
                results.len(),
                t0.elapsed().as_secs_f64()
            );

            let eager_ref: Vec<&BlockCensus> =
                results.iter().filter(|r| r.eager_admitted).collect();
            let lazy_ref: Vec<&BlockCensus> = results.iter().filter(|r| r.lazy_admitted).collect();
            let large_ref: Vec<&BlockCensus> = results.iter().filter(|r| r.n >= 65536).collect();
            let all_ref: Vec<&BlockCensus> = results.iter().collect();
            summarize("EAGER-ADMITTED (196)", &eager_ref);
            summarize("LAZY-ADMITTED (228)", &lazy_ref);
            summarize("LARGE WIKIDATA (233, n>=65536)", &large_ref);
            summarize("ALL WINDOW BLOCKS (431)", &all_ref);

            for r in &results {
                if r.n == 899_931 && r.steps == 92_570 {
                    println!(
                        "FROZEN MATCH: id={} {}#{} n={} letters={} steps={}",
                        r.id, r.window, r.window_block, r.n, r.letters, r.steps
                    );
                }
            }

            if let Some(p) = csv_path {
                if let Some(par) = p.parent() {
                    std::fs::create_dir_all(par).unwrap();
                }
                let mut w = BufWriter::new(File::create(&p).unwrap());
                writeln!(
                    w,
                    "id,window,window_block,n,letters,eager_admitted,lazy_admitted,steps,t_wins,b_wins,eq_cuts,short_cuts,long_cuts,phases_ge2,phases_t_ge2,phases_b_ge2,phase_splices_saved,phase_t_splices_saved,phase_b_splices_saved,phase_splices_ge8,phase_max_len,streak_splices_saved,eq_loser_canon_saved_ge2,eq_loser_canon_saved_ge8,eq_loser_canon_inline_saved_ge2,eq_loser_canon_inline_saved_ge8,eq_loser_canon_long_saved_ge2,eq_loser_phys_saved_ge2,eq_loser_phys_inline_saved_ge2,fresh_words,fresh_long,per_phase_words,per_phase_long,global_canon_words,global_canon_long,phase_long_rules_total,phase_long_groups_ge2,phase_long_u_saved,phases_ge3,phases_ge3_nondec,phases_ge3_noninc,phases_ge3_const,phases_ge3_unimodal"
                )
                .unwrap();
                for r in &results {
                    writeln!(
                        w,
                        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                        r.id, r.window, r.window_block, r.n, r.letters,
                        u8::from(r.eager_admitted), u8::from(r.lazy_admitted),
                        r.steps, r.t_wins, r.b_wins, r.eq_cuts, r.short_cuts, r.long_cuts,
                        r.phases_ge2, r.phases_t_ge2, r.phases_b_ge2,
                        r.phase_splices_saved, r.phase_t_splices_saved, r.phase_b_splices_saved,
                        r.phase_splices_ge8, r.phase_max_len, r.streak_splices_saved,
                        r.eq_loser_canon_saved_ge2, r.eq_loser_canon_saved_ge8,
                        r.eq_loser_canon_inline_saved_ge2, r.eq_loser_canon_inline_saved_ge8,
                        r.eq_loser_canon_long_saved_ge2,
                        r.eq_loser_phys_saved_ge2, r.eq_loser_phys_inline_saved_ge2,
                        r.fresh_words, r.fresh_long, r.per_phase_words, r.per_phase_long,
                        r.global_canon_words, r.global_canon_long,
                        r.phase_long_rules_total, r.phase_long_groups_ge2, r.phase_long_u_saved,
                        r.phases_ge3, r.phases_ge3_nondec, r.phases_ge3_noninc, r.phases_ge3_const, r.phases_ge3_unimodal
                    )
                    .unwrap();
                }
            }
        }
        "shipped-eager" => {
            let csv_path = PathBuf::from(&args[3]);
            let stride: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
            let blocks = load_admitted_runs_only(&windows_dir, &csv_path, false, stride);
            let t0 = Instant::now();
            let (admitted, cells, checksum) = measure_shipped_eager(&blocks, reps);
            eprintln!(
                "shipped-eager stride={stride} blocks={} reps={reps}: admitted={admitted} cells={cells} elapsed={:.3}s checksum={checksum}",
                blocks.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        "shipped-lazy" => {
            let csv_path = PathBuf::from(&args[3]);
            let stride: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
            let blocks = load_admitted_runs_only(&windows_dir, &csv_path, true, stride);
            let t0 = Instant::now();
            let (admitted, cells, checksum) = measure_shipped_lazy(&blocks, reps);
            eprintln!(
                "shipped-lazy stride={stride} blocks={} reps={reps}: admitted={admitted} cells={cells} elapsed={:.3}s checksum={checksum}",
                blocks.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        "proto-verify" => {
            let blocks = load_wikidata_blocks(&windows_dir);
            let k = Kernels::detect();
            let mut shipped_e = Cells::default();
            let mut shipped_l = LazyCells::default();
            let mut proto_k = ProtoKernel::default();
            let mut ref_out = Vec::new();
            let mut got_out = Vec::new();
            let mut e_checked = 0usize;
            let mut l_checked = 0usize;
            for b in &blocks {
                if b.eager_admitted {
                    ref_out.clear();
                    assert!(shipped_e.invert_runs(&b.runs, b.n, b.p, &mut ref_out, k));
                    for arm in [
                        EagerArm::E0Control,
                        EagerArm::E1PhaseOuter,
                        EagerArm::E2PhaseWinner,
                        EagerArm::E3PhaseEqInline,
                        EagerArm::E4OuterEqInline,
                    ] {
                        got_out.clear();
                        let cells = proto_k.run_eager(arm, &b.recs, b.n, b.p, &mut got_out);
                        assert_eq!(
                            cells, b.eager_cells,
                            "step mismatch {arm:?} on blk {}",
                            b.id
                        );
                        assert_eq!(got_out, ref_out, "BYTE MISMATCH {arm:?} on blk {}", b.id);
                    }
                    e_checked += 1;
                }
                if b.lazy_admitted {
                    ref_out.clear();
                    assert!(shipped_l.invert_runs(&b.runs, b.n, b.p, &mut ref_out, k));
                    for arm in [
                        LazyArm::L0Control,
                        LazyArm::L1OuterOnly,
                        LazyArm::L2PhaseWinner,
                        LazyArm::L3PhaseOuter,
                    ] {
                        got_out.clear();
                        let cells = proto_k.run_lazy(arm, &b.recs, b.n, b.p, &mut got_out);
                        assert_eq!(cells, b.lazy_cells, "step mismatch {arm:?} on blk {}", b.id);
                        assert_eq!(got_out, ref_out, "BYTE MISMATCH {arm:?} on blk {}", b.id);
                    }
                    l_checked += 1;
                }
            }
            println!("PROTO-VERIFY PASS: {e_checked}/196 eager blocks (E0..E4) and {l_checked}/228 lazy blocks (L0..L3) 100% byte-exact and step-exact!");
        }
        "proto-bench" => {
            let csv_path = PathBuf::from(&args[3]);
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(9);
            let e_blocks = load_admitted_recs_only(&windows_dir, &csv_path, false, 1);
            let l_blocks = load_admitted_recs_only(&windows_dir, &csv_path, true, 1);
            let mut pk = ProtoKernel::default();
            let mut out = Vec::with_capacity(900_000 + 64);

            let e_arms = [
                ("E0_control", EagerArm::E0Control),
                ("E1_phase_outer", EagerArm::E1PhaseOuter),
                ("E2_phase_winner", EagerArm::E2PhaseWinner),
                ("E3_phase_eq_inline", EagerArm::E3PhaseEqInline),
                ("E4_outer_eq_inline", EagerArm::E4OuterEqInline),
            ];
            let mut e_full: Vec<Vec<f64>> = vec![Vec::new(); e_arms.len()];
            let mut e_ind: Vec<Vec<f64>> = vec![Vec::new(); e_arms.len()];
            for (_, arm) in &e_arms {
                for b in &e_blocks {
                    pk.run_eager(*arm, &b.recs, b.n, b.p, &mut out);
                }
            }
            for r in 0..rounds {
                for idx in 0..e_arms.len() {
                    let ai = (idx + r) % e_arms.len();
                    let arm = e_arms[ai].1;
                    let t0 = Instant::now();
                    let mut sum = 0u64;
                    for b in &e_blocks {
                        pk.run_eager(arm, &b.recs, b.n, b.p, &mut out);
                        sum = sum.wrapping_add(out[0] as u64);
                    }
                    black_box(sum);
                    e_full[ai].push(t0.elapsed().as_secs_f64() * 1000.0);

                    let t1 = Instant::now();
                    let mut cs = 0usize;
                    for b in &e_blocks {
                        cs += pk.run_eager_induce_only(arm, &b.recs, b.n, b.p, &mut out).2;
                    }
                    black_box(cs);
                    e_ind[ai].push(t1.elapsed().as_secs_f64() * 1000.0);
                }
            }
            println!("\n=== VM INDICATIVE PAIRED BENCH: EAGER (196 blocks, {rounds} interleaved rounds) ===");
            let base_full = median(&mut e_full[0].clone());
            let base_ind = median(&mut e_ind[0].clone());
            for (i, (name, _)) in e_arms.iter().enumerate() {
                let mut vf = e_full[i].clone();
                let mut vi = e_ind[i].clone();
                let mf = median(&mut vf);
                let mi = median(&mut vi);
                println!(
                    "  {name:20}: full={mf:7.2} ms [{:.1}..{:.1}] ({:.4}x) | slots+induce={mi:7.2} ms [{:.1}..{:.1}] ({:.4}x)",
                    vf[0], vf[vf.len() - 1], mf / base_full,
                    vi[0], vi[vi.len() - 1], mi / base_ind
                );
            }

            let l_arms = [
                ("L0_control", LazyArm::L0Control),
                ("L1_outer_only", LazyArm::L1OuterOnly),
                ("L2_phase_winner", LazyArm::L2PhaseWinner),
                ("L3_phase_outer", LazyArm::L3PhaseOuter),
            ];
            let mut l_full: Vec<Vec<f64>> = vec![Vec::new(); l_arms.len()];
            for (_, arm) in &l_arms {
                for b in &l_blocks {
                    pk.run_lazy(*arm, &b.recs, b.n, b.p, &mut out);
                }
            }
            for r in 0..rounds {
                for idx in 0..l_arms.len() {
                    let ai = (idx + r) % l_arms.len();
                    let arm = l_arms[ai].1;
                    let t0 = Instant::now();
                    let mut sum = 0u64;
                    for b in &l_blocks {
                        pk.run_lazy(arm, &b.recs, b.n, b.p, &mut out);
                        sum = sum.wrapping_add(out[0] as u64);
                    }
                    black_box(sum);
                    l_full[ai].push(t0.elapsed().as_secs_f64() * 1000.0);
                }
            }
            println!("\n=== VM INDICATIVE PAIRED BENCH: LAZY (228 blocks, {rounds} interleaved rounds) ===");
            let lbase = median(&mut l_full[0].clone());
            for (i, (name, _)) in l_arms.iter().enumerate() {
                let mut vf = l_full[i].clone();
                let mf = median(&mut vf);
                println!(
                    "  {name:20}: full={mf:7.2} ms [{:.1}..{:.1}] ({:.4}x)",
                    vf[0],
                    vf[vf.len() - 1],
                    mf / lbase
                );
            }
        }
        "proto-cg" => {
            let csv_path = PathBuf::from(&args[3]);
            let arm_str = args[4].as_str();
            let stride: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(4);
            match arm_str {
                "e0" | "e1" | "e2" | "e3" | "e4" => {
                    let blocks = load_admitted_recs_only(&windows_dir, &csv_path, false, stride);
                    let arm = match arm_str {
                        "e0" => EagerArm::E0Control,
                        "e1" => EagerArm::E1PhaseOuter,
                        "e2" => EagerArm::E2PhaseWinner,
                        "e3" => EagerArm::E3PhaseEqInline,
                        "e4" => EagerArm::E4OuterEqInline,
                        _ => unreachable!(),
                    };
                    let (cells, ck) = measure_proto_eager(&blocks, arm, 1);
                    eprintln!(
                        "proto-cg {arm_str}: blocks={} cells={cells} ck={ck}",
                        blocks.len()
                    );
                }
                "l0" | "l1" | "l2" | "l3" => {
                    let blocks = load_admitted_recs_only(&windows_dir, &csv_path, true, stride);
                    let arm = match arm_str {
                        "l0" => LazyArm::L0Control,
                        "l1" => LazyArm::L1OuterOnly,
                        "l2" => LazyArm::L2PhaseWinner,
                        "l3" => LazyArm::L3PhaseOuter,
                        _ => unreachable!(),
                    };
                    let (cells, ck) = measure_proto_lazy(&blocks, arm, 1);
                    eprintln!(
                        "proto-cg {arm_str}: blocks={} cells={cells} ck={ck}",
                        blocks.len()
                    );
                }
                _ => panic!("unknown arm {arm_str}"),
            }
        }
        other => {
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
}
