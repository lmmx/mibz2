"""Applies read-only census instrumentation to a scratch copy of src/ (INST).
Zero changes to the git repo's src/. Writes sm_census.rs and patches 5 files in INST/src/.
"""
import os, sys, shutil
from pathlib import Path

INST = Path(sys.argv[1])
SRC = INST / "src"

SM_CENSUS_RS = r'''//! Scratch-materialization census recorder (scratch copy only; not in repo src/).
use std::collections::HashMap;
use std::sync::Mutex;

pub static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    pub static CUR: std::cell::RefCell<CurBlock> = std::cell::RefCell::new(CurBlock::default());
}

#[derive(Default, Clone)]
pub struct CurBlock {
    pub syms_len: usize,
    pub pos256_len: usize,
    pub max_len: usize,
    pub n: usize,
    pub m: usize,
    pub ns: usize,
    pub runs: usize,
    pub active_bytes: usize,
    pub lit_one_bytes: usize,
    pub strips_cap_bytes: usize,
    pub q_dst_len: usize,
    pub q_dst_cap: usize,
    pub q_free_offset_1008: usize,
    pub q_chunks_1008: usize,
    pub q_free_offset_504: usize,
    pub q_free_offset_252: usize,
    pub q_free_offset_126: usize,
    pub q_free_offset_63: usize,
    pub q_free_offset_32: usize,
    pub q_next_bytes_1008: usize,
    pub q_next_bytes_252: usize,
    pub q_next_bytes_126: usize,
    pub q_cuts_bytes: usize,
    pub q_delta_le127: usize,
    pub q_delta_le254: usize,
    pub q_delta_le4095: usize,
    pub q_delta_gt4095: usize,
    pub q_delta_u8_esc_bytes: usize,
    pub q_delta_uleb_bytes: usize,
    pub q_ranks_total: usize,
    pub q_max_byte_len: usize,
    pub q_bytes_le16: usize,
    pub q_bytes_le64: usize,
    pub q_bytes_le256: usize,
    pub q_bytes_gt256: usize,
    // M3 FlatSlice & nodes
    pub edges_len: usize,
    pub edges_cap: usize,
    pub edges_need: usize,
    pub nodes_most: usize,
    pub nodes_actual: usize,
    pub tape_limit: usize,
    pub tape_stop: usize,
    pub tape_num_puts: usize,
    pub tape_copies_gt16: usize,
    pub tape_surviving_bytes: usize,
    pub tape_unique_surviving_bytes: usize,
    pub tape_max_word_len: usize,
    pub long_tbl_hits: usize,
    pub long_tbl_coll: usize,
    pub long_tbl_missed_dup: usize,
    pub long_tbl_missed_dup_bytes: usize,
    // rle_meta
    pub rle_meta_bytes: usize,
    pub rle_hits: usize,
    pub rle_edit_added_long_bytes: usize,
    pub rle_edit_added_codes: usize,
    pub rle_pre_long_len: usize,
    pub rle_post_long_len: usize,
    pub rle_edit_ok: bool,
    // M1 & M2 Program
    pub captured: bool,
    pub edited_len: usize,
    pub prog_m_codes: usize,
    pub prog_pages_256: usize,
    pub prog_pages_1024: usize,
    pub prog_segs: usize,
    pub prog_next_page_bytes: usize,
    pub prog_slack_bytes_256: usize,
    pub prog_tail_waste_256: usize,
    pub prog_tail_waste_1024: usize,
    pub prog_scratch_len: usize,
    pub prog_scratch_cap: usize,
    pub c_lit: usize,
    pub c_256_511: usize,
    pub c_512_1023: usize,
    pub c_1024_2047: usize,
    pub c_2048_4095: usize,
    pub c_4096_8191: usize,
    pub c_ge_8192: usize,
    pub max_code: usize,
    pub esc255_bytes: usize,
    pub esc240_bytes: usize,
    pub esc224_bytes: usize,
    pub esc192_bytes: usize,
    pub utf8_128_bytes: usize,
    pub mask16_bytes: usize,
    pub mask32_bytes: usize,
    pub mask64_bytes: usize,
    pub mask16_all_lit: usize,
    pub mask16_groups: usize,
    pub mask32_all_lit: usize,
    pub mask32_groups: usize,
    pub top240_bytes: usize,
    pub adj_eq: usize,
    pub h0_bits: f64,
    // M2 Dictionary
    pub dict_codes: usize,
    pub dict_dead_words: usize,
    pub dict_short_bytes: usize,
    pub dict_used_short_bytes: usize,
    pub dict_long_count: usize,
    pub dict_long_bytes_sum: usize,
    pub dict_long_slab_len: usize,
    pub dict_long_slab_cap: usize,
    pub dict_long_dup_bytes: usize,
    pub dict_long_dead_bytes: usize,
    pub dict_long_prefix_saved: usize,
    pub dict_len_hist: [usize; 10], // 0,1,2-4,5-8,9-12,13-16,17-32,33-64,65-256,>256
    pub dict_weighted_lit_visits: usize,
    pub dict_weighted_short_visits: usize,
    pub dict_weighted_long_visits: usize,
    pub dict_weighted_short_bytes: usize,
    pub dict_weighted_long_bytes: usize,
    pub dict_m2b_bytes: usize,
    pub dict_m2b_used_bytes: usize,
    pub dict_inline8_bytes: usize,
    pub dict_inline16_cap_bytes: usize,
    pub dict_widths_cap_bytes: usize,
    // fallback / buffer info
    pub route: &'static str,
    pub ll_len: usize,
    pub ll_cap: usize,
    pub runs_len: usize,
    pub runs_cap: usize,
    pub pre_len: usize,
    pub pre_cap: usize,
}

impl CurBlock {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn flush(&mut self) {
        if !ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
            self.reset();
            return;
        }
        let s = format!(
            "{{\"route\":\"{}\",\"max_len\":{},\"n\":{},\"m\":{},\"ns\":{},\"runs\":{},\"syms_len\":{},\"pos256\":{},\
\"active_b\":{},\"lit_one_b\":{},\"strips_cap_b\":{},\"q_dst_len\":{},\"q_dst_cap\":{},\
\"q_fo_1008\":{},\"q_fo_504\":{},\"q_fo_252\":{},\"q_fo_126\":{},\"q_fo_63\":{},\"q_fo_32\":{},\
\"q_ch_1008\":{},\"q_next_1008\":{},\"q_next_252\":{},\"q_next_126\":{},\"q_cuts_b\":{},\
\"q_dle127\":{},\"q_dle254\":{},\"q_dle4095\":{},\"q_dgt4095\":{},\"q_du8_esc\":{},\"q_duleb\":{},\"q_ranks\":{},\
\"q_max_blen\":{},\"q_ble16\":{},\"q_ble64\":{},\"q_ble256\":{},\"q_bgt256\":{},\
\"edges_len\":{},\"edges_cap\":{},\"edges_need\":{},\"nodes_most\":{},\"nodes_act\":{},\
\"tape_lim\":{},\"tape_stop\":{},\"tape_puts\":{},\"tape_cp16\":{},\"tape_surv\":{},\"tape_usurv\":{},\"tape_maxw\":{},\
\"lt_hits\":{},\"lt_coll\":{},\"lt_mdup\":{},\"lt_mdupb\":{},\
\"rle_mb\":{},\"rle_hits\":{},\"rle_add_lb\":{},\"rle_add_c\":{},\"rle_pre_l\":{},\"rle_post_l\":{},\"rle_ok\":{},\
\"cap\":{},\"ed_len\":{},\"pm\":{},\"pp256\":{},\"pp1024\":{},\"psegs\":{},\"pnp_b\":{},\"psl256\":{},\"ptw256\":{},\"ptw1024\":{},\"pscr_l\":{},\"pscr_c\":{},\
\"c_lit\":{},\"c_256\":{},\"c_512\":{},\"c_1024\":{},\"c_2048\":{},\"c_4096\":{},\"c_ge8192\":{},\"c_max\":{},\
\"e255\":{},\"e240\":{},\"e224\":{},\"e192\":{},\"u8_128\":{},\"m16\":{},\"m32\":{},\"m64\":{},\"m16_al\":{},\"m16_g\":{},\"m32_al\":{},\"m32_g\":{},\"t240\":{},\"adj_eq\":{},\"h0\":{:.4},\
\"dc\":{},\"ddead\":{},\"dsb\":{},\"dusb\":{},\"dlc\":{},\"dlbs\":{},\"dll\":{},\"dlcap\":{},\"dldup\":{},\"dldead\":{},\"dlpref\":{},\
\"dlh\":{:?},\"dwlv\":{},\"dwsv\":{},\"dwlongv\":{},\"dwsb\":{},\"dwlb\":{},\"dm2b\":{},\"dm2bu\":{},\"di8\":{},\"di16c\":{},\"dwc\":{},\
\"ll_l\":{},\"ll_c\":{},\"rr_l\":{},\"rr_c\":{},\"pre_l\":{},\"pre_c\":{}}}",
            self.route, self.max_len, self.n, self.m, self.ns, self.runs, self.syms_len, self.pos256_len,
            self.active_bytes, self.lit_one_bytes, self.strips_cap_bytes, self.q_dst_len, self.q_dst_cap,
            self.q_free_offset_1008, self.q_free_offset_504, self.q_free_offset_252, self.q_free_offset_126, self.q_free_offset_63, self.q_free_offset_32,
            self.q_chunks_1008, self.q_next_bytes_1008, self.q_next_bytes_252, self.q_next_bytes_126, self.q_cuts_bytes,
            self.q_delta_le127, self.q_delta_le254, self.q_delta_le4095, self.q_delta_gt4095, self.q_delta_u8_esc_bytes, self.q_delta_uleb_bytes, self.q_ranks_total,
            self.q_max_byte_len, self.q_bytes_le16, self.q_bytes_le64, self.q_bytes_le256, self.q_bytes_gt256,
            self.edges_len, self.edges_cap, self.edges_need, self.nodes_most, self.nodes_actual,
            self.tape_limit, self.tape_stop, self.tape_num_puts, self.tape_copies_gt16, self.tape_surviving_bytes, self.tape_unique_surviving_bytes, self.tape_max_word_len,
            self.long_tbl_hits, self.long_tbl_coll, self.long_tbl_missed_dup, self.long_tbl_missed_dup_bytes,
            self.rle_meta_bytes, self.rle_hits, self.rle_edit_added_long_bytes, self.rle_edit_added_codes, self.rle_pre_long_len, self.rle_post_long_len, self.rle_edit_ok,
            self.captured, self.edited_len, self.prog_m_codes, self.prog_pages_256, self.prog_pages_1024, self.prog_segs, self.prog_next_page_bytes, self.prog_slack_bytes_256, self.prog_tail_waste_256, self.prog_tail_waste_1024, self.prog_scratch_len, self.prog_scratch_cap,
            self.c_lit, self.c_256_511, self.c_512_1023, self.c_1024_2047, self.c_2048_4095, self.c_4096_8191, self.c_ge_8192, self.max_code,
            self.esc255_bytes, self.esc240_bytes, self.esc224_bytes, self.esc192_bytes, self.utf8_128_bytes, self.mask16_bytes, self.mask32_bytes, self.mask64_bytes, self.mask16_all_lit, self.mask16_groups, self.mask32_all_lit, self.mask32_groups, self.top240_bytes, self.adj_eq, self.h0_bits,
            self.dict_codes, self.dict_dead_words, self.dict_short_bytes, self.dict_used_short_bytes, self.dict_long_count, self.dict_long_bytes_sum, self.dict_long_slab_len, self.dict_long_slab_cap, self.dict_long_dup_bytes, self.dict_long_dead_bytes, self.dict_long_prefix_saved,
            self.dict_len_hist, self.dict_weighted_lit_visits, self.dict_weighted_short_visits, self.dict_weighted_long_visits, self.dict_weighted_short_bytes, self.dict_weighted_long_bytes, self.dict_m2b_bytes, self.dict_m2b_used_bytes, self.dict_inline8_bytes, self.dict_inline16_cap_bytes, self.dict_widths_cap_bytes,
            self.ll_len, self.ll_cap, self.runs_len, self.runs_cap, self.pre_len, self.pre_cap
        );
        LOG.lock().unwrap().push(s);
        self.reset();
    }
}

pub fn take_logs() -> Vec<String> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

pub fn analyze_program(
    seg_codes: &[Vec<u16>],
    pages_256: usize,
    scratch_len: usize,
    scratch_cap: usize,
    slots: &[[u8; 16]],
    widths: &[u8],
    long: &[u8],
) {
    if !ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let mut freq = vec![0usize; widths.len()];
    let mut c_lit = 0usize;
    let (mut c_256, mut c_512, mut c_1024, mut c_2048, mut c_4096, mut c_ge8192) = (0,0,0,0,0,0);
    let mut max_code = 0usize;
    let (mut esc255, mut esc240, mut esc224, mut esc192, mut utf8_128) = (0,0,0,0,0);
    let (mut m16, mut m32, mut m64) = (0,0,0);
    let (mut m16_al, mut m16_g, mut m32_al, mut m32_g) = (0,0,0,0);
    let mut adj_eq = 0usize;
    let mut total_codes = 0usize;
    let mut pages_1024 = 0usize;
    let mut w_lit_v = 0usize;
    let mut w_short_v = 0usize;
    let mut w_long_v = 0usize;
    let mut w_short_b = 0usize;
    let mut w_long_b = 0usize;

    for seg in seg_codes {
        let slen = seg.len();
        total_codes += slen;
        pages_1024 += slen.div_ceil(1024);
        let mut prev = u32::MAX;
        for &c in seg {
            let cu = c as usize;
            if cu < freq.len() { freq[cu] += 1; }
            if cu > max_code { max_code = cu; }
            if (cu as u32) == prev { adj_eq += 1; }
            prev = cu as u32;
            if cu < 256 { c_lit += 1; w_lit_v += 1; }
            else if cu < 512 { c_256 += 1; }
            else if cu < 1024 { c_512 += 1; }
            else if cu < 2048 { c_1024 += 1; }
            else if cu < 4096 { c_2048 += 1; }
            else if cu < 8192 { c_4096 += 1; }
            else { c_ge8192 += 1; }

            if cu >= 256 && cu < widths.len() {
                let lw = widths[cu];
                if lw == 255 {
                    let s0 = u32::from_le_bytes(slots[cu][0..4].try_into().unwrap()) as usize;
                    let s1 = u32::from_le_bytes(slots[cu][4..8].try_into().unwrap()) as usize;
                    w_long_v += 1;
                    w_long_b += s1.saturating_sub(s0);
                } else {
                    w_short_v += 1;
                    w_short_b += lw as usize;
                }
            }

            esc255 += if cu < 255 { 1 } else { 3 };
            esc240 += if cu < 240 { 1 } else if cu < 240 + 15*256 { 2 } else { 3 };
            esc224 += if cu < 224 { 1 } else if cu < 224 + 31*256 { 2 } else { 3 };
            esc192 += if cu < 192 { 1 } else if cu < 192 + 63*256 { 2 } else { 3 };
            utf8_128 += if cu < 128 { 1 } else if cu < 16384 { 2 } else { 3 };
        }
        // bitmap-tagged group sizes (G=16, 32, 64) within each segment
        for chunk in seg.chunks(16) {
            let wide = chunk.iter().filter(|&&c| c >= 256).count();
            m16_g += 1;
            if wide == 0 { m16_al += 1; }
            // mask u16 (2B) + low u8[len] + wide high u8 (works for all codes < 65536!)
            m16 += 2 + chunk.len() + wide;
        }
        for chunk in seg.chunks(32) {
            let wide = chunk.iter().filter(|&&c| c >= 256).count();
            m32_g += 1;
            if wide == 0 { m32_al += 1; }
            m32 += 4 + chunk.len() + wide;
        }
        for chunk in seg.chunks(64) {
            let wide = chunk.iter().filter(|&&c| c >= 256).count();
            m64 += 8 + chunk.len() + wide;
        }
    }

    let mut freqs_sorted: Vec<usize> = freq.iter().copied().filter(|&f| f > 0).collect();
    freqs_sorted.sort_unstable_by(|a, b| b.cmp(a));
    let top240_hits: usize = freqs_sorted.iter().take(240).sum();
    let top240_bytes = top240_hits + (total_codes - top240_hits) * 2;
    let mut h0 = 0.0f64;
    if total_codes > 0 {
        let tot = total_codes as f64;
        for &f in &freqs_sorted {
            let p = (f as f64) / tot;
            h0 -= p * p.log2();
        }
    }

    // Dictionary M2 analysis
    let mut ddead = 0usize;
    let mut dsb = 0usize;
    let mut dusb = 0usize;
    let mut dlc = 0usize;
    let mut dlbs = 0usize;
    let mut dldup = 0usize;
    let mut dldead = 0usize;
    let mut dlpref = 0usize;
    let mut hist = [0usize; 10];
    let mut seen_long: HashMap<&[u8], usize> = HashMap::new();
    let mut prev_long: &[u8] = &[];
    let mut over8_bytes = 0usize;

    for w in 256..widths.len() {
        let used = freq[w] > 0;
        if !used { ddead += 1; }
        let lw = widths[w];
        if lw == 255 {
            dlc += 1;
            let s0 = u32::from_le_bytes(slots[w][0..4].try_into().unwrap()) as usize;
            let s1 = u32::from_le_bytes(slots[w][4..8].try_into().unwrap()) as usize;
            let bytes = &long[s0..s1];
            let bl = bytes.len();
            dlbs += bl;
            if !used { dldead += bl; }
            if seen_long.contains_key(bytes) {
                dldup += bl;
            } else {
                seen_long.insert(bytes, w);
                let lcp = prev_long.iter().zip(bytes.iter()).take_while(|(a, b)| a == b).count();
                dlpref += lcp.min(255);
                prev_long = bytes;
            }
            if bl <= 32 { hist[6] += 1; }
            else if bl <= 64 { hist[7] += 1; }
            else if bl <= 256 { hist[8] += 1; }
            else { hist[9] += 1; }
        } else {
            let bl = lw as usize;
            dsb += bl;
            if used { dusb += bl; }
            if bl > 8 { over8_bytes += bl; }
            if bl == 0 { hist[0] += 1; }
            else if bl == 1 { hist[1] += 1; }
            else if bl <= 4 { hist[2] += 1; }
            else if bl <= 8 { hist[3] += 1; }
            else if bl <= 12 { hist[4] += 1; }
            else { hist[5] += 1; }
        }
    }
    let dwords = widths.len().saturating_sub(256);
    let dused_words = dwords.saturating_sub(ddead);
    let dm2b = dwords * 4 + dsb + long.len() + 16;
    let dm2bu = dused_words * 4 + dusb + dlbs.saturating_sub(dldup + dldead) + 16;
    let di8 = widths.len() * 9 + over8_bytes + long.len();

    CUR.with(|c| {
        let mut x = c.borrow_mut();
        x.captured = true;
        x.prog_m_codes = total_codes;
        x.prog_pages_256 = pages_256;
        x.prog_pages_1024 = pages_1024;
        x.prog_segs = seg_codes.len();
        x.prog_next_page_bytes = pages_256 * 2;
        let max_pages = total_codes / 256 + 96 + 2;
        x.prog_slack_bytes_256 = (max_pages * 512).saturating_sub(total_codes * 2);
        x.prog_tail_waste_256 = (pages_256 * 512).saturating_sub(total_codes * 2);
        x.prog_tail_waste_1024 = (pages_1024 * 2048).saturating_sub(total_codes * 2);
        x.prog_scratch_len = scratch_len;
        x.prog_scratch_cap = scratch_cap;
        x.c_lit = c_lit;
        x.c_256_511 = c_256;
        x.c_512_1023 = c_512;
        x.c_1024_2047 = c_1024;
        x.c_2048_4095 = c_2048;
        x.c_4096_8191 = c_4096;
        x.c_ge_8192 = c_ge8192;
        x.max_code = max_code;
        x.esc255_bytes = esc255;
        x.esc240_bytes = esc240;
        x.esc224_bytes = esc224;
        x.esc192_bytes = esc192;
        x.utf8_128_bytes = utf8_128;
        x.mask16_bytes = m16;
        x.mask32_bytes = m32;
        x.mask64_bytes = m64;
        x.mask16_all_lit = m16_al;
        x.mask16_groups = m16_g;
        x.mask32_all_lit = m32_al;
        x.mask32_groups = m32_g;
        x.top240_bytes = top240_bytes;
        x.adj_eq = adj_eq;
        x.h0_bits = h0;
        x.dict_codes = widths.len();
        x.dict_dead_words = ddead;
        x.dict_short_bytes = dsb;
        x.dict_used_short_bytes = dusb;
        x.dict_long_count = dlc;
        x.dict_long_bytes_sum = dlbs;
        x.dict_long_slab_len = long.len();
        x.dict_long_slab_cap = long.capacity();
        x.dict_long_dup_bytes = dldup;
        x.dict_long_dead_bytes = dldead;
        x.dict_long_prefix_saved = dlpref;
        x.dict_len_hist = hist;
        x.dict_weighted_lit_visits = w_lit_v;
        x.dict_weighted_short_visits = w_short_v;
        x.dict_weighted_long_visits = w_long_v;
        x.dict_weighted_short_bytes = w_short_b;
        x.dict_weighted_long_bytes = w_long_b;
        x.dict_m2b_bytes = dm2b;
        x.dict_m2b_used_bytes = dm2bu;
        x.dict_inline8_bytes = di8;
        x.dict_inline16_cap_bytes = slots.len(); // caller fills cap below
        x.dict_widths_cap_bytes = widths.len();
    });
}
'''

