#![forbid(unsafe_code)]

#[allow(dead_code)]
#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
#[allow(dead_code)]
#[path = "../deferred-placement/fold.rs"]
mod fold;
#[allow(dead_code)]
#[path = "../island-loans-i9/lap.rs"]
mod lap;
#[allow(dead_code)]
#[path = "../island-loans-i9/tape.rs"]
mod tape;

extern crate simd_crc;

use cursor::Cursor;
use fold::Fold;
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    crc, Kernels,
};
use simd_crc::Span;
use std::time::Instant;

struct HeaderInfo {
    which: Vec<usize>,
    h: Vec<u32>,
}

fn parse_header_selectors(mut br: Bits, b: &Symbols) -> HeaderInfo {
    assert_eq!(br.bits(24), 0x314159);
    assert_eq!(br.bits(24), 0x265359);
    assert_eq!(br.bits(32), b.crc);
    assert!(!br.bit());
    assert_eq!(br.bits(24), b.orig_ptr);
    let flags = br.bits(16);
    let mut alphabet = 0;
    for _ in 0..flags.count_ones() {
        alphabet += br.bits(16).count_ones();
    }
    assert_eq!(alphabet + 1, u32::from(b.eob));
    let tables = br.bits(3) as usize;
    let n = br.bits(15) as usize;
    let mut front: Vec<_> = (0..tables).collect();
    let mut which = Vec::with_capacity(n);
    for _ in 0..n {
        let mut i = 0;
        while br.bit() {
            i += 1;
            assert!(i < tables);
        }
        front[..=i].rotate_right(1);
        which.push(front[0]);
    }
    let mut h = vec![0; tables];
    for weight in &mut h {
        let mut len = br.bits(5);
        for j in 0..alphabet + 2 {
            while br.bit() {
                if br.bit() {
                    len -= 1;
                } else {
                    len += 1;
                }
                assert!((1..=20).contains(&len));
            }
            if j < 2 {
                *weight += 1u32 << (20 - len);
            }
        }
    }
    assert!(!br.overran() && n >= b.syms.len().div_ceil(50));
    HeaderInfo { which, h }
}

/// P0: III's Priority-N policy (top `frac` by `3*h[i] + h[i-1] + h[i+1]`).
fn policy_priority_n(info: &HeaderInfo, budget: usize) -> Vec<bool> {
    let n = info.which.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        let score = 3 * info.h[info.which[i]]
            + info.h[info.which[i.saturating_sub(1)]]
            + info.h[info.which[(i + 1).min(n - 1)]];
        (std::cmp::Reverse(score), i)
    });
    let mut active = vec![false; n];
    for &i in &order[..budget.min(n)] {
        active[i] = true;
    }
    active
}

/// P1: Best single contiguous selector window of exact length `budget` maximizing total RUN weight.
fn policy_contiguous_window(info: &HeaderInfo, budget: usize) -> Vec<bool> {
    let n = info.which.len();
    let k = budget.min(n);
    let mut active = vec![false; n];
    if k == 0 {
        return active;
    }
    let mut cur: u64 = (0..k).map(|i| info.h[info.which[i]] as u64).sum();
    let mut best = cur;
    let mut best_start = 0usize;
    for s in 1..=(n - k) {
        cur = cur - (info.h[info.which[s - 1]] as u64) + (info.h[info.which[s + k - 1]] as u64);
        if cur > best {
            best = cur;
            best_start = s;
        }
    }
    for x in &mut active[best_start..best_start + k] {
        *x = true;
    }
    active
}

