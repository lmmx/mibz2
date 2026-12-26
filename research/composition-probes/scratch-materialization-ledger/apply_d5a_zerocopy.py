#!/usr/bin/env python3
"""Apply zero-copy D5a (uniform 0..256 + 256.. offs: Vec<u32> + pool: Vec<u8> + 16 B pad)
to an isolated copy of mibz2 v0.5.38 (d870a2a5). Used only in scratch/exp_d5z."""
import sys
from pathlib import Path

EXP = Path(sys.argv[1])

def patch(rel, old, new):
    p = EXP / rel
    s = p.read_text()
    if old not in s:
        raise RuntimeError(f"{rel}: pattern not found:\n{old[:240]}")
    cnt = s.count(old)
    if cnt != 1:
        raise RuntimeError(f"{rel}: pattern matched {cnt} times:\n{old[:240]}")
    p.write_text(s.replace(old, new, 1))

# 1. Kernel fields: add d5_offs, d5_pool (used only when rle_meta.enabled == true, i.e., Program path)
patch(
    "src/open.rs",
    """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,""",
    """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    d5_offs: Vec<u32>,
    d5_pool: Vec<u8>,
    lanes: lanes::Arena,""",
)

# 2. construct_ranks: clear/reserve d5_offs & d5_pool instead of spelling, read dict_len from d5_offs
patch(
    "src/open.rs",
    """        self.spelling.clear();
        self.spelling.reserve(48 * 1024);
        self.offsets.clear();""",
    """        self.d5_offs.clear();
        self.d5_pool.clear();
        self.d5_pool.reserve(48 * 1024);
        self.offsets.clear();""",
)
patch(
    "src/open.rs",
    """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        if self.lens.len() - 1 > (u32::MAX >> bits) as usize
            || !lanes::fits(false, self.lens.len(), m, bits)
        {
            return None;
        }""",
    """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let dict_len = if self.rle_meta.enabled { self.d5_offs.len().saturating_sub(1) } else { self.lens.len() };
        if dict_len == 0
            || dict_len - 1 > (u32::MAX >> bits) as usize
            || !lanes::fits(false, dict_len, m, bits)
        {
            return None;
        }""",
)
# Also pass rle_meta.enabled into try_program_ranks check cleanly:
patch(
    "src/open.rs",
    """        self.open.rle_meta.enabled = true;
        let built = self.open.construct_ranks(ranks, work, k.avx2);
        self.open.rle_meta.enabled = false;""",
    """        self.open.rle_meta.enabled = true;
        let built = self.open.construct_ranks(ranks, work, k.avx2);
        self.open.rle_meta.enabled = false;""",
)
# Wait: make sure construct_ranks checks dict_len with rle_meta.enabled==true (already true inside construct_ranks!).