(SRC / "sm_census.rs").write_text(SM_CENSUS_RS)

def patch_file(rel, replacements):
    p = SRC / rel
    text = p.read_text()
    for old, new in replacements:
        assert text.count(old) == 1, f"{rel}: expected 1 match for {old!r}, got {text.count(old)}"
        text = text.replace(old, new, 1)
    p.write_text(text)

# 1. src/lib.rs: expose sm_census and a helper to run census via Decoder::plan
patch_file("lib.rs", [
    ("pub mod crc;", "pub mod crc;\npub mod sm_census;"),
])

# 2. src/open/out_tail_tour/program.rs: analyze captured program
patch_file("open/out_tail_tour/program.rs", [
    (
        "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
        """        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
            let mut segs = Vec::with_capacity(self.segments.len());
            let mut tot_pages = 0usize;
            for &(first, last, count) in &self.segments {
                let mut sc = Vec::new();
                let mut p = first;
                loop {
                    tot_pages += 1;
                    let words = if p == last { count as usize } else { PAGE_CODES };
                    let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    let raw = &scratch[start..start + words * 2];
                    for pair in raw.chunks_exact(2) {
                        sc.push(u16::from_le_bytes([pair[0], pair[1]]));
                    }
                    if p == last { break; }
                    p = self.arena.next_page[usize::from(p)];
                }
                segs.push(sc);
            }
            crate::sm_census::analyze_program(
                &segs, tot_pages, scratch.len(), scratch.capacity(),
                &o.inline16, &o.lens, &o.spelling,
            );
            crate::sm_census::CUR.with(|c| {
                let mut x = c.borrow_mut();
                x.edited_len = end;
                x.dict_inline16_cap_bytes = o.inline16.capacity() * 16;
                x.dict_widths_cap_bytes = o.lens.capacity();
            });
        }""",
    ),
])

