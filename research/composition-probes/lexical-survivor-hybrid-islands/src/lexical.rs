#![forbid(unsafe_code)]

//! Track 1B (`T1B_LexU_Paid`):
//! Paid `#![forbid(unsafe_code)]` interval-exchange thick-strip elimination + Persistent III's
//! zero-HashMap lexical `U`-order naming (`1514-inverse-lexical`) + two-monotone-stack prefix
//! coverage, directly from paid MTF `MaxRun`s (no dense `Lap`, no `HashMap`).

use crate::compact::{CompactCmd, CompactInOutTape, CompactStreamTape};
use crate::util::MaxRun;

#[derive(Clone, Copy, Debug)]
struct Strip {
    /// Start in `F` (lexicographic / `U` order)
    f_pos: u32,
    /// Start in `L` (`Psi(f_pos + t) = l_pos + t`)
    l_pos: u32,
    width: u32,
    byte: u8,
}

/// One eliminated band in `U` (`F`) order: for `0 <= t < width`,
/// the row `f_start + t` follows thick strips spelling `word_pool[word_off..word_off+word_len]`
/// and exits at retained row `dst_start + t` (a thin row or `orig_ptr`).
#[derive(Clone, Copy, Debug)]
struct Band {
    f_start: u32,
    dst_start: u32,
    width: u32,
    word_off: u32,
    word_len: u32,
}

#[derive(Clone, Copy, Debug)]
struct LexClass {
    word_off: u32,
    word_len: u32,
    copies: u32,
    /// Assigned representative (self if separate donor, else covering longer class id, or u32::MAX if unselected)
    parent: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LexUStats {
    pub total_runs: u64,
    pub thin_rows: u64,
    pub thick_strips: u64,
    pub thick_bands: u64,
    pub distinct_words: u64,
    pub eq_merges: u64,
    pub covered_words: u64,
    pub selected_words: u64,
    pub total_raw_bytes: u64,
    pub wide_emitted_bytes: u64,
    pub literal_emitted_bytes: u64,
    pub spans: u64,
    pub fallback_blocks: u64,
    pub strips_ns: u64,
    pub elim_ns: u64,
    pub lex_name_ns: u64,
    pub cover_ns: u64,
    pub order_walk_ns: u64,
    pub count_ns: u64,
}

impl LexUStats {
    pub fn add(&mut self, o: &Self) {
        self.total_runs += o.total_runs;
        self.thin_rows += o.thin_rows;
        self.thick_strips += o.thick_strips;
        self.thick_bands += o.thick_bands;
        self.distinct_words += o.distinct_words;
        self.eq_merges += o.eq_merges;
        self.covered_words += o.covered_words;
        self.selected_words += o.selected_words;
        self.total_raw_bytes += o.total_raw_bytes;
        self.wide_emitted_bytes += o.wide_emitted_bytes;
        self.literal_emitted_bytes += o.literal_emitted_bytes;
        self.spans += o.spans;
        self.fallback_blocks += o.fallback_blocks;
        self.strips_ns += o.strips_ns;
        self.elim_ns += o.elim_ns;
        self.lex_name_ns += o.lex_name_ns;
        self.cover_ns += o.cover_ns;
        self.order_walk_ns += o.order_walk_ns;
        self.count_ns += o.count_ns;
    }
}

/// Paid zero-HashMap lexical `U`-order acquisition from MTF `MaxRun`s into BOTH
/// `CompactStreamTape` (separate L2-hot wide pool + monotonic literals) and `CompactInOutTape`
/// (zero separate wide pool, RLE1-clean first-occurrence back-copies in `out`).
///
/// If `use_prefix_cover` is true, runs Persistent III's two-monotone-stack prefix coverage
/// (for `CompactStreamTape`, where any longer selected donor in the wide pool covers its prefixes).
/// For `CompactInOutTape`, causal equality-only first-occurrence donors are used (1-pass, zero forward refs).
pub fn build_paid_lexu(
    max_runs: &[MaxRun],
    counts: &[u32; 256],
    orig_ptr: u32,
    crc: u32,
    h: u32,
    min_wide: usize,
    use_prefix_cover: bool,
) -> (CompactStreamTape, CompactInOutTape, LexUStats) {
    use std::time::Instant;
    let mut st = LexUStats {
        total_runs: max_runs.len() as u64,
        ..Default::default()
    };

    let t0 = Instant::now();
    let mut col = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        col[c] = sum;
        sum += counts[c];
    }
    let n = sum as usize;
    st.total_raw_bytes = n as u64;

    if n == 0 {
        return (
            CompactStreamTape::empty(crc),
            CompactInOutTape::empty(crc),
            st,
        );
    }