# 3. out_scratch_flat.rs: emit directly into d5_offs/d5_pool when collect_meta == true
patch(
    "src/open/endpoint/out_scratch_flat.rs",
    """            inline16,
            lens,
            rle_meta,
            elim_avx2,
            ..
        } = self;""",
    """            inline16,
            lens,
            d5_offs,
            d5_pool,
            rle_meta,
            elim_avx2,
            ..
        } = self;""",
)
patch(
    "src/open/endpoint/out_scratch_flat.rs",
    """        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                if collect_meta {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    if collect_meta {
                        let ab = a as u8;
                        if arr[wlen - 1] == ab {
                            let mut max_j = 2u8;
                            if wlen >= 2 && arr[wlen - 2] == ab {
                                max_j = 3;
                                if wlen >= 3 && arr[wlen - 3] == ab {
                                    max_j = 4;
                                }
                            }
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: ab,
                                    max_j,
                                });
                        }
                        if wlen >= 4
                            && super::super::interval_rle::swar_u128_has_interior_quartet(
                                arr,
                                wlen + 1,
                            )
                        {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    let (code, long_flags) = if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old_raw = long_table[idx];
                        let old = if collect_meta {
                            (old_raw & 0xFFFF) as usize
                        } else {
                            old_raw as usize
                        };
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            let flags = if collect_meta {
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            if !collect_meta {
                                long_table[idx] = code;
                            } else if code < 65_536 {
                                long_table[idx] = (u32::from(flags) << 16) | code;
                            }
                            (code, flags)
                        }
                    } else {
                        let flags = if collect_meta {
                            let bytes = &spelling[start..];
                            super::super::interval_rle::scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        (code, flags)
                    };
                    if collect_meta {
                        let suff = long_flags & 7;
                        if suff >= 2 {
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: a as u8,
                                    max_j: suff,
                                });
                        }
                        if (long_flags >> 3) != 0 {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    code
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }""",
    """        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        if collect_meta {
            d5_offs.clear();
            d5_pool.clear();
            if n >= 65_536 && d5_offs.capacity() < 2049 {
                d5_offs.reserve_exact(2049 - d5_offs.capacity());
            }
            for c in 0u32..256 {
                d5_offs.push(c);
                d5_pool.push(c as u8);
            }
            d5_offs.push(256);
            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                    let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                    let (p, wlen) = tape.get(node_word);
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                    let code = if wlen == 0 {
                        a as u32
                    } else if wlen < INLINE {
                        let mut arr = tape.short_array(p);
                        arr[wlen] = a as u8;
                        let code = (d5_offs.len() - 1) as u32;
                        let ab = a as u8;
                        if arr[wlen - 1] == ab {
                            let mut max_j = 2u8;
                            if wlen >= 2 && arr[wlen - 2] == ab {
                                max_j = 3;
                                if wlen >= 3 && arr[wlen - 3] == ab {
                                    max_j = 4;
                                }
                            }
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: ab,
                                    max_j,
                                });
                        }
                        if wlen >= 4
                            && super::super::interval_rle::swar_u128_has_interior_quartet(
                                arr,
                                wlen + 1,
                            )
                        {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                        let old_len = d5_pool.len();
                        let new_len = old_len + wlen + 1;
                        if d5_pool.capacity() - old_len < INLINE {
                            d5_pool.reserve(INLINE.max(old_len));
                        }
                        // SAFETY (B5): capacity - old_len >= INLINE (16), arr is initialized [u8; INLINE],
                        // and wlen < INLINE so new_len <= old_len + INLINE <= capacity.
                        unsafe {
                            std::ptr::copy_nonoverlapping(
                                arr.as_ptr(),
                                d5_pool.as_mut_ptr().add(old_len),
                                INLINE,
                            );
                            d5_pool.set_len(new_len);
                        }
                        d5_offs.push(new_len as u32);
                        code
                    } else {
                        let start = d5_pool.len();
                        d5_pool.extend_from_slice(tape.bytes(p, wlen));
                        d5_pool.push(a as u8);
                        let (code, long_flags) = if !long_table.is_empty() {
                            let bytes = &d5_pool[start..];
                            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                            let old_raw = long_table[idx];
                            let old = (old_raw & 0xFFFF) as usize;
                            if old != 0 && old + 1 < d5_offs.len() {
                                let os = d5_offs[old] as usize;
                                let oe = d5_offs[old + 1] as usize;
                                if oe - os > INLINE && &d5_pool[os..oe] == bytes {
                                    d5_pool.truncate(start);
                                    (old as u32, (old_raw >> 16) as u8)
                                } else {
                                    let flags = super::super::interval_rle::scan_long_word_flags(bytes);
                                    let code = (d5_offs.len() - 1) as u32;
                                    d5_offs.push(d5_pool.len() as u32);
                                    if code < 65_536 {
                                        long_table[idx] = (u32::from(flags) << 16) | code;
                                    }
                                    (code, flags)
                                }
                            } else {
                                let flags = super::super::interval_rle::scan_long_word_flags(bytes);
                                let code = (d5_offs.len() - 1) as u32;
                                d5_offs.push(d5_pool.len() as u32);
                                if code < 65_536 {
                                    long_table[idx] = (u32::from(flags) << 16) | code;
                                }
                                (code, flags)
                            }
                        } else {
                            let bytes = &d5_pool[start..];
                            let flags = super::super::interval_rle::scan_long_word_flags(bytes);
                            let code = (d5_offs.len() - 1) as u32;
                            d5_offs.push(d5_pool.len() as u32);
                            (code, flags)
                        };
                        let suff = long_flags & 7;
                        if suff >= 2 {
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: a as u8,
                                    max_j: suff,
                                });
                        }
                        if (long_flags >> 3) != 0 {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                        code
                    };
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = L::next(live, id, 0);
                        in_node = 0;
                    }
                }
            }
        } else {
            begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                    let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                    let (p, wlen) = tape.get(node_word);
                    let code = if wlen == 0 {
                        a as u32
                    } else if wlen < INLINE {
                        let mut arr = tape.short_array(p);
                        arr[wlen] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(tape.bytes(p, wlen));
                        spelling.push(a as u8);
                        let code = if !long_table.is_empty() {
                            let bytes = &spelling[start..];
                            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                            let old = long_table[idx] as usize;
                            if old != 0
                                && lens[old] == LONG
                                && super::super::long_word(&inline16[old], spelling) == bytes
                            {
                                spelling.truncate(start);
                                old as u32
                            } else {
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                long_table[idx] = code;
                                code
                            }
                        } else {
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            code
                        };
                        code
                    };
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = L::next(live, id, 0);
                        in_node = 0;
                    }
                }
            }
        }""",
)