# 3. src/open/endpoint/out_scratch_flat.rs: FlatSlice stats & long_table collisions
patch_file("open/endpoint/out_scratch_flat.rs", [
    (
        """struct FlatSlice<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}""",
        """struct FlatSlice<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
    puts: usize,
    copies_gt16: usize,
    max_wlen: usize,
}""",
    ),
    (
        """        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
        })""",
        """        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
            puts: 0,
            copies_gt16: 0,
            max_wlen: 1,
        })""",
    ),
    (
        """        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }""",
        """        self.puts += 1;
        if len > self.max_wlen { self.max_wlen = len; }
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.copies_gt16 += 1;
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }""",
    ),
    (
        """        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;""",
        """        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let sm_nodes_act = e.nodes as usize;
        let tape = e.tape;
        let mut sm_surv = 0usize;
        let mut sm_usurv = 0usize;
        let mut sm_lt_hits = 0usize;
        let mut sm_lt_coll = 0usize;
        let mut sm_lt_mdup = 0usize;
        let mut sm_lt_mdupb = 0usize;
        let mut sm_seen_ptrs = std::collections::HashSet::new();
        let mut sm_seen_longs: std::collections::HashMap<Vec<u8>, ()> = std::collections::HashMap::new();""",
    ),
    (
        """                let (p, wlen) = tape.get(node_word);
                if collect_meta {""",
        """                let (p, wlen) = tape.get(node_word);
                if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
                    sm_surv += wlen;
                    if sm_seen_ptrs.insert(p) { sm_usurv += wlen; }
                }
                if collect_meta {""",
    ),
    (
        """                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            (old as u32, (old_raw >> 16) as u8)
                        } else {""",
        """                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            sm_lt_hits += 1;
                            spelling.truncate(start);
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
                                if old != 0 { sm_lt_coll += 1; }
                                if sm_seen_longs.insert(bytes.to_vec(), ()).is_some() {
                                    sm_lt_mdup += 1;
                                    sm_lt_mdupb += bytes.len();
                                }
                            }""",
    ),
    (
        """        if collect_meta {
            rle_meta.valid = true;
        }

        Some(cursors)""",
        """        if collect_meta {
            rle_meta.valid = true;
        }
        if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
            crate::sm_census::CUR.with(|c| {
                let mut x = c.borrow_mut();
                x.edges_len = edges.len();
                x.edges_cap = edges.capacity();
                x.nodes_most = most;
                x.nodes_actual = sm_nodes_act;
                x.tape_limit = tape.limit;
                x.tape_stop = tape.stop;
                x.tape_num_puts = tape.puts;
                x.tape_copies_gt16 = tape.copies_gt16;
                x.tape_surviving_bytes = sm_surv;
                x.tape_unique_surviving_bytes = sm_usurv;
                x.tape_max_word_len = tape.max_wlen;
                x.long_tbl_hits = sm_lt_hits;
                x.long_tbl_coll = sm_lt_coll;
                x.long_tbl_missed_dup = sm_lt_mdup;
                x.long_tbl_missed_dup_bytes = sm_lt_mdupb;
            });
        }

        Some(cursors)""",
    ),
])

