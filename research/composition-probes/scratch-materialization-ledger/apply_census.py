#!/usr/bin/env python3
"""Apply a strictly read-only scratch-materialization census hook to an isolated
copy of the mibz2 source tree (never edits the repository's src/)."""
import sys
from pathlib import Path

EXP = Path(sys.argv[1])

def patch(rel, old, new):
    p = EXP / rel
    s = p.read_text()
    if old not in s:
        raise RuntimeError(f"{rel}: pattern not found:\n{old[:200]}")
    assert s.count(old) == 1, f"{rel}: pattern matched {s.count(old)} times"
    p.write_text(s.replace(old, new, 1))

# 1. Add src/mat_obs.rs observer module
obs = r'''//! Read-only scratch materialization census observer (experimental copy only).
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Default)]
pub struct PreStats {
    pub ns: usize,
    pub strips_cap_bytes: usize,
    pub strip_fits_20_18_18: usize,
    pub strip_fits_20_19_17: usize,
    pub max_from: u32,
    pub max_to: u32,
    pub max_w: u32,
    pub edges_len_bytes: usize,
    pub edges_cap_bytes: usize,
    pub edges_need_words: usize,
    pub rle_meta_aa: usize,
    pub rle_meta_suf: usize,
    pub rle_meta_int: usize,
    pub lit_one_bytes: usize,
    pub outq_chunks: u32,
    pub outq_in_out: u32,
    pub outq_tail_waste: i64,
    pub outq_next_bytes: usize,
    pub outq_cuts_bytes: usize,
    pub outq_ovf_bytes: usize,
    pub rle_hits: usize,
    pub rle_saved_codes: usize,
    pub rle_added_codes: usize,
    pub rle_added_long_bytes: usize,
}

#[derive(Default)]
pub struct Log {
    pub corpus: String,
    pub lines: Vec<String>,
    pub block_seq: usize,
    pub pending_pre: Option<PreStats>,
}

pub static LOG: Mutex<Option<Log>> = Mutex::new(None);

pub fn init(corpus: &str) {
    let mut g = LOG.lock().unwrap();
    *g = Some(Log {
        corpus: corpus.to_string(),
        lines: Vec::new(),
        block_seq: 0,
        pending_pre: None,
    });
}

pub fn take_lines() -> Vec<String> {
    let mut g = LOG.lock().unwrap();
    g.take().map(|l| l.lines).unwrap_or_default()
}

pub fn set_pre(ps: PreStats) {
    let mut g = LOG.lock().unwrap();
    if let Some(l) = g.as_mut() {
        l.pending_pre = Some(ps);
    }
}

pub fn set_rle_edit(hits: usize, saved_codes: usize, added_codes: usize, added_long_bytes: usize) {
    let mut g = LOG.lock().unwrap();
    if let Some(l) = g.as_mut() {
        if let Some(ps) = l.pending_pre.as_mut() {
            ps.rle_hits = hits;
            ps.rle_saved_codes = saved_codes;
            ps.rle_added_codes = added_codes;
            ps.rle_added_long_bytes = added_long_bytes;
        }
    }
}

pub fn record_fallback(route: &str, n: usize, final_len: usize, pre_len: usize, pre_cap: usize, runs_len: usize, runs_cap: usize) {
    let mut g = LOG.lock().unwrap();
    let Some(l) = g.as_mut() else { return };
    let seq = l.block_seq;
    l.block_seq += 1;
    l.pending_pre = None;
    l.lines.push(format!(
        "{{\"corpus\":\"{}\",\"seq\":{seq},\"route\":\"{route}\",\"n\":{n},\"final_len\":{final_len},\"pre_len\":{pre_len},\"pre_cap\":{pre_cap},\"runs_len\":{runs_len},\"runs_cap\":{runs_cap}}}",
        l.corpus
    ));
}

fn cache_lines_u64<T>(base_idx_byte_iter: impl Iterator<Item = (usize, usize)>) -> usize {
    let mut s = HashSet::new();
    for (start, len) in base_idx_byte_iter {
        if len == 0 {
            continue;
        }
        let c0 = start >> 6;
        let c1 = (start + len - 1) >> 6;
        for c in c0..=c1 {
            s.insert(c);
        }
    }
    s.len()
}

#[allow(clippy::too_many_arguments)]
pub fn record_program(
    route: &str,
    n: usize,
    m: usize,
    bits: u32,
    final_len: usize,
    max_pages: usize,
    num_pages: usize,
    page_codes: usize,
    page_bytes: usize,
    scratch: &[u8],
    scratch_cap: usize,
    segments: &[(u16, u16, u16)],
    next_page: &[u16],
    next_page_cap: usize,
    slots: &[[u8; 16]],
    slots_cap: usize,
    widths: &[u8],
    widths_cap: usize,
    long: &[u8],
    long_cap: usize,
) {
    let dict_total = widths.len();
    let d_words = dict_total.saturating_sub(256);

    // Collect exact emitted codes and written cache lines
    let mut codes: Vec<u16> = Vec::with_capacity(m);
    let mut written_lines: HashSet<usize> = HashSet::new();
    let mut touched_pages: HashSet<usize> = HashSet::new();
    let mut seg_lens: Vec<usize> = Vec::with_capacity(segments.len());

    let mut tape_mask32_hi8 = 0usize;
    let mut tape_mask32_nib4 = 0usize;
    let mut tape_mask16_hi8 = 0usize;
    let mut tape_mask8_hi8 = 0usize;
    let mut pure_lit_q32 = 0usize;
    let mut total_q32 = 0usize;
    let mut pure_lit_q16 = 0usize;
    let mut total_q16 = 0usize;
    let mut pure_lit_q8 = 0usize;
    let mut total_q8 = 0usize;
    let mut max_page_id = 0u16;

    for &(first, last, count) in segments {
        let mut p = first;
        let mut seg_codes: Vec<u16> = Vec::new();
        loop {
            if p > max_page_id { max_page_id = p; }
            let words = if p == last { count as usize } else { page_codes };
            let start = scratch.len() - (usize::from(p) + 1) * page_bytes;
            let raw = &scratch[start..start + words * 2];
            if words > 0 {
                let c0 = start >> 6;
                let c1 = (start + words * 2 - 1) >> 6;
                for c in c0..=c1 { written_lines.insert(c); }
                let p0 = start >> 12;
                let p1 = (start + words * 2 - 1) >> 12;
                for pg in p0..=p1 { touched_pages.insert(pg); }
            }
            for pair in raw.chunks_exact(2) {
                let code = u16::from_le_bytes([pair[0], pair[1]]);
                codes.push(code);
                seg_codes.push(code);
            }
            if p == last { break; }
            p = next_page[usize::from(p)];
        }
        seg_lens.push(seg_codes.len());
        // Quantized encodings per segment (exact streaming framing)
        for ch in seg_codes.chunks(32) {
            total_q32 += 1;
            let dc = ch.iter().filter(|&&c| c >= 256).count();
            if dc == 0 { pure_lit_q32 += 1; }
            tape_mask32_hi8 += 4 + ch.len() + dc;
            tape_mask32_nib4 += 4 + ch.len() + dc.div_ceil(2);
        }
        for ch in seg_codes.chunks(16) {
            total_q16 += 1;
            let dc = ch.iter().filter(|&&c| c >= 256).count();
            if dc == 0 { pure_lit_q16 += 1; }
            tape_mask16_hi8 += 2 + ch.len() + dc;
        }
        for ch in seg_codes.chunks(8) {
            total_q8 += 1;
            let dc = ch.iter().filter(|&&c| c >= 256).count();
            if dc == 0 { pure_lit_q8 += 1; }
            tape_mask8_hi8 += 1 + ch.len() + dc;
        }
    }

    // Code histogram and entropy
    let mut lit_codes = 0usize;
    let mut codes_lt_128 = 0usize;
    let mut codes_256_511 = 0usize;
    let mut codes_512_1023 = 0usize;
    let mut codes_1024_2047 = 0usize;
    let mut codes_2048_4095 = 0usize;
    let mut codes_4096_plus = 0usize;
    let mut max_code_used = 0u16;
    let mut same_code_adj = 0usize;
    let mut tape_uleb128 = 0usize;
    let mut lit_freq = [0usize; 256];
    let mut code_freq: HashMap<u16, usize> = HashMap::new();
    let mut dict_freq: HashMap<u16, usize> = HashMap::new();
    let mut used = vec![false; dict_total];

    let mut d_len_hist = [0usize; 17];
    let mut d_long_cnt = 0usize;
    let mut d_long_bytes = 0usize;
    let mut lit_streak = 0usize;
    let mut lit_runs_sum = 0usize;
    let mut lit_runs_cnt = 0usize;
    let mut prev_code = u16::MAX;
    let mut dict_adj_same_hi = 0usize;

    let mut live_slot_lines_d0 = HashSet::new();
    let mut live_width_lines_d0 = HashSet::new();
    let mut live_long_lines_d0 = HashSet::new();
    let mut live_slot_lines_d1 = HashSet::new();
    let mut live_width_lines_d1 = HashSet::new();
    let mut live_slot_lines_d2 = HashSet::new();

    for &c in &codes {
        if c == prev_code { same_code_adj += 1; }
        if c >= 256 && prev_code >= 256 && prev_code != u16::MAX && (c >> 8) == (prev_code >> 8) {
            dict_adj_same_hi += 1;
        }
        prev_code = c;
        if c > max_code_used { max_code_used = c; }
        *code_freq.entry(c).or_insert(0) += 1;
        if c < 128 { tape_uleb128 += 1; codes_lt_128 += 1; }
        else if c < 16384 { tape_uleb128 += 2; }
        else { tape_uleb128 += 3; }

        let wi = c as usize;
        if wi < dict_total {
            used[wi] = true;
        }
        if c < 256 {
            lit_codes += 1;
            lit_freq[wi] += 1;
            d_len_hist[1] += 1;
            lit_streak += 1;
        } else {
            if lit_streak > 0 {
                lit_runs_sum += lit_streak;
                lit_runs_cnt += 1;
                lit_streak = 0;
            }
            *dict_freq.entry(c).or_insert(0) += 1;
            if c < 512 { codes_256_511 += 1; }
            else if c < 1024 { codes_512_1023 += 1; }
            else if c < 2048 { codes_1024_2047 += 1; }
            else if c < 4096 { codes_2048_4095 += 1; }
            else { codes_4096_plus += 1; }

            let wlen = widths[wi];
            let d_idx = wi - 256;
            live_slot_lines_d0.insert((wi * 16) >> 6);
            live_width_lines_d0.insert(wi >> 6);
            live_slot_lines_d1.insert((d_idx * 16) >> 6);
            live_width_lines_d1.insert(d_idx >> 6);
            live_slot_lines_d2.insert((d_idx * 8) >> 6);

            if wlen == u8::MAX {
                let s = u32::from_le_bytes(slots[wi][..4].try_into().unwrap()) as usize;
                let e = u32::from_le_bytes(slots[wi][4..8].try_into().unwrap()) as usize;
                d_long_cnt += 1;
                d_long_bytes += e - s;
                if e > s {
                    for cl in (s >> 6)..=((e - 1) >> 6) {
                        live_long_lines_d0.insert(cl);
                    }
                }
            } else {
                d_len_hist[wlen as usize] += 1;
            }
        }
    }
    if lit_streak > 0 {
        lit_runs_sum += lit_streak;
        lit_runs_cnt += 1;
    }

    let dict_codes = codes.len() - lit_codes;
    let tape_escape_3b = {
        let min_lit = lit_freq.iter().copied().min().unwrap_or(0);
        lit_codes + min_lit + dict_codes * 3
    };
    // With 16 rarest bytes? Wait: check 1 escape byte covering 256..511 in 2B and rest in 3B
    let tape_escape_2b_hi = {
        let min_lit = lit_freq.iter().copied().min().unwrap_or(0);
        lit_codes + min_lit + codes_256_511 * 2 + (dict_codes - codes_256_511) * 3
    };
    // If max_code < 4352, how many bytes if 1 byte lit (<256, except escape), 2B dict?
    let mut h0_all_bits = 0.0f64;
    let nf = codes.len().max(1) as f64;
    for &cnt in code_freq.values() {
        let p = cnt as f64 / nf;
        h0_all_bits -= p * p.log2();
    }
    let tape_h0_bytes = (h0_all_bits * codes.len() as f64 / 8.0).ceil() as usize;

    let mut h0_dict_bits = 0.0f64;
    let df = dict_codes.max(1) as f64;
    for &cnt in dict_freq.values() {
        let p = cnt as f64 / df;
        h0_dict_bits -= p * p.log2();
    }
    let tape_h0_dict_bytes = (codes.len().div_ceil(8)) + lit_codes + (h0_dict_bits * dict_codes as f64 / 8.0).ceil() as usize;

    // Exact static dictionary stats
    let mut s_len_hist = [0usize; 17];
    let mut s_long_cnt = 0usize;
    let mut s_long_bytes = 0usize;
    let mut s_all_word_bytes = 0usize;
    let mut s_ge8_bytes = 0usize;
    let mut s_ge9_bytes = 0usize;
    let mut s_ge13_bytes = 0usize;
    let mut s_ge5_bytes = 0usize;
    let mut s_ge16_bytes = 0usize;
    let mut s_ge4_bytes = 0usize;
    let mut live_dict_entries = 0usize;
    let mut live_long_entries = 0usize;
    let mut live_long_bytes = 0usize;
    let mut live_ge8_bytes = 0usize;
    let mut live_all_word_bytes = 0usize;
    let mut max_word_len = 0usize;
    let mut dict_D2_dyn_lines_ge8 = 0usize;
    let mut dict_D2_ge8_lines = HashSet::new();
    let mut word_off_d2 = 0usize;
    let mut dict_D5_bytes = 4 * (d_words + 1);
    let mut dict_D5_off_lines = HashSet::new();
    let mut dict_D5_pool_lines = HashSet::new();
    let mut pool_cursor = 0usize;

    let mut code_to_d5: Vec<(usize, usize)> = vec![(0, 0); dict_total];
    let mut code_to_d2_ge8: Vec<(usize, usize)> = vec![(0, 0); dict_total];

    for wi in 256..dict_total {
        let wlen = widths[wi];
        let true_len = if wlen == u8::MAX {
            let s = u32::from_le_bytes(slots[wi][..4].try_into().unwrap()) as usize;
            let e = u32::from_le_bytes(slots[wi][4..8].try_into().unwrap()) as usize;
            s_long_cnt += 1;
            s_long_bytes += e - s;
            if used[wi] { live_long_entries += 1; live_long_bytes += e - s; }
            e - s
        } else {
            s_len_hist[wlen as usize] += 1;
            wlen as usize
        };
        if true_len > max_word_len { max_word_len = true_len; }
        s_all_word_bytes += true_len;
        if true_len >= 4 { s_ge4_bytes += true_len; }
        if true_len >= 5 { s_ge5_bytes += true_len; }
        if true_len >= 8 {
            s_ge8_bytes += true_len;
            code_to_d2_ge8[wi] = (word_off_d2, true_len);
            word_off_d2 += true_len;
            if used[wi] { live_ge8_bytes += true_len; }
        }
        if true_len >= 9 { s_ge9_bytes += true_len; }
        if true_len >= 13 { s_ge13_bytes += true_len; }
        if true_len >= 16 { s_ge16_bytes += true_len; }
        if used[wi] {
            live_dict_entries += 1;
            live_all_word_bytes += true_len;
        }
        code_to_d5[wi] = (pool_cursor, true_len);
        pool_cursor += true_len;
    }
    dict_D5_bytes += s_all_word_bytes;

    // Replay D2 ge8 & D5 cache lines touched during emission
    for &c in &codes {
        if c >= 256 {
            let wi = c as usize;
            let d_idx = wi - 256;
            let (s2, l2) = code_to_d2_ge8[wi];
            if l2 > 0 {
                for cl in (s2 >> 6)..=((s2 + l2 - 1) >> 6) { dict_D2_ge8_lines.insert(cl); }
            }
            let (s5, l5) = code_to_d5[wi];
            dict_D5_off_lines.insert((d_idx * 4) >> 6);
            dict_D5_off_lines.insert(((d_idx + 1) * 4) >> 6);
            if l5 > 0 {
                for cl in (s5 >> 6)..=((s5 + l5 - 1) >> 6) { dict_D5_pool_lines.insert(cl); }
            }
        }
    }
    let _ = &mut dict_D2_dyn_lines_ge8;

    let dead_dict_entries = d_words - live_dict_entries;
    let dead_long_entries = s_long_cnt - live_long_entries;
    let dead_long_bytes = s_long_bytes - live_long_bytes;

    // Dict representation bytes (excl/incl literal 0..256)
    let dict_d0_shipped = 17 * dict_total + long.len();
    let dict_d1_nolits = 17 * d_words + long.len();
    let dict_d2_u64_in7 = 8 * d_words + s_ge8_bytes;
    let dict_d2b_in8_len = 9 * d_words + s_ge9_bytes;
    let dict_d3_live_in7 = 8 * live_dict_entries + live_ge8_bytes;
    let dict_d4_u32_in3 = 4 * d_words + s_ge4_bytes;
    let dict_d5_flat = dict_D5_bytes;
    let dict_d5b_live_flat = 4 * (live_dict_entries + 1) + live_all_word_bytes;
    let dict_d6_in12_len = 13 * d_words + s_ge13_bytes;
    let dict_d7_in15_nolits = 16 * d_words + s_ge16_bytes;
    let dict_d8_in4_len = 5 * d_words + s_ge5_bytes;
    let dict_d9_live_in16 = 17 * live_dict_entries + live_long_bytes;

    let tape_mask32_nib4_eff = if max_code_used < 4352 { tape_mask32_nib4 } else { tape_mask32_hi8 };

    let mut g = LOG.lock().unwrap();
    let Some(l) = g.as_mut() else { return };
    let seq = l.block_seq;
    l.block_seq += 1;
    let ps = l.pending_pre.take().unwrap_or_default();

    let d0_live_lines = live_slot_lines_d0.len() + live_width_lines_d0.len() + live_long_lines_d0.len();
    let d1_live_lines = live_slot_lines_d1.len() + live_width_lines_d1.len() + live_long_lines_d0.len();
    let d2_live_lines = live_slot_lines_d2.len() + dict_D2_ge8_lines.len();
    let d5_live_lines = dict_D5_off_lines.len() + dict_D5_pool_lines.len();

    let s_hist_str = s_len_hist.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let d_hist_str = d_len_hist.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");

    let line = format!(
        concat!(
            "{{\"corpus\":\"{}\",\"seq\":{},\"route\":\"{}\",\"n\":{},\"m\":{},\"bits\":{},\"final_len\":{},",
            "\"max_pages\":{},\"num_pages\":{},\"max_page_id\":{},\"segments\":{},\"next_page_len\":{},\"next_page_cap\":{},",
            "\"scratch_len\":{},\"scratch_cap\":{},\"written_lines\":{},\"touched_os_pages\":{},\"tail_waste\":{},\"slack_pages\":{},",
            "\"total_codes\":{},\"lit_codes\":{},\"codes_lt_128\":{},\"c256_511\":{},\"c512_1023\":{},\"c1024_2047\":{},\"c2048_4095\":{},\"c4096p\":{},",
            "\"max_code\":{},\"same_code_adj\":{},\"dict_adj_same_hi\":{},",
            "\"pure_lit_q32\":{},\"total_q32\":{},\"pure_lit_q16\":{},\"total_q16\":{},\"pure_lit_q8\":{},\"total_q8\":{},",
            "\"lit_runs_sum\":{},\"lit_runs_cnt\":{},",
            "\"tape_u16\":{},\"tape_mask32_hi8\":{},\"tape_mask32_nib4\":{},\"tape_mask32_nib4_eff\":{},",
            "\"tape_mask16_hi8\":{},\"tape_mask8_hi8\":{},\"tape_uleb128\":{},\"tape_esc3\":{},\"tape_esc2_hi\":{},",
            "\"tape_h0\":{},\"tape_h0_dict\":{},",
            "\"dict_total\":{},\"d_words\":{},\"live_d\":{},\"dead_d\":{},\"s_long_cnt\":{},\"s_long_bytes\":{},\"live_long_cnt\":{},\"live_long_bytes\":{},\"dead_long_cnt\":{},\"dead_long_bytes\":{},",
            "\"max_word_len\":{},\"s_all_word_bytes\":{},\"s_ge8_bytes\":{},\"d_long_cnt\":{},\"d_long_bytes\":{},",
            "\"slots_cap\":{},\"widths_cap\":{},\"long_cap\":{},\"long_len\":{},",
            "\"d0_bytes\":{},\"d1_bytes\":{},\"d2_bytes\":{},\"d2b_bytes\":{},\"d3_bytes\":{},\"d4_bytes\":{},\"d5_bytes\":{},\"d5b_bytes\":{},\"d6_bytes\":{},\"d7_bytes\":{},\"d8_bytes\":{},\"d9_bytes\":{},",
            "\"d0_live_lines\":{},\"d1_live_lines\":{},\"d2_live_lines\":{},\"d5_live_lines\":{},",
            "\"s_len_hist\":[{}],\"d_len_hist\":[{}],",
            "\"ns\":{},\"strips_cap\":{},\"strip_fits_20_18_18\":{},\"strip_fits_20_19_17\":{},\"max_from\":{},\"max_to\":{},\"max_w\":{},",
            "\"edges_len\":{},\"edges_cap\":{},\"edges_need\":{},\"rle_meta_aa\":{},\"rle_meta_suf\":{},\"rle_meta_int\":{},\"lit_one_bytes\":{},",
            "\"outq_chunks\":{},\"outq_in_out\":{},\"outq_tail_waste\":{},\"outq_next\":{},\"outq_cuts\":{},\"outq_ovf\":{},",
            "\"rle_hits\":{},\"rle_saved_codes\":{},\"rle_added_codes\":{},\"rle_added_long_bytes\":{}}}"
        ),
        l.corpus, seq, route, n, m, bits, final_len,
        max_pages, num_pages, max_page_id, segments.len(), next_page.len(), next_page_cap,
        scratch.len(), scratch_cap, written_lines.len(), touched_pages.len(),
        (num_pages * page_bytes) as i64 - (codes.len() * 2) as i64,
        max_pages.saturating_sub(num_pages),
        codes.len(), lit_codes, codes_lt_128, codes_256_511, codes_512_1023, codes_1024_2047, codes_2048_4095, codes_4096_plus,
        max_code_used, same_code_adj, dict_adj_same_hi,
        pure_lit_q32, total_q32, pure_lit_q16, total_q16, pure_lit_q8, total_q8,
        lit_runs_sum, lit_runs_cnt,
        codes.len() * 2, tape_mask32_hi8, tape_mask32_nib4, tape_mask32_nib4_eff,
        tape_mask16_hi8, tape_mask8_hi8, tape_uleb128, tape_escape_3b, tape_escape_2b_hi,
        tape_h0_bytes, tape_h0_dict_bytes,
        dict_total, d_words, live_dict_entries, dead_dict_entries, s_long_cnt, s_long_bytes, live_long_entries, live_long_bytes, dead_long_entries, dead_long_bytes,
        max_word_len, s_all_word_bytes, s_ge8_bytes, d_long_cnt, d_long_bytes,
        slots_cap * 16, widths_cap, long_cap, long.len(),
        dict_d0_shipped, dict_d1_nolits, dict_d2_u64_in7, dict_d2b_in8_len, dict_d3_live_in7, dict_d4_u32_in3, dict_d5_flat, dict_d5b_live_flat, dict_d6_in12_len, dict_d7_in15_nolits, dict_d8_in4_len, dict_d9_live_in16,
        d0_live_lines, d1_live_lines, d2_live_lines, d5_live_lines,
        s_hist_str, d_hist_str,
        ps.ns, ps.strips_cap_bytes, ps.strip_fits_20_18_18, ps.strip_fits_20_19_17, ps.max_from, ps.max_to, ps.max_w,
        ps.edges_len_bytes, ps.edges_cap_bytes, ps.edges_need_words, ps.rle_meta_aa, ps.rle_meta_suf, ps.rle_meta_int, ps.lit_one_bytes,
        ps.outq_chunks, ps.outq_in_out, ps.outq_tail_waste, ps.outq_next_bytes, ps.outq_cuts_bytes, ps.outq_ovf_bytes,
        ps.rle_hits, ps.rle_saved_codes, ps.rle_added_codes, ps.rle_added_long_bytes,
    );
    l.lines.push(line);
}
'''
(EXP / "src/mat_obs.rs").write_text(obs)