/// P2: Header-only switch-penalized DP maximizing `sum((h[i] - tau)*x_i) - switch_pen * switches`
/// with binary search on threshold `tau` to stay within exact `budget` selectors (and greedy
/// boundary-extension fill to hit exact `budget` without creating extra switches).
fn policy_switch_dp(info: &HeaderInfo, budget: usize, switch_pen: i64) -> Vec<bool> {
    let n = info.which.len();
    let k = budget.min(n);
    if k == 0 {
        return vec![false; n];
    }
    if k == n {
        return vec![true; n];
    }
    let solve = |tau: i64| -> (Vec<bool>, usize) {
        let mut dp0 = vec![0i64; n + 1];
        let mut dp1 = vec![i64::MIN / 4; n + 1];
        let mut from0 = vec![0u8; n];
        let mut from1 = vec![0u8; n];
        for i in 0..n {
            let w = (info.h[info.which[i]] as i64) - tau;
            let c00 = dp0[i];
            let c10 = dp1[i] - switch_pen;
            if c00 >= c10 {
                dp0[i + 1] = c00;
                from0[i] = 0;
            } else {
                dp0[i + 1] = c10;
                from0[i] = 1;
            }
            let c01 = dp0[i] - switch_pen + w;
            let c11 = dp1[i] + w;
            if c11 >= c01 {
                dp1[i + 1] = c11;
                from1[i] = 1;
            } else {
                dp1[i + 1] = c01;
                from1[i] = 0;
            }
        }
        let mut state = if dp1[n] >= dp0[n] { 1u8 } else { 0u8 };
        let mut act = vec![false; n];
        let mut cnt = 0usize;
        for i in (0..n).rev() {
            if state == 1 {
                act[i] = true;
                cnt += 1;
                state = from1[i];
            } else {
                state = from0[i];
            }
        }
        (act, cnt)
    };
    let mut lo = 0i64;
    let mut hi = 1i64 << 22;
    let mut best_act = vec![false; n];
    let mut best_cnt = 0usize;
    for _ in 0..24 {
        let mid = (lo + hi) / 2;
        let (act, cnt) = solve(mid);
        if cnt <= k {
            best_act = act;
            best_cnt = cnt;
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    // Fill remaining selectors up to exact `k` by extending existing active runs first (0 switches)
    while best_cnt < k {
        let mut best_idx = None;
        let mut best_score = -1i64;
        for i in 0..n {
            if best_act[i] {
                continue;
            }
            let adj = (i > 0 && best_act[i - 1]) || (i + 1 < n && best_act[i + 1]);
            let bonus = if adj { 1i64 << 24 } else { 0 };
            let sc = bonus + info.h[info.which[i]] as i64;
            if sc > best_score {
                best_score = sc;
                best_idx = Some(i);
            }
        }
        if let Some(i) = best_idx {
            best_act[i] = true;
            best_cnt += 1;
        } else {
            break;
        }
    }
    best_act
}

/// P3: Dominant-table selection (rank Huffman tables by RUN weight `h[t]`, buy whole table bands
/// in descending `h[t]` order until `budget` selectors are picked — exploits BWT letter locality).
fn policy_dominant_tables(info: &HeaderInfo, budget: usize) -> Vec<bool> {
    let n = info.which.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(info.h[info.which[i]]), i));
    let mut active = vec![false; n];
    for &i in &order[..budget.min(n)] {
        active[i] = true;
    }
    active
}

/// P3b: Header-only switch-penalized clustered selection:
/// Smooth selector weights with a wide Gaussian/boxcar kernel (radius `R`) to form long contiguous
/// selector runs while still favouring high-RUN regions, then select top `budget` selectors.
fn policy_clustered_window(info: &HeaderInfo, budget: usize, radius: usize) -> Vec<bool> {
    let n = info.which.len();
    let mut prefix = vec![0u64; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + info.h[info.which[i]] as u64;
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(n);
        let avg = ((prefix[hi] - prefix[lo]) * 1024) / ((hi - lo) as u64);
        (std::cmp::Reverse(avg), i)
    });
    let mut active = vec![false; n];
    for &i in &order[..budget.min(n)] {
        active[i] = true;
    }
    active
}

/// P4: Anti-RUN / Low-RUN ("inverse") selector selection (diagnostic control: what if we buy
/// the BOTTOM 50% by RUN weight, i.e., literal/non-run regions instead of run-heavy regions?).
fn policy_inverse_priority(info: &HeaderInfo, budget: usize) -> Vec<bool> {
    let n = info.which.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        let score = 3 * info.h[info.which[i]]
            + info.h[info.which[i.saturating_sub(1)]]
            + info.h[info.which[(i + 1).min(n - 1)]];
        (score, i)
    });
    let mut active = vec![false; n];
    for &i in &order[..budget.min(n)] {
        active[i] = true;
    }
    active
}