# 4. src/open.rs: record edges_need and rle_meta sizes
patch_file("open.rs", [
    (
        "        let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);",
        """        let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);
        crate::sm_census::CUR.with(|c| { c.borrow_mut().edges_need = need; });""",
    ),
])

# 5. src/runs/ranks.rs: record RankQueues chunk stats, deltas, bitmaps, strips
patch_file("runs/ranks.rs", [
    (
        "    f.runs = literals + usize::from(open_len > 0);\n    Some(f.runs - strip_runs + strip_records)",
        """    f.runs = literals + usize::from(open_len > 0);
    if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        let mut active_bytes = 0usize;
        let (mut ch504, mut ch252, mut ch126, mut ch63, mut ch32) = (0usize,0,0,0,0);
        let (mut d127, mut d254, mut d4095, mut dgt) = (0usize,0,0,0);
        let (mut du8, mut duleb, mut total_r) = (0usize,0,0);
        let (mut max_blen, mut ble16, mut ble64, mut ble256, mut bgt256) = (0usize,0,0,0,0);
        let h = f.queues.heads.as_ref().unwrap();
        for a in 0..256 {
            let len = f.thin.0[a] as usize;
            if len == 0 { continue; }
            active_bytes += 1;
            if len > max_blen { max_blen = len; }
            if len <= 16 { ble16 += 1; }
            else if len <= 64 { ble64 += 1; }
            else if len <= 256 { ble256 += 1; }
            else { bgt256 += 1; }
            ch504 += len.div_ceil(504);
            ch252 += len.div_ceil(252);
            ch126 += len.div_ceil(126);
            ch63 += len.div_ceil(63);
            ch32 += len.div_ceil(32);
            // read exact ranks through outq's cursor
            let mut ranks_a = vec![0u32; len];
            crate::open::sm_read_queue(dst, &f.queues, a, &mut ranks_a);
            total_r += len;
            let mut prev = 0u32;
            for (idx_r, &rv) in ranks_a.iter().enumerate() {
                let d = if idx_r == 0 { rv } else { rv.saturating_sub(prev) };
                prev = rv;
                if d <= 127 { d127 += 1; du8 += 1; duleb += 1; }
                else if d <= 254 { d254 += 1; du8 += 1; duleb += 2; }
                else if d <= 4095 { d4095 += 1; du8 += 3; duleb += 2; }
                else { dgt += 1; du8 += 3; duleb += if d < (1<<21) { 3 } else { 4 }; }
            }
        }
        let fo_1008 = h.free_offset(open::STRIDE);
        let _ = (total_r,);
        crate::sm_census::CUR.with(|c| {
            let mut x = c.borrow_mut();
            x.syms_len = m_syms;
            x.pos256_len = b.syms.pos256.len();
            x.max_len = b.max_len;
            x.n = n;
            x.m = m as usize;
            x.ns = f.strips.len() / 3;
            x.runs = f.runs;
            x.active_bytes = active_bytes;
            x.lit_one_bytes = (f.lit.capacity() + f.one.capacity()) * 8;
            x.strips_cap_bytes = f.strips.capacity() * 4;
            x.q_dst_len = dst.len();
            x.q_dst_cap = dst.capacity();
            x.q_free_offset_1008 = fo_1008;
            x.q_chunks_1008 = fo_1008 / (2 * open::STRIDE);
            x.q_free_offset_504 = ch504 * 2 * 512;
            x.q_free_offset_252 = ch252 * 2 * 256;
            x.q_free_offset_126 = ch126 * 2 * 128;
            x.q_free_offset_63 = ch63 * 2 * 64;
            x.q_free_offset_32 = ch32 * 2 * 32;
            x.q_next_bytes_1008 = x.q_chunks_1008 * 4;
            x.q_next_bytes_252 = ch252 * 4;
            x.q_next_bytes_126 = ch126 * 4;
            x.q_cuts_bytes = epoch * 1024;
            x.q_delta_le127 = d127;
            x.q_delta_le254 = d254;
            x.q_delta_le4095 = d4095;
            x.q_delta_gt4095 = dgt;
            x.q_delta_u8_esc_bytes = du8;
            x.q_delta_uleb_bytes = duleb;
            x.q_ranks_total = total_r;
            x.q_max_byte_len = max_blen;
            x.q_bytes_le16 = ble16;
            x.q_bytes_le64 = ble64;
            x.q_bytes_le256 = ble256;
            x.q_bytes_gt256 = bgt256;
        });
    }
    Some(f.runs - strip_runs + strip_records)""",
    ),
])