# 2. Wire module in src/lib.rs
patch("src/lib.rs", "mod magic_avx2;", "mod magic_avx2;\npub mod mat_obs;")

# 3. Hook src/open/out_tail_tour/program.rs
patch(
    "src/open/out_tail_tour/program.rs",
    """        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {""",
    """        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {""",
)
patch(
    "src/open/out_tail_tour/program.rs",
    """        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;""",
    """        let _num_pages = self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        crate::mat_obs::set_rle_edit(
            o.rle_meta.hits.len(),
            codes,
            self.widths.len().saturating_sub(codes),
            self.long.len().saturating_sub(spelled),
        );
        crate::mat_obs::record_program(
            "program",
            n,
            m,
            bits,
            end,
            pages,
            _num_pages,
            PAGE_CODES,
            U16_PAGE_BYTES,
            scratch,
            scratch.capacity(),
            &self.segments,
            &self.arena.next_page,
            self.arena.next_page.capacity(),
            &self.slots,
            self.slots.capacity(),
            &self.widths,
            self.widths.capacity(),
            &self.long,
            self.long.capacity(),
        );""",
)
patch(
    "src/open/out_tail_tour/program.rs",
    """        scratch: &mut Vec<u8>,
    ) -> Option<()> {""",
    """        scratch: &mut Vec<u8>,
    ) -> Option<usize> {""",
)
patch(
    "src/open/out_tail_tour/program.rs",
    """        let (path, _, head, tail, used) = self
            .arena
            .chase_pages(links, root, bits, stop, end, max_pages, scratch)?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())""",
    """        let (path, np, head, tail, used) = self
            .arena
            .chase_pages(links, root, bits, stop, end, max_pages, scratch)?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(np)""",
)