# Also clear d5_offs/d5_pool on None in induced_rank_edges
patch(
    "src/open/endpoint/out_scratch_flat.rs",
    """        if res.is_none() {
            self.rle_meta.reset();
            self.bands.clear();
            self.spelling.clear();
        }""",
    """        if res.is_none() {
            self.rle_meta.reset();
            self.bands.clear();
            self.spelling.clear();
            self.d5_offs.clear();
            self.d5_pool.clear();
        }""",
)

# 4. interval_rle.rs: add edited_length_d5 reading & appending directly to o.d5_offs/o.d5_pool
pir = EXP / "src/open/interval_rle.rs"
sir = pir.read_text()
# Simple: replace word_slice/cmp2/cmp3/locate_at/next_bytes_eq/emit_band_range_hits/edited_length with a parallel edited_length_d5
d5_rle = r'''
#[inline(always)]
fn d5_slice<'a>(code: u32, offs: &[u32], pool: &'a [u8]) -> &'a [u8] {
    let i = code as usize;
    &pool[offs[i] as usize..offs[i + 1] as usize]
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn cmp2_d5(r: u32, a: u8, lo1: u32, hi1: u32, edges: &[u32], bits: u32, mask: u32, offs: &[u32], pool: &[u8]) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo1 { -1 } else if y >= hi1 { 1 } else { 0 }
    } else {
        i32::from(d5_slice(code, offs, pool)[1]) - i32::from(a)
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn cmp3_d5(r: u32, a: u8, lo1: u32, hi1: u32, lo2: u32, hi2: u32, edges: &[u32], bits: u32, mask: u32, offs: &[u32], pool: &[u8]) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo2 { -1 } else if y >= hi2 { 1 } else { 0 }
    } else {
        let w = d5_slice(code, offs, pool);
        if w.len() == 2 {
            let y = e & mask;
            if y < lo1 { -1 } else if y >= hi1 { 1 } else { 0 }
        } else {
            i32::from(w[2]) - i32::from(a)
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn locate_at_d5(mut x: u32, mut off: usize, letter: u8, edges: &[u32], bits: u32, mask: u32, offs: &[u32]) -> Hit {
    loop {
        let e = edges[x as usize];
        let code = e >> bits;
        let len = (offs[code as usize + 1] - offs[code as usize]) as usize;
        if off < len {
            return Hit { row: x, j: off as u32, letter };
        }
        off -= len;
        x = e & mask;
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn next_bytes_eq_d5(mut x: u32, mut off: usize, target: u8, mut cnt: usize, edges: &[u32], bits: u32, mask: u32, offs: &[u32], pool: &[u8]) -> bool {
    while cnt > 0 {
        let e = edges[x as usize];
        let w = d5_slice(e >> bits, offs, pool);
        if off >= w.len() {
            off -= w.len();
            x = e & mask;
            continue;
        }
        let take = cnt.min(w.len() - off);
        for &b in &w[off..off + take] {
            if b != target {
                return false;
            }
        }
        cnt -= take;
        off = 0;
        x = e & mask;
    }
    true
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn emit_band_range_hits_d5(dst: u32, span: u32, lo: u32, hi: u32, rem_off: usize, a: u8, edges: &[u32], bits: u32, mask: u32, offs: &[u32], hits: &mut Vec<Hit>) {
    let slice = &edges[dst as usize..(dst + span) as usize];
    if slice.is_empty() {
        return;
    }
    let y0 = slice[0] & mask;
    let y1 = slice[slice.len() - 1] & mask;
    if y1 < lo || y0 >= hi {
        return;
    }
    let mut i = if y0 >= lo {
        0
    } else {
        let mut l = 1usize;
        let mut h = slice.len();
        while l < h {
            let mid = (l + h) >> 1;
            if (slice[mid] & mask) < lo { l = mid + 1; } else { h = mid; }
        }
        l
    };
    while i < slice.len() && hits.len() < 4096 {
        let y = slice[i] & mask;
        if y >= hi { break; }
        hits.push(locate_at_d5(y, rem_off, a, edges, bits, mask, offs));
        i += 1;
    }
}

pub(crate) fn edited_length_d5(o: &mut Kernel, n: usize, m: usize, mark: u32, bits: u32) -> Option<usize> {
    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {
        return None;
    }
    if o.edges.len() < m || o.d5_offs.len() < 257 || mark as usize >= m || bits == 0 || bits > 20 {
        return None;
    }
    let mask = (1u32 << bits) - 1;
    let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
    let mut decline_reason = 0u8;
    o.rle_meta.hits.clear();
    {
        if o.rle_meta.raw_mass != n {
            decline_reason = 1;
        } else {
            let mut j2_bounds = [(0u32, 0u32); 256];
            let edges = &o.edges[..m];
            let offs = &o.d5_offs[..];
            let pool = &o.d5_pool[..];
            let ret_start = &o.rle_meta.ret_start;
            let aa_starts = &o.rle_meta.aa_band_starts;
            let aa_bands = &o.rle_meta.aa_bands;
            let hits = &mut o.rle_meta.hits;
            for a in 0..256usize {
                let s0 = aa_starts[a] as usize;
                let s1 = aa_starts[a + 1] as usize;
                if s0 == s1 {
                    continue;
                }
                let ab = a as u8;
                let lo1 = ret_start[a];
                let hi1 = ret_start[a + 1];
                let (mut l, mut h) = (lo1, hi1);
                while l < h {
                    let mid = (l + h) >> 1;
                    if cmp2_d5(mid, ab, lo1, hi1, edges, bits, mask, offs, pool) < 0 { l = mid + 1; } else { h = mid; }
                }
                let lo2 = l;
                let mut h = hi1;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cmp2_d5(mid, ab, lo1, hi1, edges, bits, mask, offs, pool) <= 0 { l = mid + 1; } else { h = mid; }
                }
                let hi2 = l;
                j2_bounds[a] = (lo2, hi2);
                if lo2 == hi2 {
                    continue;
                }
                if aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2 {
                    continue;
                }
                let (mut l, mut h) = (lo2, hi2);
                while l < h {
                    let mid = (l + h) >> 1;
                    if cmp3_d5(mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, offs, pool) < 0 { l = mid + 1; } else { h = mid; }
                }
                let lo3 = l;
                let mut h = hi2;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cmp3_d5(mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, offs, pool) <= 0 { l = mid + 1; } else { h = mid; }
                }
                let hi3 = l;
                if lo3 == hi3 {
                    continue;
                }
                let (mut bl, mut bh) = (s0, s1);
                while bl < bh {
                    let mid = (bl + bh) >> 1;
                    if aa_bands[mid].y_last < lo3 { bl = mid + 1; } else { bh = mid; }
                }
                while bl < s1 && aa_bands[bl].y_first < hi3 {
                    let b = aa_bands[bl];
                    emit_band_range_hits_d5(b.dst, b.span, lo3, hi3, 3, ab, edges, bits, mask, offs, hits);
                    bl += 1;
                }
            }
            for &sb in &o.rle_meta.suffix_bands {
                let a = sb.a;
                let ai = usize::from(a);
                let (lo2, hi2) = j2_bounds[ai];
                if lo2 < hi2 {
                    emit_band_range_hits_d5(sb.dst, sb.span, lo2, hi2, 2, a, edges, bits, mask, offs, hits);
                }
                if sb.max_j >= 3 {
                    let (lo1, hi1) = (ret_start[ai], ret_start[ai + 1]);
                    if lo1 < hi1 {
                        emit_band_range_hits_d5(sb.dst, sb.span, lo1, hi1, 1, a, edges, bits, mask, offs, hits);
                    }
                    if sb.max_j >= 4 {
                        for row in sb.dst..sb.dst + sb.span {
                            if hits.len() >= 4096 { return None; }
                            hits.push(locate_at_d5(edges[row as usize] & mask, 0, a, edges, bits, mask, offs));
                        }
                    }
                }
            }
            for &ib in &o.rle_meta.interior_bands {
                let w = d5_slice(ib.code, offs, pool);
                let mut i = 0usize;
                let end = w.len() - 4;
                while i < end {
                    let c = w[i];
                    if w[i + 1] == c && w[i + 2] == c && w[i + 3] == c {
                        let count_pos = (i + 4) as u32;
                        for row in ib.dst..ib.dst + ib.span {
                            if hits.len() >= 4096 { return None; }
                            hits.push(Hit { row, j: count_pos, letter: c });
                        }
                        i += 5;
                    } else { i += 1; }
                }
            }
            if hits.len() >= 4096 { return None; }
            hits.sort_unstable();
            if !hits.is_empty() {
                for j in 0..4usize {
                    let p = locate_at_d5(mark, j, 0, edges, bits, mask, offs);
                    if hits.binary_search_by_key(&(p.row, p.j), |h| (h.row, h.j)).is_ok() {
                        decline_reason = 2; break;
                    }
                }
            }
            if decline_reason == 0 {
                let mut prev_pos = (u32::MAX, u32::MAX);
                for &h in hits.iter() {
                    if (h.row, h.j) == prev_pos { decline_reason = 3; break; }
                    prev_pos = (h.row, h.j);
                    let e = edges[h.row as usize];
                    let w = d5_slice(e >> bits, offs, pool);
                    let c = w[h.j as usize];
                    if c == h.letter { decline_reason = 3; break; }
                    if next_bytes_eq_d5(h.row, h.j as usize + 1, c, 3, edges, bits, mask, offs, pool) {
                        decline_reason = 3; break;
                    }
                }
            }
        }
    }
    if decline_reason != 0 { return None; }
    let saved_offs = o.d5_offs.len();
    let saved_pool = o.d5_pool.len();
    let mut final_n = n;
    o.rle_meta.revert.clear();
    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
    'edits: while i < nhits {
        if o.d5_offs.len() - 1 >= stop { decline_reason = 4; break; }
        let x = o.rle_meta.hits[i].row as usize;
        let e = o.edges[x];
        let orig_code = e >> bits;
        let w = d5_slice(orig_code, &o.d5_offs, &o.d5_pool);
        let wlen = w.len();
        o.rle_meta.edit_buf.clear();
        let mut prev = 0usize;
        while i < nhits && o.rle_meta.hits[i].row as usize == x {
            let h = o.rle_meta.hits[i];
            let p = h.j as usize;
            o.rle_meta.edit_buf.extend_from_slice(&w[prev..p]);
            let extra = usize::from(w[p]);
            let new_len = o.rle_meta.edit_buf.len() + extra;
            if new_len > 2 * n { decline_reason = 6; break 'edits; }
            o.rle_meta.edit_buf.resize(new_len, h.letter);
            prev = p + 1;
            i += 1;
        }
        o.rle_meta.edit_buf.extend_from_slice(&w[prev..]);
        let elen = o.rle_meta.edit_buf.len();
        final_n = final_n + elen - wlen;
        if final_n > 2 * n { decline_reason = 6; break; }
        let new_code = o.d5_offs.len() - 1;
        let Some(new_pool_len) = o.d5_pool.len().checked_add(elen) else {
            decline_reason = 6;
            break;
        };
        if new_pool_len > (u32::MAX as usize) - INLINE { decline_reason = 6; break; }
        o.d5_pool.extend_from_slice(&o.rle_meta.edit_buf);
        o.d5_offs.push(new_pool_len as u32);
        o.rle_meta.revert.push((x, e));
        o.edges[x] = ((new_code as u32) << bits) | (e & mask);
    }
    if decline_reason != 0 {
        for &(row, e) in &o.rle_meta.revert { o.edges[row] = e; }
        o.d5_offs.truncate(saved_offs);
        o.d5_pool.truncate(saved_pool);
        return None;
    }
    Some(final_n)
}
'''
pir.write_text(sir + d5_rle)