    // Partition maximal runs into thin (`w <= h` or marked row `orig_ptr`) and thick (`w > h`).
    // In forward Psi order: F-interval `[f_pos, f_pos + w)` maps to L-interval `[l_pos, l_pos + w)`
    // emitting `byte` (which is `F[f_pos + t] = L[l_pos + t]`).
    // IMPORTANT: `orig_ptr` is the starting row of forward Psi (`F[orig_ptr] = bytes[0]`), so we
    // split any thick strip containing `orig_ptr` in its `f_pos` interval (making `orig_ptr` a
    // retained thin singleton!).
    let mut thin_strips: Vec<Strip> = Vec::with_capacity(max_runs.len());
    let mut thick_strips: Vec<Strip> = Vec::new();
    for r in max_runs {
        let c = r.byte as usize;
        let f_pos = col[c];
        col[c] += r.len;
        if r.len > h {
            if orig_ptr >= f_pos && orig_ptr < f_pos + r.len {
                let left = orig_ptr - f_pos;
                if left > 0 {
                    thick_strips.push(Strip {
                        f_pos,
                        l_pos: r.pos,
                        width: left,
                        byte: r.byte,
                    });
                }
                thin_strips.push(Strip {
                    f_pos: orig_ptr,
                    l_pos: r.pos + left,
                    width: 1,
                    byte: r.byte,
                });
                let right = r.len - left - 1;
                if right > 0 {
                    thick_strips.push(Strip {
                        f_pos: orig_ptr + 1,
                        l_pos: r.pos + left + 1,
                        width: right,
                        byte: r.byte,
                    });
                }
            } else {
                thick_strips.push(Strip {
                    f_pos,
                    l_pos: r.pos,
                    width: r.len,
                    byte: r.byte,
                });
            }
        } else {
            thin_strips.push(Strip {
                f_pos,
                l_pos: r.pos,
                width: r.len,
                byte: r.byte,
            });
        }
    }