# 4. Hook src/open/outq.rs to expose read-only stats helpers
patch(
    "src/open/outq.rs",
    """pub(super) struct Spill {
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,""",
    """pub(super) struct Spill {
    pub(crate) next: Vec<u32>,
    pub(crate) ovf: Vec<u8>,
    pub(crate) cuts: Vec<[u32; 256]>,""",
)
patch(
    "src/open/outq.rs",
    """    #[cfg(feature = "out-scratch-flat")]
    used_chunks: u32,""",
    """    #[cfg(feature = "out-scratch-flat")]
    pub(crate) used_chunks: u32,""",
)
patch(
    "src/open/outq.rs",
    """pub(super) struct Heads {
    heads: [u32; 256],
    in_out: u32,""",
    """pub(super) struct Heads {
    heads: [u32; 256],
    pub(crate) in_out: u32,""",
)

# 5. Expose r.lit/r.one len helper in src/runs/ranks.rs
patch(
    "src/runs/ranks.rs",
    """#[derive(Default)]\npub struct Ranks {""",
    """impl Ranks {\n    pub(crate) fn bitmap_bytes(&self) -> usize { (self.lit.len() + self.one.len()) * 8 }\n}\n#[derive(Default)]\npub struct Ranks {""",
)

# 6. Hook src/open.rs construct_ranks
patch(
    "src/open.rs",
    """        wire_fwd_edges::<CHUNK, STRIDE>(
            out,
            &r.queues.spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            false,
            &mut self.edges,
            &mut self.extra,
            &mut self.rle_meta,
        );
        Some((stats, r.mark, bits))""",
    """        wire_fwd_edges::<CHUNK, STRIDE>(
            out,
            &r.queues.spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            false,
            &mut self.edges,
            &mut self.extra,
            &mut self.rle_meta,
        );
        let (mut f20_18_18, mut f20_19_17, mut mf, mut mt, mut mw) = (0usize, 0usize, 0u32, 0u32, 0u32);
        for sw in r.strips.chunks_exact(3) {
            let (from, to, w) = (sw[0], sw[1], sw[2] >> 8);
            if from > mf { mf = from; }
            if to > mt { mt = to; }
            if w > mw { mw = w; }
            if from < (1 << 20) && to < (1 << 18) && w < (1 << 18) { f20_18_18 += 1; }
            if from < (1 << 20) && to < (1 << 19) && w < (1 << 17) { f20_19_17 += 1; }
        }
        crate::mat_obs::set_pre(crate::mat_obs::PreStats {
            ns,
            strips_cap_bytes: r.strips.capacity() * 4,
            strip_fits_20_18_18: f20_18_18,
            strip_fits_20_19_17: f20_19_17,
            max_from: mf,
            max_to: mt,
            max_w: mw,
            edges_len_bytes: self.edges.len() * 4,
            edges_cap_bytes: self.edges.capacity() * 4,
            edges_need_words: need,
            rle_meta_aa: self.rle_meta.aa_bands.len(),
            rle_meta_suf: self.rle_meta.suffix_bands.len(),
            rle_meta_int: self.rle_meta.interior_bands.len(),
            lit_one_bytes: r.bitmap_bytes(),
            outq_chunks: heads.used_chunks,
            outq_in_out: heads.in_out,
            outq_tail_waste: (heads.used_chunks as i64) * 2048 - (m as i64) * 2,
            outq_next_bytes: r.queues.spill.next.len() * 4,
            outq_cuts_bytes: r.queues.spill.cuts.len() * 1024,
            outq_ovf_bytes: r.queues.spill.ovf.len(),
            ..Default::default()
        });
        Some((stats, r.mark, bits))""",
)

# 7. Hook fallback paths in src/placed/contiguous.rs
patch(
    "src/placed/contiguous.rs",
    """        self.syms = b.syms;
        Some(Plan {
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        })""",
    """        let _route = if buf.settled_crc.is_some() { "settled" } else if s.inverse.reads_runs() && runs::takes_runs_compact(&b) { "fallback_runs" } else { "fallback_mtf" };
        crate::mat_obs::record_fallback(_route, b.max_len, len, buf.pre.len(), buf.pre.capacity(), buf.runs.len(), buf.runs.capacity());
        self.syms = b.syms;
        Some(Plan {
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        })""",
)

print("Census hooks applied cleanly to", EXP)
