//! Exact constructor work-avoided census on real Wikidata blocks.
//!
//! Runs the exact right-end Cells induction step sequence (identical to `induce_cells` /
//! `induce_lazy`) and tracks actual constructor work avoided (arena writes, arena loads,
//! arena bytes, writer arena reads, step-before `8..=16` reuse, and canonical operand
//! recovery for long rules) rather than merely duplicate rule IDs.

use std::collections::HashMap;

const SMALL: usize = 16;

#[derive(Clone, Debug, Default)]
pub struct BlockCensus {
    pub block_idx: usize,
    pub n: usize,
    pub recs: usize,
    pub letters: usize,
    pub eager_admitted: bool,
    pub lazy_admitted: bool,

    pub cuts_total: u64,
    pub cuts_le7: u64,
    pub cuts_8_16: u64,
    pub cuts_gt16_unmarked: u64,
    pub cuts_marked: u64,

    // Operand-class breakdown for `cuts_8_16`
    pub c8_16_both_le7: u64,
    pub c8_16_one_le7: u64,
    pub c8_16_both_arena: u64,

    // Arena construction work
    pub base_arena_writes: u64,
    pub base_arena_loads: u64,
    pub base_arena_bytes: u64,

    pub phys_prev_short_hits: u64,
    pub phys_prev_short_bytes: u64,

    pub w7_arena_writes: u64,
    pub w7_arena_loads: u64,
    pub w7_arena_bytes: u64,

    pub w7_prev_8_16_hits: u64,
    pub w7_prev_8_16_loads_saved: u64,
    pub w7_prev_8_16_bytes_saved: u64,

    pub oracle_canon_short_writes: u64,
    pub oracle_canon_short_bytes: u64,
    pub oracle_canon_8_16_writes: u64,
    pub oracle_canon_8_16_bytes: u64,

    // Writer (`owned_scan`) short-child arena reads
    pub writer_short_children_total: u64,
    pub writer_short_children_le7: u64,
    pub writer_short_children_8_16: u64,
    pub writer_short_children_marked1: u64,

    // Long-rule (>16 B unmarked) canonical-operand duplicate recovery
    pub long_unmarked_total: u64,
    pub long_dup_oracle_full: u64,
    pub long_dup_keyed_phys_short: u64,
    pub long_dup_keyed_w7_short: u64,
    pub long_dup_keyed_w7_prev_short: u64,
    pub long_dup_keyed_all16_short: u64,

    // Full-period flag
    pub full_period: bool,
}

impl BlockCensus {
    pub fn add_assign(&mut self, o: &BlockCensus) {
        self.n += o.n;
        self.recs += o.recs;
        self.letters += o.letters;
        self.cuts_total += o.cuts_total;
        self.cuts_le7 += o.cuts_le7;
        self.cuts_8_16 += o.cuts_8_16;
        self.cuts_gt16_unmarked += o.cuts_gt16_unmarked;
        self.cuts_marked += o.cuts_marked;
        self.c8_16_both_le7 += o.c8_16_both_le7;
        self.c8_16_one_le7 += o.c8_16_one_le7;
        self.c8_16_both_arena += o.c8_16_both_arena;
        self.base_arena_writes += o.base_arena_writes;
        self.base_arena_loads += o.base_arena_loads;
        self.base_arena_bytes += o.base_arena_bytes;
        self.phys_prev_short_hits += o.phys_prev_short_hits;
        self.phys_prev_short_bytes += o.phys_prev_short_bytes;
        self.w7_arena_writes += o.w7_arena_writes;
        self.w7_arena_loads += o.w7_arena_loads;
        self.w7_arena_bytes += o.w7_arena_bytes;
        self.w7_prev_8_16_hits += o.w7_prev_8_16_hits;
        self.w7_prev_8_16_loads_saved += o.w7_prev_8_16_loads_saved;
        self.w7_prev_8_16_bytes_saved += o.w7_prev_8_16_bytes_saved;
        self.oracle_canon_short_writes += o.oracle_canon_short_writes;
        self.oracle_canon_short_bytes += o.oracle_canon_short_bytes;
        self.oracle_canon_8_16_writes += o.oracle_canon_8_16_writes;
        self.oracle_canon_8_16_bytes += o.oracle_canon_8_16_bytes;
        self.writer_short_children_total += o.writer_short_children_total;
        self.writer_short_children_le7 += o.writer_short_children_le7;
        self.writer_short_children_8_16 += o.writer_short_children_8_16;
        self.writer_short_children_marked1 += o.writer_short_children_marked1;
        self.long_unmarked_total += o.long_unmarked_total;
        self.long_dup_oracle_full += o.long_dup_oracle_full;
        self.long_dup_keyed_phys_short += o.long_dup_keyed_phys_short;
        self.long_dup_keyed_w7_short += o.long_dup_keyed_w7_short;
        self.long_dup_keyed_w7_prev_short += o.long_dup_keyed_w7_prev_short;
        self.long_dup_keyed_all16_short += o.long_dup_keyed_all16_short;
    }
}