# expose helper in open.rs for reading RankQueues safely
patch_file("open.rs", [
    (
        "pub(crate) use outq::RankQueues;",
        """pub(crate) use outq::RankQueues;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) fn sm_read_queue(out: &[u8], q: &RankQueues, a: usize, dst: &mut [u32]) {
    let h = q.heads.as_ref().expect("finished");
    outq::ReaderOf::<CHUNK, STRIDE>::new(out, &q.spill, h, a).wire(dst, 0);
}""",
    ),
])

# 6. src/open/interval_rle.rs: record rle_meta sizes & edits
patch_file("open/interval_rle.rs", [
    (
        "    let saved_spelling = o.spelling.len();",
        """    let saved_spelling = o.spelling.len();
    let sm_hits_len = o.rle_meta.hits.len();""",
    ),
    (
        "    if decline_reason != 0 {\n        for &(row, e) in &o.rle_meta.revert {",
        """    if crate::sm_census::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        crate::sm_census::CUR.with(|c| {
            let mut x = c.borrow_mut();
            x.rle_meta_bytes =
                o.rle_meta.aa_bands.capacity() * std::mem::size_of::<AaBand>()
                + o.rle_meta.suffix_bands.capacity() * std::mem::size_of::<SuffixBand>()
                + o.rle_meta.interior_bands.capacity() * std::mem::size_of::<InteriorBand>()
                + o.rle_meta.hits.capacity() * std::mem::size_of::<Hit>()
                + o.rle_meta.revert.capacity() * 8
                + o.rle_meta.edit_buf.capacity();
            x.rle_hits = sm_hits_len;
            x.rle_pre_long_len = saved_spelling;
            x.rle_post_long_len = o.spelling.len();
            x.rle_edit_added_long_bytes = o.spelling.len().saturating_sub(saved_spelling);
            x.rle_edit_added_codes = o.lens.len().saturating_sub(saved_codes);
            x.rle_edit_ok = decline_reason == 0;
        });
    }
    if decline_reason != 0 {
        for &(row, e) in &o.rle_meta.revert {""",
    ),
])