    // Sort thick_strips by `f_pos` (already grouped by byte in F order, within each byte already
    // monotonic in `f_pos` because `col[c]` advanced monotonically!). Just bucket-order by byte!
    let mut thick_by_f: Vec<Strip> = Vec::with_capacity(thick_strips.len());
    {
        let mut bucket_cnt = [0usize; 256];
        for s in &thick_strips {
            bucket_cnt[s.byte as usize] += 1;
        }
        let mut bucket_off = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            bucket_off[c] = acc;
            acc += bucket_cnt[c];
        }
        thick_by_f.resize(
            thick_strips.len(),
            Strip {
                f_pos: 0,
                l_pos: 0,
                width: 0,
                byte: 0,
            },
        );
        for &s in &thick_strips {
            let p = bucket_off[s.byte as usize];
            bucket_off[s.byte as usize] = p + 1;
            thick_by_f[p] = s;
        }
    }
    let mut thin_by_f: Vec<Strip> = Vec::with_capacity(thin_strips.len());
    {
        let mut bucket_cnt = [0usize; 256];
        for s in &thin_strips {
            bucket_cnt[s.byte as usize] += 1;
        }
        let mut bucket_off = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            bucket_off[c] = acc;
            acc += bucket_cnt[c];
        }
        thin_by_f.resize(
            thin_strips.len(),
            Strip {
                f_pos: 0,
                l_pos: 0,
                width: 0,
                byte: 0,
            },
        );
        for &s in &thin_strips {
            let p = bucket_off[s.byte as usize];
            bucket_off[s.byte as usize] = p + 1;
            thin_by_f[p] = s;
        }
    }

    st.thick_strips = thick_by_f.len() as u64;
    let thin_rows: usize = thin_by_f.iter().map(|s| s.width as usize).sum();
    st.thin_rows = thin_rows as u64;
    st.strips_ns = t0.elapsed().as_nanos() as u64;

    // Step 1: Forward thick-strip elimination seeded EXCLUSIVELY from real thin-to-thick entry
    // intervals `W ∩ Psi(S)`! Starting only from entries reached from thin rows eliminates the
    // O(L^2) internal suffix blowup while preserving exact `U` (`F`) ascending order via a single
    // linear two-pointer merge of `thin` (sorted by `l_pos`) against `thick_by_f` (sorted by `f_pos`).
    let t1 = Instant::now();
    let mut thin_by_l: Vec<u32> = (0..thin_by_f.len() as u32).collect();
    thin_by_l.sort_unstable_by_key(|&idx| thin_by_f[idx as usize].l_pos);

    // Linear merge produces every real entry `(ov_lo, ov_w, thick_idx)` in STRICT ascending `ov_lo` (`U`-order).
    let mut entries: Vec<(u32, u32, u32)> = Vec::with_capacity(thick_by_f.len() * 2);
    {
        let mut ti = 0usize;
        let mut ki = 0usize;
        let n_thin = thin_by_l.len();
        let n_thick = thick_by_f.len();
        while ti < n_thin && ki < n_thick {
            let t = thin_by_f[thin_by_l[ti] as usize];
            let k = thick_by_f[ki];
            let t_lo = t.l_pos;
            let t_hi = t_lo + t.width;
            let k_lo = k.f_pos;
            let k_hi = k_lo + k.width;
            if t_hi <= k_lo {
                ti += 1;
            } else if k_hi <= t_lo {
                ki += 1;
            } else {
                let ov_lo = t_lo.max(k_lo);
                let ov_hi = t_hi.min(k_hi);
                entries.push((ov_lo, ov_hi - ov_lo, ki as u32));
                if t_hi <= k_hi {
                    ti += 1;
                } else {
                    ki += 1;
                }
            }
        }
    }

    let mut bands: Vec<Band> = Vec::with_capacity(entries.len() * 2);
    let mut word_pool: Vec<u8> = Vec::with_capacity(n / 6);
    let mut fell_back = false;

    let nt = thick_by_f.len();
    let max_bands = (n.max(1024)) * 2;
    let max_depth = 65_536usize;
    let mut cur_word: Vec<u8> = Vec::with_capacity(1024);

    struct Frame {
        f_start: u32,
        cur_dst: u32,
        width: u32,
        depth: usize,
        byte_to_push: u8,
        push_byte: bool,
    }
    let mut dfs: Vec<Frame> = Vec::with_capacity(256);

    'outer: for &(ov_lo, ov_w, ki) in &entries {
        let ts = thick_by_f[ki as usize];
        cur_word.clear();
        dfs.clear();
        dfs.push(Frame {
            f_start: ov_lo,
            cur_dst: ts.l_pos + (ov_lo - ts.f_pos),
            width: ov_w,
            depth: 0,
            byte_to_push: ts.byte,
            push_byte: true,
        });
        while let Some(fr) = dfs.pop() {
            cur_word.truncate(fr.depth);
            if fr.push_byte {
                cur_word.push(fr.byte_to_push);
            }
            if cur_word.len() > max_depth || bands.len() > max_bands {
                fell_back = true;
                break 'outer;
            }
            let lo = thick_by_f.partition_point(|s| s.f_pos + s.width <= fr.cur_dst);
            let mut p = lo;
            let mut f_at = fr.f_start;
            let mut d_at = fr.cur_dst;
            let mut rem = fr.width;
            while rem > 0 {
                if p >= nt || thick_by_f[p].f_pos >= d_at + rem {
                    let w_off = word_pool.len() as u32;
                    word_pool.extend_from_slice(&cur_word);
                    bands.push(Band {
                        f_start: f_at,
                        dst_start: d_at,
                        width: rem,
                        word_off: w_off,
                        word_len: cur_word.len() as u32,
                    });
                    break;
                }
                let ks = thick_by_f[p];
                if ks.f_pos > d_at {
                    let gap = ks.f_pos - d_at;
                    let w_off = word_pool.len() as u32;
                    word_pool.extend_from_slice(&cur_word);
                    bands.push(Band {
                        f_start: f_at,
                        dst_start: d_at,
                        width: gap,
                        word_off: w_off,
                        word_len: cur_word.len() as u32,
                    });
                    f_at += gap;
                    d_at += gap;
                    rem -= gap;
                }
                let ov_end = (d_at + rem).min(ks.f_pos + ks.width);
                let ov_sub = ov_end - d_at;
                let next_dst = ks.l_pos + (d_at - ks.f_pos);
                dfs.push(Frame {
                    f_start: f_at,
                    cur_dst: next_dst,
                    width: ov_sub,
                    depth: cur_word.len(),
                    byte_to_push: ks.byte,
                    push_byte: true,
                });
                f_at += ov_sub;
                d_at += ov_sub;
                rem -= ov_sub;
                p += 1;
            }
        }
    }

    // Ensure strict ascending `f_start` (`U`-order) when a split mixed exits and thick overlaps.
    // Note: almost already sorted (within each thick strip only); check first in O(bands.len()).
    if !fell_back {
        let mut sorted = true;
        for w in bands.windows(2) {
            if w[0].f_start > w[1].f_start {
                sorted = false;
                break;
            }
        }
        if !sorted {
            bands.sort_unstable_by_key(|b| b.f_start);
        }
    }

    if fell_back {
        // Rare periodic/all-same-byte fallback: compute exact raw bytes directly via dense LF
        // and emit a single literal tape (exactness guaranteed for every block!).
        st.fallback_blocks += 1;
        let raw = dense_invert_from_runs(max_runs, counts, orig_ptr);
        let cuts = crate::compact::classify_rle1(&raw);
        let st_tape = CompactStreamTape::from_literal_only(&raw, &cuts, crc);
        let io_tape = CompactInOutTape::from_literal_only(&raw, &cuts, crc);
        st.elim_ns = t1.elapsed().as_nanos() as u64;
        return (st_tape, io_tape, st);
    }

    st.thick_bands = bands.len() as u64;
    st.elim_ns = t1.elapsed().as_nanos() as u64;

    // Step 2: Zero-HashMap Lexical `U`-Order Naming (`1514-inverse-lexical`!).
    // Because `bands` is in strict ascending `f_start` (`U` = suffix order), for every length `L`,
    // the subsequence of bands of length `L` is lexicographically nondecreasing!
    // Hence `last_of_len[L]` + exact slice equality `==` assigns every band its exact canonical
    // word class with ZERO hashing and ZERO sorting!
    let t2 = Instant::now();
    let mut last_of_len: Vec<u32> = Vec::new();
    let mut classes: Vec<LexClass> = Vec::with_capacity(bands.len());
    let mut band_class: Vec<u32> = Vec::with_capacity(bands.len());

    for b in &bands {
        let len = b.word_len as usize;
        if len >= last_of_len.len() {
            last_of_len.resize(len + 1, u32::MAX);
        }
        let prev = last_of_len[len];
        let cur_slice = &word_pool[b.word_off as usize..(b.word_off as usize + len)];
        let mut same = false;
        if prev != u32::MAX {
            let pc = classes[prev as usize];
            let prev_slice = &word_pool[pc.word_off as usize..(pc.word_off as usize + len)];
            debug_assert!(
                prev_slice <= cur_slice,
                "U-order monotonicity violated at f_start={}",
                b.f_start
            );
            same = prev_slice == cur_slice;
        }
        if same {
            classes[prev as usize].copies += b.width;
            band_class.push(prev);
            st.eq_merges += 1;
        } else {
            let cid = classes.len() as u32;
            classes.push(LexClass {
                word_off: b.word_off,
                word_len: b.word_len,
                copies: b.width,
                parent: u32::MAX,
            });
            last_of_len[len] = cid;
            band_class.push(cid);
        }
    }
    st.distinct_words = classes.len() as u64;
    st.lex_name_ns = t2.elapsed().as_nanos() as u64;

    // Step 3: Select reusable wide classes (`len >= min_wide && copies >= 2`) and optionally run
    // Persistent III's two-monotone-stack prefix coverage (`1514-inverse-lexical`!).
    let t3 = Instant::now();
    for (cid, cl) in classes.iter_mut().enumerate() {
        if cl.word_len as usize >= min_wide && cl.copies >= 2 {
            cl.parent = cid as u32;
            st.selected_words += 1;
        }
    }
    if use_prefix_cover && !classes.is_empty() {
        // Two monotone stacks over `classes` (in ascending `U`-order, then descending `U`-order):
        // if a shorter selected word `i` is a prefix of a strictly longer selected word `k`, the
        // nearest strictly longer selected word on the left or right in `U`-order witnesses it!
        let nc = classes.len();
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        for side in 0..2 {
            stack.clear();
            for step in 0..nc {
                let i = if side == 0 { step } else { nc - 1 - step };
                let cl = classes[i];
                let keep = cl.word_len as usize >= min_wide && cl.copies >= 2;
                let single_cand = cl.word_len as usize >= min_wide && cl.copies == 1;
                if !keep && !single_cand {
                    continue;
                }
                let mut cand_k = u32::MAX;
                if keep {
                    while let Some(&top) = stack.last() {
                        if classes[top as usize].word_len <= cl.word_len {
                            stack.pop();
                        } else {
                            break;
                        }
                    }
                    if let Some(&top) = stack.last() {
                        cand_k = top;
                    }
                    stack.push(i as u32);
                } else {
                    // Find nearest strictly longer selected word on stack (stack has strictly decreasing lengths).
                    let pos = stack.partition_point(|&id| classes[id as usize].word_len > cl.word_len);
                    if pos > 0 {
                        cand_k = stack[pos - 1];
                    }
                }
                if cand_k != u32::MAX && (classes[i].parent == u32::MAX || classes[i].parent == i as u32) {
                    let wi = &word_pool[cl.word_off as usize..(cl.word_off as usize + cl.word_len as usize)];
                    let ck = classes[cand_k as usize];
                    let wk = &word_pool[ck.word_off as usize..(ck.word_off as usize + ck.word_len as usize)];
                    if wk.starts_with(wi) {
                        classes[i].parent = cand_k;
                    }
                }
            }
        }
        // Path-compress covering chains to their root donor.
        for i in 0..nc {
            let p = classes[i].parent;
            if p != u32::MAX && p != i as u32 {
                let mut root = p;
                while classes[root as usize].parent != root {
                    root = classes[root as usize].parent;
                }
                classes[i].parent = root;
                st.covered_words += 1;
            }
        }
    }
    st.cover_ns = t3.elapsed().as_nanos() as u64;

    // Step 4: Build the retained thin-row permutation (`0..m`) and walk forward from `orig_ptr`
    // to emit the exact ordered sequence of literal islands + wide excursion references!
    // For each thin row `r` in `thin_by_f`:
    //   `r` emits 1 thin byte `r.byte`, then steps to `l = r.l_pos + offset`.
    //   If `l` is inside a `Band` (found via binary search on `bands` by `f_start`), it appends
    //   that band's word (class `band_class[bi]`) and jumps to `band.dst_start + (l - band.f_start)`!
    //   Otherwise `l` is itself a retained thin row!
    let t4 = Instant::now();
    // Map retained row `f_row` -> dense thin rank `0..m` via `thin_by_f` + prefix sums.
    let mut thin_prefix: Vec<u32> = Vec::with_capacity(thin_by_f.len() + 1);
    let mut acc_m = 0u32;
    for s in &thin_by_f {
        thin_prefix.push(acc_m);
        acc_m += s.width;
    }
    let m = acc_m as usize;
    let find_thin_rank = |row: u32| -> u32 {
        let idx = thin_by_f.partition_point(|s| s.f_pos + s.width <= row);
        let s = thin_by_f[idx];
        debug_assert!(row >= s.f_pos && row < s.f_pos + s.width);
        thin_prefix[idx] + (row - s.f_pos)
    };

    // Build retained forward transition arrays: `next_rank[m]`, `thin_byte[m]`, `next_band[m]`
    // (`u32::MAX` if no thick excursion follows this thin step).
    let mut next_rank = vec![0u32; m];
    let mut thin_byte = vec![0u8; m];
    let mut next_band = vec![u32::MAX; m];

    for (ti, ts) in thin_by_f.iter().enumerate() {
        let r_base = thin_prefix[ti] as usize;
        for off in 0..ts.width {
            thin_byte[r_base + off as usize] = ts.byte;
        }
        // Split `[ts.l_pos, ts.l_pos + ts.width)` against `bands` (sorted by `f_start`).
        let mut l_at = ts.l_pos;
        let mut r_at = r_base;
        let mut rem = ts.width;
        let mut bi = bands.partition_point(|b| b.f_start + b.width <= l_at);
        while rem > 0 {
            if bi >= bands.len() || bands[bi].f_start >= l_at + rem {
                // Entire remaining piece lands directly in thin rows!
                // Split against `thin_by_f` to assign `next_rank` in runs.
                let mut t_idx = thin_by_f.partition_point(|s| s.f_pos + s.width <= l_at);
                while rem > 0 {
                    let dst_s = thin_by_f[t_idx];
                    let take = rem.min(dst_s.f_pos + dst_s.width - l_at);
                    let dst_rank0 = thin_prefix[t_idx] + (l_at - dst_s.f_pos);
                    for k in 0..take {
                        next_rank[r_at + k as usize] = dst_rank0 + k;
                    }
                    l_at += take;
                    r_at += take as usize;
                    rem -= take;
                    t_idx += 1;
                }
                break;
            }
            let b = bands[bi];
            if b.f_start > l_at {
                let mut gap = b.f_start - l_at;
                let mut t_idx = thin_by_f.partition_point(|s| s.f_pos + s.width <= l_at);
                while gap > 0 {
                    let dst_s = thin_by_f[t_idx];
                    let take = gap.min(dst_s.f_pos + dst_s.width - l_at);
                    let dst_rank0 = thin_prefix[t_idx] + (l_at - dst_s.f_pos);
                    for k in 0..take {
                        next_rank[r_at + k as usize] = dst_rank0 + k;
                    }
                    l_at += take;
                    r_at += take as usize;
                    rem -= take;
                    gap -= take;
                    t_idx += 1;
                }
            }
            let ov_end = (l_at + rem).min(b.f_start + b.width);
            let ov_w = ov_end - l_at;
            let mut dst_at = b.dst_start + (l_at - b.f_start);
            let mut ov_rem = ov_w;
            let mut t_idx = thin_by_f.partition_point(|s| s.f_pos + s.width <= dst_at);
            while ov_rem > 0 {
                let dst_s = thin_by_f[t_idx];
                let take = ov_rem.min(dst_s.f_pos + dst_s.width - dst_at);
                let dst_rank0 = thin_prefix[t_idx] + (dst_at - dst_s.f_pos);
                for k in 0..take {
                    next_rank[r_at + k as usize] = dst_rank0 + k;
                    next_band[r_at + k as usize] = bi as u32;
                }
                dst_at += take;
                r_at += take as usize;
                ov_rem -= take;
                t_idx += 1;
            }
            l_at += ov_w;
            rem -= ov_w;
            bi += 1;
        }
    }

    // Walk forward from `orig_ptr` rank to collect the exact pre-RLE1 stream + ordered spans.
    // Simultaneously check RLE1 count sites in one streaming pass (no separate 209 MB dense buffer
    // needed for `R_StreamLit` / `R_InOut_Donor`, though we also verify exact byte length `n`!).
    let start_rank = find_thin_rank(orig_ptr);

    // Pre-assign separate wide-pool offsets for root donors (for `CompactStreamTape`) AND
    // check which classes are RLE1-clean (contain no `aaaa` internally and no triple at boundaries,
    // actually we only need to know if any RLE1 count site falls inside a donor's first occurrence!).
    let mut wide_pool: Vec<u8> = Vec::new();
    let mut class_wide_off: Vec<u32> = vec![u32::MAX; classes.len()];
    for (cid, cl) in classes.iter().enumerate() {
        if cl.parent == cid as u32 {
            let off = wide_pool.len() as u32;
            wide_pool.extend_from_slice(
                &word_pool[cl.word_off as usize..(cl.word_off as usize + cl.word_len as usize)],
            );
            class_wide_off[cid] = off;
        }
    }
    for cid in 0..classes.len() {
        let p = classes[cid].parent;
        if p != u32::MAX && p != cid as u32 {
            class_wide_off[cid] = class_wide_off[p as usize];
        }
    }
    wide_pool.extend_from_slice(&[0u8; 32]);

    // Walk retained cycle once to emit ordered `(literal_buf, wide_ref)` events and track exact
    // RLE1 state online (5-byte sliding run detector on the emitted stream — zero extra pass!).
    let mut lit_pool_stream: Vec<u8> = Vec::with_capacity(n / 6);
    let mut cmds_stream: Vec<CompactCmd> = Vec::with_capacity(m / 4);
    let mut stops_stream: Vec<(u32, u8)> = Vec::new();

    // For `R_InOut_Donor`: assign dense donor ids only to causal equality-only selected classes
    // (no covering forward refs!) that have ZERO internal/boundary RLE1 counts on first occurrence.
    let mut lit_pool_inout: Vec<u8> = Vec::with_capacity(n / 4);
    let mut cmds_inout: Vec<CompactCmd> = Vec::with_capacity(m / 4);
    let mut stops_inout: Vec<(u32, u8)> = Vec::new();
    let mut inout_donor_id: Vec<u32> = vec![u32::MAX; classes.len()];
    let mut inout_donor_seen: Vec<bool> = vec![false; classes.len()];
    let mut inout_donor_clean: Vec<bool> = vec![false; classes.len()];
    let mut next_donor_id = 0u32;

    // RLE1 online state across emitted raw bytes:
    // `(run_byte, run_len, expect_count)`
    let mut run_byte: u8 = 0;
    let mut run_len: u8 = 0;
    let mut expect_count: bool = false;

    let mut cur_lit_stream: u32 = 0;
    let mut cur_lit_inout: u32 = 0;

    let flush_lit_stream = |cur: &mut u32, cmds: &mut Vec<CompactCmd>| {
        if *cur > 0 {
            cmds.push(CompactCmd::literal(*cur));
            *cur = 0;
        }
    };
    let flush_lit_inout = |cur: &mut u32, cmds: &mut Vec<CompactCmd>| {
        if *cur > 0 {
            cmds.push(CompactCmd::literal(*cur));
            *cur = 0;
        }
    };

    // Helper: feed a single literal byte into both tapes' online RLE1 state.
    let mut total_emitted = 0usize;
    let mut cur_r = start_rank;
    let mut steps = 0usize;

    // Check which classes contain NO 4 equal consecutive bytes inside themselves (fast O(total_distinct_bytes)).
    let mut class_has_quad = vec![false; classes.len()];
    for (cid, cl) in classes.iter().enumerate() {
        if cl.parent != u32::MAX {
            let s = &word_pool[cl.word_off as usize..(cl.word_off as usize + cl.word_len as usize)];
            let mut r = 1usize;
            for k in 1..s.len() {
                if s[k] == s[k - 1] {
                    r += 1;
                    if r >= 4 {
                        class_has_quad[cid] = true;
                        break;
                    }
                } else {
                    r = 1;
                }
            }
        }
    }

    let t_count_start = Instant::now();
    let mut count_time_ns = 0u64;
    let _ = t_count_start;

    loop {
        // 1. Emit the thin byte `thin_byte[cur_r]`.
        let b0 = thin_byte[cur_r as usize];
        total_emitted += 1;
        st.literal_emitted_bytes += 1;
        if expect_count {
            flush_lit_stream(&mut cur_lit_stream, &mut cmds_stream);
            stops_stream.push((cmds_stream.len() as u32, b0));
            flush_lit_inout(&mut cur_lit_inout, &mut cmds_inout);
            stops_inout.push((cmds_inout.len() as u32, b0));
            expect_count = false;
            run_len = 0;
        } else {
            lit_pool_stream.push(b0);
            cur_lit_stream += 1;
            lit_pool_inout.push(b0);
            cur_lit_inout += 1;
            if run_len > 0 && b0 == run_byte {
                run_len += 1;
                if run_len == 4 {
                    expect_count = true;
                }
            } else {
                run_byte = b0;
                run_len = 1;
            }
        }

        // 2. If a thick excursion follows `cur_r`, emit it!
        let bi = next_band[cur_r as usize];
        if bi != u32::MAX {
            let cid = band_class[bi as usize] as usize;
            let cl = classes[cid];
            let wlen = cl.word_len as usize;
            let wbytes = &word_pool[cl.word_off as usize..(cl.word_off as usize + wlen)];
            let selected = cl.parent != u32::MAX;

            // Fast check: can this excursion execute as a single RLE1-clean wide burst?
            // Condition: `!expect_count`, `!class_has_quad[cid]`, and the boundary with `run_byte/run_len`
            // does NOT form a 4-byte run across the start of `wbytes`!
            let boundary_safe = if expect_count || class_has_quad[cid] {
                false
            } else if run_len == 0 {
                true
            } else {
                let mut r = run_len as usize;
                let mut ok = true;
                for &wb in wbytes.iter().take(4) {
                    if wb == run_byte {
                        r += 1;
                        if r >= 4 {
                            ok = false;
                            break;
                        }
                    } else {
                        break;
                    }
                }
                ok
            };

            if selected && boundary_safe {
                // Clean wide burst! Update trailing RLE1 state from last <= 3 bytes of `wbytes`
                // (we already know `wbytes` has no internal quad and doesn't trigger at start!).
                let tail_b = wbytes[wlen - 1];
                let mut tail_r = 1u8;
                let mut k = wlen - 1;
                while k > 0 && wbytes[k - 1] == tail_b && tail_r < 3 {
                    tail_r += 1;
                    k -= 1;
                }
                if k == 0 && tail_b == run_byte {
                    tail_r = tail_r.saturating_add(run_len);
                }
                debug_assert!(tail_r < 4);
                run_byte = tail_b;
                run_len = tail_r;
                expect_count = false;

                // StreamLit tape: single whole-span wide reference (splits only if > 2047 B).
                let woff = class_wide_off[cid];
                if (woff as usize) + wlen < (1 << 20) {
                    flush_lit_stream(&mut cur_lit_stream, &mut cmds_stream);
                    crate::compact::push_wide_cmd(&mut cmds_stream, woff, wlen as u32);
                    st.wide_emitted_bytes += wlen as u64;
                    st.spans += 1;
                } else {
                    lit_pool_stream.extend_from_slice(wbytes);
                    cur_lit_stream += wlen as u32;
                    st.literal_emitted_bytes += wlen as u64;
                }

                // InOut_Donor tape: causal equality-only first-occurrence inline donor!
                let donor_ok = wlen <= crate::compact::MAX_SPAN_LEN as usize;
                if !inout_donor_seen[cid] {
                    inout_donor_seen[cid] = true;
                    if donor_ok && cl.copies >= 2 && next_donor_id < (1 << 19) {
                        let did = next_donor_id;
                        next_donor_id += 1;
                        inout_donor_id[cid] = did;
                        inout_donor_clean[cid] = true;
                        flush_lit_inout(&mut cur_lit_inout, &mut cmds_inout);
                        lit_pool_inout.extend_from_slice(wbytes);
                        cmds_inout.push(CompactCmd::define_donor(did, wlen as u32));
                    } else {
                        lit_pool_inout.extend_from_slice(wbytes);
                        cur_lit_inout += wlen as u32;
                    }
                } else if donor_ok && inout_donor_clean[cid] {
                    flush_lit_inout(&mut cur_lit_inout, &mut cmds_inout);
                    cmds_inout.push(CompactCmd::ref_donor(inout_donor_id[cid], wlen as u32));
                } else {
                    lit_pool_inout.extend_from_slice(wbytes);
                    cur_lit_inout += wlen as u32;
                }
                total_emitted += wlen;
            } else {
                // Either unselected short excursion (part of literal island!) OR RLE1-touching excursion:
                // feed byte-by-byte through exact online RLE1 state into literal stream!
                let tc0 = Instant::now();
                for &wb in wbytes {
                    if expect_count {
                        flush_lit_stream(&mut cur_lit_stream, &mut cmds_stream);
                        stops_stream.push((cmds_stream.len() as u32, wb));
                        flush_lit_inout(&mut cur_lit_inout, &mut cmds_inout);
                        stops_inout.push((cmds_inout.len() as u32, wb));
                        expect_count = false;
                        run_len = 0;
                    } else {
                        lit_pool_stream.push(wb);
                        cur_lit_stream += 1;
                        lit_pool_inout.push(wb);
                        cur_lit_inout += 1;
                        if run_len > 0 && wb == run_byte {
                            run_len += 1;
                            if run_len == 4 {
                                expect_count = true;
                            }
                        } else {
                            run_byte = wb;
                            run_len = 1;
                        }
                    }
                }
                count_time_ns += tc0.elapsed().as_nanos() as u64;
                st.literal_emitted_bytes += wlen as u64;
                total_emitted += wlen;
            }
        }

        cur_r = next_rank[cur_r as usize];
        steps += 1;
        if cur_r == start_rank || steps >= m {
            break;
        }
    }

    flush_lit_stream(&mut cur_lit_stream, &mut cmds_stream);
    flush_lit_inout(&mut cur_lit_inout, &mut cmds_inout);

    // Handle periodic multi-cycle blocks where `start_rank` returns before `n` bytes (repeat cycle to `n`):
    if total_emitted != n {
        // Fallback to exact dense invert for periodic blocks (0/431 large Wikidata blocks).
        st.fallback_blocks += 1;
        let raw = dense_invert_from_runs(max_runs, counts, orig_ptr);
        let cuts = crate::compact::classify_rle1(&raw);
        let st_tape = CompactStreamTape::from_literal_only(&raw, &cuts, crc);
        let io_tape = CompactInOutTape::from_literal_only(&raw, &cuts, crc);
        st.order_walk_ns = t4.elapsed().as_nanos() as u64;
        return (st_tape, io_tape, st);
    }

    lit_pool_stream.extend_from_slice(&[0u8; 32]);
    lit_pool_inout.extend_from_slice(&[0u8; 32]);

    let walk_total = t4.elapsed().as_nanos() as u64;
    st.order_walk_ns = walk_total.saturating_sub(count_time_ns);
    st.count_ns = count_time_ns;

    let stream_tape = CompactStreamTape {
        lit_pool: lit_pool_stream,
        wide_pool,
        cmds: cmds_stream,
        stops: stops_stream,
        n,
        crc,
        end: None,
    };
    let inout_tape = CompactInOutTape {
        lit_pool: lit_pool_inout,
        cmds: cmds_inout,
        stops: stops_inout,
        num_donors: next_donor_id as usize,
        n,
        crc,
        end: None,
    };

    (stream_tape, inout_tape, st)
}

pub fn dense_invert_from_runs(max_runs: &[MaxRun], counts: &[u32; 256], orig_ptr: u32) -> Vec<u8> {
    let mut col = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        col[c] = sum;
        sum += counts[c];
    }
    let n = sum as usize;
    let mut lf = vec![(0u32, 0u8); n];
    for r in max_runs {
        let c = r.byte as usize;
        let mut dst = col[c];
        for row in &mut lf[r.pos as usize..(r.pos + r.len) as usize] {
            *row = (dst, r.byte);
            dst += 1;
        }
        col[c] = dst;
    }
    let mut bytes = vec![0u8; n];
    let mut p = orig_ptr as usize;
    for i in (0..n).rev() {
        let (q, a) = lf[p];
        p = q as usize;
        bytes[i] = a;
    }
    bytes
}