const MARK_BIT: u32 = 1 << 31;

/// Exact right-end Cells census on one block `(recs, n, p)` using linked slots (O(cuts) time!).
pub fn run_block_census(block_idx: usize, recs: &[u16], n: usize, p: u32) -> BlockCensus {
    // Pass 1: count letters and locate primary row p
    let mut cnt = [0u32; 257];
    let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
    let (mut at, mut at_start) = (0usize, 0u32);
    for (i, &rec) in recs.iter().enumerate() {
        let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
        if c != prev {
            cnt[c + 1] += 1;
            start = row;
        }
        prev = c;
        if p.wrapping_sub(row) < len {
            (at, at_start) = (i, start);
        }
        row += len;
    }
    assert_eq!(row as usize, n);
    let cz = (recs[at] >> 8) as usize;
    let (mut ia, mut ib) = (at, at + 1);
    while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
        ia -= 1;
    }
    while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
        ib += 1;
    }
    let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
    let off = p - at_start;
    cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
    let letters: usize = cnt.iter().map(|&v| v as usize).sum();

    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }

    // Build initial slots (0..letters):
    // top order is 0, 1, ..., letters-1 (last = letters-1)
    // bot order is sorted stably by byte; we store `bot_slot_of_rank[rank] = top_idx`
    // Actually, replicate `induce_cells`'s exact linked-slot structure cleanly!
    // Each letter index `id` has a top slot `ts` and bottom slot `bs`.
    // In `induce_cells`, top slots hold `(prev_top, width, word_fields, bs)`,
    // bottom slots hold `(prev_bot, ts)`.
    let mut top_prev = vec![0u32; letters];
    let mut top_other = vec![0u32; letters];
    let mut top_width = vec![0u32; letters];
    let mut top_len = vec![0u32; letters];
    let mut top_phys = vec![0u64; letters];
    let mut top_w7 = vec![0u64; letters];
    let mut top_w7p = vec![0u64; letters];
    let mut top_canon = vec![0u64; letters];
    let mut top_lp = vec![0u64; letters];
    let mut top_lw7 = vec![0u64; letters];
    let mut top_lw7p = vec![0u64; letters];
    let mut top_la16 = vec![0u64; letters];

    let mut bot_prev = vec![0u32; letters];
    let mut bot_top = vec![0u32; letters];

    let mut t = 0usize;
    let mut push_letter = |lam: u32, c: usize, marked: bool| {
        let k = cnt[c] as usize;
        cnt[c] += 1;
        top_prev[t] = if t > 0 { (t - 1) as u32 } else { 0 };
        top_other[t] = k as u32;
        top_width[t] = lam;
        top_len[t] = 1 | if marked { MARK_BIT } else { 0 };
        let base_id = if marked { (1u64 << 62) | c as u64 } else { c as u64 };
        let w7_init = if marked { base_id } else { (0x88u64 << 56) | c as u64 };
        top_phys[t] = base_id;
        top_w7[t] = w7_init;
        top_w7p[t] = w7_init;
        top_canon[t] = base_id;
        top_lp[t] = base_id;
        top_lw7[t] = w7_init;
        top_lw7p[t] = w7_init;
        top_la16[t] = base_id;

        bot_prev[k] = if k > 0 { (k - 1) as u32 } else { 0 };
        bot_top[k] = t as u32;
        t += 1;
    };

    let nrec = recs.len();
    let mut i = 0;
    while i < nrec {
        if i == ia {
            if off > 0 {
                push_letter(off, cz, false);
            }
            push_letter(1, cz, true);
            if total - off > 1 {
                push_letter(total - off - 1, cz, false);
            }
            i = ib;
            continue;
        }
        let rec = recs[i];
        let c = (rec >> 8) as usize;
        let mut lam = (rec & 0xFF) as u32;
        i += 1;
        while i < nrec && (recs[i] >> 8) as usize == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        push_letter(lam, c, false);
    }
    assert_eq!(t, letters);

    let mut out = BlockCensus {
        block_idx,
        n,
        recs: recs.len(),
        letters,
        ..Default::default()
    };

    let mut next_phys_id: u64 = 256;
    let mut next_w7_arena_id: u64 = 256;
    let mut next_w7p_arena_id: u64 = 256;
    let mut next_canon_id: u64 = 256;
    let mut next_lp_id: u64 = 1 << 40;
    let mut next_lw7_id: u64 = 1 << 40;
    let mut next_lw7p_id: u64 = 1 << 40;
    let mut next_la16_id: u64 = 1 << 40;

    // Canonical interners (exact by Lyndon split uniqueness of right-end induction)
    let mut canon_short_map: HashMap<(u64, u64), u64> = HashMap::new();
    let mut canon_long_map: HashMap<(u64, u64), u64> = HashMap::new();
    let mut long_phys_map: HashMap<(u64, u64), u64> = HashMap::new();
    let mut long_w7_map: HashMap<(u64, u64), u64> = HashMap::new();
    let mut long_w7p_map: HashMap<(u64, u64), u64> = HashMap::new();
    let mut long_all16_map: HashMap<(u64, u64), u64> = HashMap::new();

    // Step-before registers
    let mut prev_phys_pair: (u64, u64) = (u64::MAX, u64::MAX);
    let mut prev_w7p_pair: (u64, u64) = (u64::MAX, u64::MAX);
    let mut prev_w7p_id: u64 = 0;

    // Track rules for exact `write_owned` writer child census:
    // each rule stores (a_len_with_mark, b_len_with_mark, a_rule_idx_or_none, b_rule_idx_or_none)
    let mut rules_meta: Vec<(u32, u32, Option<usize>, Option<usize>)> = Vec::new();
    // Map physical rule ID -> rule index
    let mut phys_to_rule_idx: HashMap<u64, usize> = HashMap::new();

    let mut sa = letters - 1;
    let mut sb = letters - 1;

    let root_rule_idx: Option<usize>;
    let root_len_with_mark: u32;

    'fresh: loop {
        let mut na = top_prev[sa] as usize;
        let mut ra = top_width[sa];
        let mut alen = top_len[sa];
        let mut aphys = top_phys[sa];
        let mut aw7 = top_w7[sa];
        let mut aw7p = top_w7p[sa];
        let mut acanon = top_canon[sa];
        let mut alp = top_lp[sa];
        let mut alw7 = top_lw7[sa];
        let mut alw7p = top_lw7p[sa];
        let mut ala16 = top_la16[sa];
        let mut bs = top_other[sa] as usize;

        let mut nb = bot_prev[sb] as usize;
        let mut ts = bot_top[sb] as usize;
        let mut rb = top_width[ts];
        let mut blen = top_len[ts];
        let mut bphys = top_phys[ts];
        let mut bw7 = top_w7[ts];
        let mut bw7p = top_w7p[ts];
        let mut bcanon = top_canon[ts];
        let mut blp = top_lp[ts];
        let mut blw7 = top_lw7[ts];
        let mut blw7p = top_lw7p[ts];
        let mut bla16 = top_la16[ts];

        let mut fa = sa;
        let mut fb = sb;

        if bs == sb {
            if alen & MARK_BIT != 0 {
                root_rule_idx = phys_to_rule_idx.get(&aphys).copied();
                root_len_with_mark = alen;
                break 'fresh;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            out.cuts_total += 1;
            let marked = (alen | blen) & MARK_BIT != 0;
            let la = (alen & !MARK_BIT) as usize;
            let lb = (blen & !MARK_BIT) as usize;
            let len = la + lb;
            let clen = (len as u32) | if marked { MARK_BIT } else { 0 };

            let cphys = next_phys_id;
            next_phys_id += 1;

            let (cw7, cw7p, ccanon, clp, clw7, clw7p, cla16);

            if !marked && len <= SMALL {
                // Shipped baseline always writes arena word with 2 copy16 loads + 1 arena write
                out.base_arena_writes += 1;
                out.base_arena_loads += 2;
                out.base_arena_bytes += len as u64;

                if (aphys, bphys) == prev_phys_pair {
                    out.phys_prev_short_hits += 1;
                    out.phys_prev_short_bytes += len as u64;
                }
                prev_phys_pair = (aphys, bphys);

                // Oracle canonical short word
                let is_new_canon = !canon_short_map.contains_key(&(acanon, bcanon));
                ccanon = *canon_short_map.entry((acanon, bcanon)).or_insert_with(|| {
                    let id = next_canon_id;
                    next_canon_id += 1;
                    id
                });
                if is_new_canon {
                    out.oracle_canon_short_writes += 1;
                    out.oracle_canon_short_bytes += len as u64;
                    if len > 7 {
                        out.oracle_canon_8_16_writes += 1;
                        out.oracle_canon_8_16_bytes += len as u64;
                    }
                }

                if len <= 7 {
                    out.cuts_le7 += 1;
                    // Exact immediate packed bytes in u64!
                    let sh_b_hi = bw7 & (0x7Fu64 << 56);
                    let imm = (aw7 + sh_b_hi) | bw7.wrapping_shl((aw7 >> 56) as u32);
                    cw7 = imm;
                    cw7p = imm;
                } else {
                    out.cuts_8_16 += 1;
                    let a_imm = (aw7 as i64) < 0;
                    let b_imm = (bw7 as i64) < 0;
                    let loads_this: u64 = match (a_imm, b_imm) {
                        (true, true) => {
                            out.c8_16_both_le7 += 1;
                            0
                        }
                        (true, false) | (false, true) => {
                            out.c8_16_one_le7 += 1;
                            1
                        }
                        (false, false) => {
                            out.c8_16_both_arena += 1;
                            2
                        }
                    };
                    out.w7_arena_writes += 1;
                    out.w7_arena_loads += loads_this;
                    out.w7_arena_bytes += len as u64;

                    let id_w7 = next_w7_arena_id;
                    next_w7_arena_id += 1;
                    cw7 = id_w7;

                    if (aw7p, bw7p) == prev_w7p_pair {
                        cw7p = prev_w7p_id;
                        out.w7_prev_8_16_hits += 1;
                        out.w7_prev_8_16_loads_saved += loads_this;
                        out.w7_prev_8_16_bytes_saved += len as u64;
                    } else {
                        let id_w7p = next_w7p_arena_id;
                        next_w7p_arena_id += 1;
                        cw7p = id_w7p;
                        prev_w7p_pair = (aw7p, bw7p);
                        prev_w7p_id = cw7p;
                    }
                }
                // For long-table short-key propagation:
                clp = cphys;
                clw7 = cw7;
                clw7p = cw7p;
                cla16 = ccanon;
            } else {
                // Rule (>16 B or MARK)
                let a_ridx = phys_to_rule_idx.get(&aphys).copied();
                let b_ridx = phys_to_rule_idx.get(&bphys).copied();
                let ridx = rules_meta.len();
                rules_meta.push((alen, blen, a_ridx, b_ridx));
                phys_to_rule_idx.insert(cphys, ridx);

                cw7 = cphys;
                cw7p = cphys;

                if marked {
                    out.cuts_marked += 1;
                    let mid = (1u64 << 62) | next_canon_id;
                    next_canon_id += 1;
                    ccanon = mid;
                    clp = mid;
                    clw7 = mid;
                    clw7p = mid;
                    cla16 = mid;
                } else {
                    out.cuts_gt16_unmarked += 1;
                    out.long_unmarked_total += 1;

                    // Full canonical oracle
                    if let Some(&existing) = canon_long_map.get(&(acanon, bcanon)) {
                        ccanon = existing;
                        out.long_dup_oracle_full += 1;
                    } else {
                        ccanon = next_canon_id;
                        next_canon_id += 1;
                        canon_long_map.insert((acanon, bcanon), ccanon);
                    }

                    // Keyed by shipped physical short handles (only 1-byte canonical)
                    if let Some(&existing) = long_phys_map.get(&(alp, blp)) {
                        clp = existing;
                        out.long_dup_keyed_phys_short += 1;
                    } else {
                        clp = next_lp_id;
                        next_lp_id += 1;
                        long_phys_map.insert((alp, blp), clp);
                    }

                    // Keyed by W7 short handles (<=7 B canonical, 8..=16 B physical)
                    if let Some(&existing) = long_w7_map.get(&(alw7, blw7)) {
                        clw7 = existing;
                        out.long_dup_keyed_w7_short += 1;
                    } else {
                        clw7 = next_lw7_id;
                        next_lw7_id += 1;
                        long_w7_map.insert((alw7, blw7), clw7);
                    }

                    // Keyed by W7 + step-before 8..=16 short handles
                    if let Some(&existing) = long_w7p_map.get(&(alw7p, blw7p)) {
                        clw7p = existing;
                        out.long_dup_keyed_w7_prev_short += 1;
                    } else {
                        clw7p = next_lw7p_id;
                        next_lw7p_id += 1;
                        long_w7p_map.insert((alw7p, blw7p), clw7p);
                    }

                    // Keyed by full canonical <=16 B short handles
                    if let Some(&existing) = long_all16_map.get(&(ala16, bla16)) {
                        cla16 = existing;
                        out.long_dup_keyed_all16_short += 1;
                    } else {
                        cla16 = next_la16_id;
                        next_la16_id += 1;
                        long_all16_map.insert((ala16, bla16), cla16);
                    }
                }
            }

            // Perform exact Cells slot update
            if ra == rb {
                top_width[ts] = ra;
                top_len[ts] = clen;
                top_phys[ts] = cphys;
                top_w7[ts] = cw7;
                top_w7p[ts] = cw7p;
                top_canon[ts] = ccanon;
                top_lp[ts] = clp;
                top_lw7[ts] = clw7;
                top_lw7p[ts] = clw7p;
                top_la16[ts] = cla16;
                top_other[ts] = bs as u32;
                bot_top[bs] = ts as u32;
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                top_width[ts] = rb;
                top_len[ts] = clen;
                top_phys[ts] = cphys;
                top_w7[ts] = cw7;
                top_w7p[ts] = cw7p;
                top_canon[ts] = ccanon;
                top_lp[ts] = clp;
                top_lw7[ts] = clw7;
                top_lw7p[ts] = clw7p;
                top_la16[ts] = cla16;
                top_other[ts] = bs as u32;
                bot_prev[fb] = bot_prev[bs];
                bot_prev[bs] = fb as u32;
                bot_top[bs] = ts as u32;
                bs = fb;
                ra -= rb;
                let s = nb;
                fb = s;
                nb = bot_prev[s] as usize;
                ts = bot_top[s] as usize;
                rb = top_width[ts];
                blen = top_len[ts];
                bphys = top_phys[ts];
                bw7 = top_w7[ts];
                bw7p = top_w7p[ts];
                bcanon = top_canon[ts];
                blp = top_lp[ts];
                blw7 = top_lw7[ts];
                blw7p = top_lw7p[ts];
                bla16 = top_la16[ts];
            } else {
                bot_top[bs] = ts as u32;
                top_prev[fa] = top_prev[ts];
                top_prev[ts] = fa as u32;
                top_width[ts] = ra;
                top_len[ts] = clen;
                top_phys[ts] = cphys;
                top_w7[ts] = cw7;
                top_w7p[ts] = cw7p;
                top_canon[ts] = ccanon;
                top_lp[ts] = clp;
                top_lw7[ts] = clw7;
                top_lw7p[ts] = clw7p;
                top_la16[ts] = cla16;
                top_other[ts] = bs as u32;
                ts = fa;
                rb -= ra;
                let s = na;
                fa = s;
                na = top_prev[s] as usize;
                ra = top_width[s];
                alen = top_len[s];
                aphys = top_phys[s];
                aw7 = top_w7[s];
                aw7p = top_w7p[s];
                acanon = top_canon[s];
                alp = top_lp[s];
                alw7 = top_lw7[s];
                alw7p = top_lw7p[s];
                ala16 = top_la16[s];
                bs = top_other[s] as usize;
            }
        }
    }

    let period = (root_len_with_mark & !MARK_BIT) as usize;
    let nr = rules_meta.len();
    out.full_period = period == n && nr > 0 && root_rule_idx == Some(nr - 1);

    // Admission checks (identical to shipped Cells and LazyCells)
    let eager_bud = crate::kernels::eager_budget(n);
    let lazy_bud = crate::kernels::lazy_budget(n);
    out.eager_admitted = recs.len() * 10 < n
        && recs.len() * 64 >= n
        && letters - 1 <= eager_bud
        && out.cuts_total as usize <= eager_bud;
    out.lazy_admitted = recs.len() * 20 < 3 * n
        && recs.len() * 64 >= n
        && letters - 1 <= lazy_bud
        && out.cuts_total as usize <= lazy_bud;

    // Count exact short-word children expanded by the writer (reachable rules in `owned_scan` / `write_cells`)
    if let Some(root_idx) = root_rule_idx {
        let mut reachable = vec![false; nr];
        reachable[root_idx] = true;
        for j in (0..nr).rev() {
            if !reachable[j] {
                continue;
            }
            let (al, bl, ar, br) = rules_meta[j];
            for (cl, cr) in [(al, ar), (bl, br)] {
                if let Some(child_idx) = cr {
                    reachable[child_idx] = true;
                } else {
                    out.writer_short_children_total += 1;
                    if cl & MARK_BIT != 0 {
                        out.writer_short_children_marked1 += 1;
                    } else if cl <= 7 {
                        out.writer_short_children_le7 += 1;
                    } else {
                        out.writer_short_children_8_16 += 1;
                    }
                }
            }
        }
    }

    out
}