struct BlockSource {
    crc: u32,
    header: HeaderInfo,
    raw: Vec<u8>,
    edits: Vec<usize>,
    /// For each text position `t in 0..raw.len()`, `(row, selector_idx)` (text pos 0 has primary break).
    text_sel: Vec<(u32, u16)>,
}

fn expand_rle1(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        out.push(b);
        if i + 3 < raw.len() && raw[i + 1] == b && raw[i + 2] == b && raw[i + 3] == b {
            out.push(b);
            out.push(b);
            out.push(b);
            let cnt = raw[i + 4] as usize;
            out.resize(out.len() + cnt, b);
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

fn build_sources(data: &[u8]) -> Vec<BlockSource> {
    let mut sources = Vec::with_capacity(431);
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            let base = br.bit_pos();
            match read_item(&mut br, 9, syms).unwrap() {
                Item::Block(b) => {
                    let header = parse_header_selectors(Bits::at(data, base), &b);
                    let mut l = Vec::new();
                    let mut counts = [0u32; 256];
                    mibz2::mtf::mtf(&b, &mut l, &mut counts, Kernels::detect()).unwrap();
                    let n = l.len();
                    let mut sel_of_row = Vec::with_capacity(n);
                    let mut factor = 1usize;
                    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
                        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
                        sel_of_row.resize(sel_of_row.len() + width, (j / 50) as u16);
                        factor = if s < 2 { factor * 2 } else { 1 };
                    }
                    assert_eq!(sel_of_row.len(), n);
                    let mut head = 0u32;
                    for c in &mut counts {
                        let prev = *c;
                        *c = head;
                        head += prev;
                    }
                    let mut psi = vec![0u32; n];
                    for (i, &a) in l.iter().enumerate() {
                        let v = &mut counts[a as usize];
                        psi[*v as usize] = i as u32;
                        *v += 1;
                    }
                    let mut x = b.orig_ptr as usize;
                    let mut raw = Vec::with_capacity(n);
                    let mut text_sel = Vec::with_capacity(n);
                    for _ in 0..n {
                        text_sel.push((x as u32, sel_of_row[x]));
                        x = psi[x] as usize;
                        raw.push(l[x]);
                    }
                    assert_eq!(x, b.orig_ptr as usize);
                    let edits = Cursor::classify(&raw);
                    sources.push(BlockSource {
                        crc: b.crc,
                        header,
                        raw,
                        edits,
                        text_sel,
                    });
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(_) => break,
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    assert_eq!(sources.len(), 431);
    sources
}

struct PolicyEval {
    name: &'static str,
    early_bytes: usize,
    total_bytes: usize,
    early_pieces: usize,
    total_pieces: usize,
    short_lt128_pieces: usize,
    shipped_lookups: usize,
    row_adjacent_joins: usize,
    a1_ms: f64,
    a2_ms: f64,
    m1a_ms: f64,
    m1b_ms: f64,
    fold_log_ms: f64,
    fold_phys_ms: f64,
}

fn eval_policy(
    name: &'static str,
    sources: &[BlockSource],
    k: Kernels,
    min_span: usize,
    snap64: bool,
    make_active: impl Fn(&HeaderInfo) -> Vec<bool>,
) -> PolicyEval {
    let mut early_bytes = 0usize;
    let mut total_bytes = 0usize;
    let mut early_pieces = 0usize;
    let mut total_pieces = 0usize;
    let mut short_lt128_pieces = 0usize;
    let mut shipped_lookups = 0usize;
    let mut row_adjacent_joins = 0usize;

    // Build Row-ordered physical buffers for real silicon timing!
    struct BuiltBlock {
        crc: u32,
        len: usize,
        buf: Vec<u8>,
        spans: Vec<Span>,
        order: Vec<u16>,
    }
    let mut built = Vec::with_capacity(sources.len());

    for src in sources {
        let active = make_active(&src.header);
        let n = src.raw.len();
        let edits = &src.edits;
        let crossing = |pos: usize| {
            edits
                .get(edits.partition_point(|&c| c < pos))
                .copied()
                .filter(|&c| c - 4 < pos)
        };

        let mut entries: Vec<(std::ops::Range<usize>, Option<u32>)> = Vec::new();
        let (mut start, mut unpaid) = (0usize, 0usize);
        for stop in 1..=n {
            if stop < n && active[src.text_sel[stop].1 as usize] {
                continue;
            }
            if stop - start >= min_span {
                let lo = crossing(start).map_or(start, |c| c + 1);
                let mut hi = crossing(stop).map_or(stop, |c| c - 4);
                if snap64 && hi > lo {
                    // Trim piece end inward to a multiple of 64 bytes (for >= 128 B pieces)
                    let trimmed_len = (hi - lo) & !63;
                    if trimmed_len >= min_span {
                        let cand = lo + trimmed_len;
                        // Ensure snapped cut does not split an RLE1 5-byte edit
                        hi = crossing(cand).map_or(cand, |c| c - 4);
                    }
                }
                if hi >= lo + min_span {
                    if lo > unpaid {
                        entries.push((unpaid..lo, None));
                    }
                    entries.push((lo..hi, Some(src.text_sel[lo].0)));
                    unpaid = hi;
                }
            }
            start = stop;
        }
        if unpaid < n {
            entries.push((unpaid..n, None));
        }

        // Row storage order (same as priority.rs Storage::Row)
        let mut ids: Vec<usize> = (0..entries.len()).collect();
        assert!(ids.len() <= u16::MAX as usize);
        ids.sort_by_key(|&i| entries[i].1.unwrap_or(u32::MAX));
        let mut order = vec![0u16; ids.len()];
        let mut buf = Vec::with_capacity(n + 16);
        let mut spans = Vec::with_capacity(ids.len());
        for (phys, &log_i) in ids.iter().enumerate() {
            order[log_i] = phys as u16;
            let st = buf.len() as u32;
            let exp = expand_rle1(&src.raw[entries[log_i].0.clone()]);
            if entries[log_i].1.is_some() {
                early_bytes += exp.len();
                early_pieces += 1;
            }
            if exp.len() < 128 {
                short_lt128_pieces += 1;
            }
            shipped_lookups += simd_crc::shipped_table_lookups(exp.len());
            buf.extend_from_slice(&exp);
            spans.push(Span {
                start: st,
                len: exp.len() as u32,
            });
        }
        for w in order.windows(2) {
            if w[0] + 1 == w[1] {
                row_adjacent_joins += 1;
            }
        }
        let len = buf.len();
        total_bytes += len;
        total_pieces += spans.len();
        buf.resize(len + 16, 0);
        built.push(BuiltBlock {
            crc: src.crc,
            len,
            buf,
            spans,
            order,
        });
    }

    // Verify exactness on all 431 blocks + measure 5 interleaved rounds (1 warmup + 5 timed)
    let mut scratch = Vec::new();
    let rounds = 5usize;
    let mut t_a1 = Vec::with_capacity(rounds);
    let mut t_a2 = Vec::with_capacity(rounds);
    let mut t_m1a = Vec::with_capacity(rounds);
    let mut t_m1b = Vec::with_capacity(rounds);
    let mut t_flog = Vec::with_capacity(rounds);
    let mut t_fphys = Vec::with_capacity(rounds);

    for r in 0..=rounds {
        // A1
        let t0 = Instant::now();
        for b in &built {
            let mut st = !0u32;
            for &o in &b.order {
                let x = b.spans[o as usize];
                st = crc::update_with(st, &b.buf[x.start as usize..(x.start + x.len) as usize], k);
            }
            assert_eq!(!st, b.crc);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_a1.push(ms);
        }

        // A2
        let t0 = Instant::now();
        for b in &built {
            assert_eq!(
                simd_crc::verify_short16_barrett(&b.buf, b.len, &b.spans, &b.order, k),
                b.crc
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_a2.push(ms);
        }

        // M1a
        let t0 = Instant::now();
        for b in &built {
            assert_eq!(
                simd_crc::verify_m1a_logical(&b.buf, b.len, &b.spans, &b.order, k),
                b.crc
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_m1a.push(ms);
        }

        // M1b
        let t0 = Instant::now();
        for b in &built {
            assert_eq!(
                simd_crc::verify_m1b_physical(&b.buf, b.len, &b.spans, &b.order, false, &mut scratch, k),
                b.crc
            );
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_m1b.push(ms);
        }

        // Fold logical
        let t0 = Instant::now();
        let mut fold_sum_log = 0u64;
        for b in &built {
            let mut f = Fold::default();
            for &o in &b.order {
                let x = b.spans[o as usize];
                f.feed(&b.buf[x.start as usize..(x.start + x.len) as usize]);
            }
            fold_sum_log = fold_sum_log.wrapping_add(f.finish());
        }
        assert_eq!(fold_sum_log.wrapping_mul(4), 2207528678264994632);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_flog.push(ms);
        }

        // Fold physical
        let t0 = Instant::now();
        let mut fold_sum_phys = 0u64;
        for b in &built {
            let fv = simd_crc::verify_fold_physical_only(&b.buf, b.len, &b.spans, &b.order, &mut scratch);
            fold_sum_phys = fold_sum_phys.wrapping_add(fv);
        }
        assert_eq!(fold_sum_phys, fold_sum_log);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if r > 0 {
            t_fphys.push(ms);
        }
    }

    let med = |mut v: Vec<f64>| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };

    PolicyEval {
        name,
        early_bytes,
        total_bytes,
        early_pieces,
        total_pieces,
        short_lt128_pieces,
        shipped_lookups,
        row_adjacent_joins,
        a1_ms: med(t_a1),
        a2_ms: med(t_a2),
        m1a_ms: med(t_m1a),
        m1b_ms: med(t_m1b),
        fold_log_ms: med(t_flog),
        fold_phys_ms: med(t_fphys),
    }
}

fn print_piece_histogram(sources: &[BlockSource]) {
    let mut buckets_early = [0usize; 8];
    let mut bytes_early = [0usize; 8];
    let mut buckets_late = [0usize; 8];
    let mut bytes_late = [0usize; 8];
    let bucket_idx = |len: usize| -> usize {
        match len {
            0..=8 => 0,
            9..=16 => 1,
            17..=31 => 2,
            32..=63 => 3,
            64..=127 => 4,
            128..=255 => 5,
            256..=511 => 6,
            _ => 7,
        }
    };
    for src in sources {
        let active = policy_priority_n(&src.header, src.header.which.len() / 2);
        let n = src.raw.len();
        let edits = &src.edits;
        let crossing = |pos: usize| {
            edits
                .get(edits.partition_point(|&c| c < pos))
                .copied()
                .filter(|&c| c - 4 < pos)
        };
        let (mut start, mut unpaid) = (0usize, 0usize);
        let mut push_piece = |lo: usize, hi: usize, is_early: bool| {
            let exp_len = expand_rle1(&src.raw[lo..hi]).len();
            let bi = bucket_idx(exp_len);
            if is_early {
                buckets_early[bi] += 1;
                bytes_early[bi] += exp_len;
            } else {
                buckets_late[bi] += 1;
                bytes_late[bi] += exp_len;
            }
        };
        for stop in 1..=n {
            if stop < n && active[src.text_sel[stop].1 as usize] {
                continue;
            }
            if stop - start >= 32 {
                let lo = crossing(start).map_or(start, |c| c + 1);
                let hi = crossing(stop).map_or(stop, |c| c - 4);
                if hi >= lo + 32 {
                    if lo > unpaid {
                        push_piece(unpaid, lo, false);
                    }
                    push_piece(lo, hi, true);
                    unpaid = hi;
                }
            }
            start = stop;
        }
        if unpaid < n {
            push_piece(unpaid, n, false);
        }
    }
    let labels = [
        "1..8", "9..16", "17..31", "32..63", "64..127", "128..255", "256..511", "512+",
    ];
    println!("=== PRIORITY-N EXPANDED PIECE-LENGTH HISTOGRAM (431 blocks, 3,992,660 pieces) ===");
    println!("bin\tearly_cnt\tearly_bytes\tlate_cnt\tlate_bytes");
    for i in 0..8 {
        println!(
            "{}\t{}\t{}\t{}\t{}",
            labels[i], buckets_early[i], bytes_early[i], buckets_late[i], bytes_late[i]
        );
    }
}

fn main() {
    let k = Kernels::detect();
    assert!(k.clmul());
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let sources = build_sources(&data);

    print_piece_histogram(&sources);

    let evals = vec![
        // Same 50% selector budget, different header-only selector policies
        eval_policy("P0_PriorityN_50pct_min32", &sources, k, 32, false, |h| {
            policy_priority_n(h, h.which.len() / 2)
        }),
        eval_policy("P1_ContiguousWin_50pct_min32", &sources, k, 32, false, |h| {
            policy_contiguous_window(h, h.which.len() / 2)
        }),
        eval_policy("P2a_SwitchDP_pen1M_50pct_min32", &sources, k, 32, false, |h| {
            policy_switch_dp(h, h.which.len() / 2, 1 << 20)
        }),
        eval_policy("P2b_SwitchDP_pen8M_50pct_min32", &sources, k, 32, false, |h| {
            policy_switch_dp(h, h.which.len() / 2, 8 << 20)
        }),
        eval_policy("P3_DominantTables_50pct_min32", &sources, k, 32, false, |h| {
            policy_dominant_tables(h, h.which.len() / 2)
        }),
        eval_policy("P3a_ClusteredR8_50pct_min32", &sources, k, 32, false, |h| {
            policy_clustered_window(h, h.which.len() / 2, 8)
        }),
        eval_policy("P3b_ClusteredR32_50pct_min32", &sources, k, 32, false, |h| {
            policy_clustered_window(h, h.which.len() / 2, 32)
        }),
        eval_policy("P4_InverseLowRun_50pct_min32", &sources, k, 32, false, |h| {
            policy_inverse_priority(h, h.which.len() / 2)
        }),
        // Min-span and 64B snapping on Priority-N (50% selectors)
        eval_policy("P0_PriorityN_50pct_min64", &sources, k, 64, false, |h| {
            policy_priority_n(h, h.which.len() / 2)
        }),
        eval_policy("P0_PriorityN_50pct_min128", &sources, k, 128, false, |h| {
            policy_priority_n(h, h.which.len() / 2)
        }),
        eval_policy("P0_PriorityN_50pct_min128_snap64", &sources, k, 128, true, |h| {
            policy_priority_n(h, h.which.len() / 2)
        }),
        eval_policy("P0_PriorityN_50pct_min256", &sources, k, 256, false, |h| {
            policy_priority_n(h, h.which.len() / 2)
        }),
        // Selector budget sweep on Priority-N (25%, 65%, 75%)
        eval_policy("P0_PriorityN_25pct_min32", &sources, k, 32, false, |h| {
            policy_priority_n(h, h.which.len() / 4)
        }),
        eval_policy("P0_PriorityN_65pct_min32", &sources, k, 32, false, |h| {
            policy_priority_n(h, (h.which.len() * 65) / 100)
        }),
        eval_policy("P0_PriorityN_75pct_min32", &sources, k, 32, false, |h| {
            policy_priority_n(h, (h.which.len() * 3) / 4)
        }),
    ];

    println!("\n=== M2 SELECTOR & BOUNDARY CO-DESIGN (Row layout, 431 blocks, 209.70 MB) ===");
    println!("policy\tearly_pct\tearly_pieces\ttotal_pieces\tavg_B\tshort_lt128\tshipped_lookups\trow_adj\tA1_ms\tA2_ms\tM1a_ms\tM1b_ms\tFoldLog_ms\tFoldPhys_ms");
    for e in &evals {
        let early_pct = 100.0 * (e.early_bytes as f64) / (e.total_bytes as f64);
        let avg_b = (e.total_bytes as f64) / (e.total_pieces as f64);
        println!(
            "{}\t{:.2}%\t{}\t{}\t{:.1}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            e.name,
            early_pct,
            e.early_pieces,
            e.total_pieces,
            avg_b,
            e.short_lt128_pieces,
            e.shipped_lookups,
            e.row_adjacent_joins,
            e.a1_ms,
            e.a2_ms,
            e.m1a_ms,
            e.m1b_ms,
            e.fold_log_ms,
            e.fold_phys_ms
        );
    }
}