# 5. out_tail_tour/program.rs: zero-copy swap of d5_offs/d5_pool + 16 B pad (NO conversion!)
pp = EXP / "src/open/out_tail_tour/program.rs"
sp = pp.read_text()
sp = sp.replace(
    """        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {
            // a refusal leaves the dictionary as it found it (the documented postcondition)
            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));
            return None;
        };
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;""",
    """        let (codes, spelled) = (o.d5_offs.len(), o.d5_pool.len());
        if codes < 257 || codes - 1 > stop as usize {
            return None;
        }
        let Some(end) = interval_rle::edited_length_d5(o, n, m, root, bits) else {
            debug_assert_eq!((o.d5_offs.len(), o.d5_pool.len()), (codes, spelled));
            return None;
        };
        if end == 0 || end > 2 * n || o.d5_offs.len() - 1 > stop as usize {
            return None;
        }
        if o.d5_pool.len() > (u32::MAX as usize) - INLINE {
            return None;
        }
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        // Pad pool tail with INLINE zero bytes so len <= INLINE copies stay strictly in-bounds.
        o.d5_pool.resize(o.d5_pool.len() + INLINE, 0);
        // Zero-copy swap with the previous job's D5a vectors in this decoder.
        std::mem::swap(&mut self.offs, &mut o.d5_offs);
        std::mem::swap(&mut self.pool, &mut o.d5_pool);
        self.len = end;""",
)
sp = sp.replace(
    """        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.lens.len() > stop as usize
        {""",
    """        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.d5_offs.len().saturating_sub(1) > stop as usize
        {""",
)
pp.write_text(sp)
print("Zero-copy D5a applied cleanly to", EXP)