# 7. Expose census runner from src/placed/contiguous.rs (single-threaded sequential Plan->Finish so order is exact!)
patch_file("placed/contiguous.rs", [
    (
        "pub const MAX_OUTPUT_BYTES: usize = MAX_OUTPUT;",
        """pub const MAX_OUTPUT_BYTES: usize = MAX_OUTPUT;
pub fn sm_run_census(data: &[u8]) -> (usize, Vec<u8>, Vec<String>) {
    crate::sm_census::ENABLED.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = crate::sm_census::take_logs();
    let k = Kernels::detect();
    let mut dec = Decoder::default();
    let mut buf = Buffer::default();
    let mut out = Vec::new();
    let mut pos = 0u64;
    let mut nblocks = 0usize;
    let mut cur_level = 9u32;
    while (pos / 8) as usize + 4 <= data.len() {
        // check stream header at byte boundary
        let bi = (pos / 8) as usize;
        if pos % 8 == 0 && bi + 4 <= data.len() && &data[bi..bi + 3] == b"BZh" && (b'1'..=b'9').contains(&data[bi + 3]) {
            cur_level = u32::from(data[bi + 3] - b'0');
            pos += 32;
            continue;
        }
        let m48 = read48(data, pos);
        if m48 == END_MAGIC {
            pos = (pos + 48 + 32).div_ceil(8) * 8;
            continue;
        }
        if m48 != BLOCK_MAGIC {
            pos += 1;
            continue;
        }
        crate::sm_census::CUR.with(|c| c.borrow_mut().reset());
        if let Some(plan) = dec.plan(data, pos, cur_level, &mut buf, k) {
            let start_len = out.len();
            out.resize(start_len + plan.len, 0);
            let crc = buf.finish(&mut out[start_len..], k).expect("finish");
            assert_eq!(crc, plan.crc, "crc mismatch block {nblocks}");
            crate::sm_census::CUR.with(|c| {
                let mut x = c.borrow_mut();
                if x.captured {
                    x.route = "program";
                } else if buf.settled_crc.is_some() {
                    x.route = "settled";
                } else {
                    x.route = "fallback";
                    x.max_len = cur_level as usize * 100_000;
                    x.n = buf.pre.len();
                    x.syms_len = dec.syms.bytes.len();
                    x.pos256_len = dec.syms.pos256.len();
                }
                x.ll_len = dec.scratch.ll.len();
                x.ll_cap = dec.scratch.ll.capacity();
                x.runs_len = buf.runs.len();
                x.runs_cap = buf.runs.capacity();
                x.pre_len = buf.pre.len();
                x.pre_cap = buf.pre.capacity();
                x.flush();
            });
            pos = plan.end;
            nblocks += 1;
        } else {
            pos += 1;
        }
    }
    crate::sm_census::ENABLED.store(false, std::sync::atomic::Ordering::Relaxed);
    (nblocks, out, crate::sm_census::take_logs())
}""",
    ),
])

print("Patched INST/src successfully.")
