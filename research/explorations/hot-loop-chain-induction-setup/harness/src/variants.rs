#![allow(clippy::too_many_arguments, dead_code)]

use crate::types::*;

#[cold]
#[inline(never)]
fn cold_panic(msg: &'static str) -> ! {
    panic!("{msg}");
}

// ============================================================================
// elim_seal variants
// ============================================================================

/// S1 (safe Rust): write inline16 via `push` + direct `last_mut` patch, check whether
/// LLVM eliminates the `[rsp+0x80]` 16B-over-1B partial STLF bounce; reserve up front.
#[inline(never)]
pub fn elim_seal_s1_safe<const COLLECT_META: bool>(
    n: u32,
    thin: &[u32; 256],
    live: &[u32],
    tape: &FlatSlice<'_>,
    header: &mut [u32],
    out: &mut SealOut,
) {
    let long_table = if header.len() >= LONG_TABLE {
        header[..LONG_TABLE].fill(0);
        &mut header[..LONG_TABLE]
    } else {
        &mut [][..]
    };
    let inline16 = &mut out.inline16;
    let lens = &mut out.lens;
    let spelling = &mut out.spelling;
    let bands = &mut out.bands;
    let rle_meta = &mut out.rle_meta;

    let nodes = live.len() / 4;
    let need_bands = nodes + 256;
    if bands.capacity() < need_bands {
        bands.reserve(need_bands - bands.len());
    }
    begin_inline_reset((if n >= 65_536 { 2048 } else { 0 }).max(nodes + 256), inline16, lens);
    let mut cursors = [0usize; 256];
    let mut id = Narrow::next(live, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256usize {
        cursors[a] = bands.len();
        let end = k + thin[a];
        while k < end {
            let base = id as usize * 4;
            let node_width = live[base + 2];
            let node_word = live[base + 3];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = live[base + 1] + in_node;
            let (p, wlen) = tape.get(node_word);
            if COLLECT_META {
                rle_meta.raw_mass += (width as usize) * (wlen + 1);
            }
            let code = if wlen == 0 {
                a as u32
            } else if wlen < INLINE {
                let code = lens.len() as u32;
                let src = tape.short_array(p);
                inline16.push(src);
                let slot = inline16.last_mut().unwrap();
                slot[wlen] = a as u8;
                if COLLECT_META {
                    let ab = a as u8;
                    if slot[wlen - 1] == ab {
                        let mut max_j = 2u8;
                        if wlen >= 2 && slot[wlen - 2] == ab {
                            max_j = 3;
                            if wlen >= 3 && slot[wlen - 3] == ab {
                                max_j = 4;
                            }
                        }
                        rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j });
                    }
                    if wlen >= 4 && swar_u128_has_interior_quartet(*slot, wlen + 1) {
                        rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
                    }
                }
                lens.push((wlen + 1) as u8);
                code
            } else {
                // Lookup-before-copy directly from tape (safe!)
                let mut hit: Option<(u32, u8)> = None;
                let mut h_idx = 0usize;
                let tbytes = tape.bytes(p, wlen);
                let ab = a as u8;
                if !long_table.is_empty() && wlen + 1 >= 8 {
                    let low = u64::from_le_bytes(tbytes[..8].try_into().unwrap());
                    let mut hbuf = [0u8; 8];
                    hbuf[..7].copy_from_slice(&tbytes[wlen - 7..wlen]);
                    hbuf[7] = ab;
                    let high = u64::from_le_bytes(hbuf);
                    let mut h = low ^ high.rotate_left(29) ^ (((wlen + 1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    h ^= h >> 30;
                    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                    h ^= h >> 27;
                    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
                    h ^= h >> 31;
                    h_idx = (h as usize) & (LONG_TABLE - 1);
                    let old_raw = long_table[h_idx];
                    let old = if COLLECT_META { (old_raw & 0xFFFF) as usize } else { old_raw as usize };
                    if old != 0 && lens[old] == LONG {
                        let existing = long_word(&inline16[old], spelling);
                        if existing.len() == wlen + 1 && existing[wlen] == ab && &existing[..wlen] == tbytes {
                            hit = Some((old as u32, (old_raw >> 16) as u8));
                        }
                    }
                }
                let (code, long_flags) = if let Some(pair) = hit {
                    pair
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tbytes);
                    spelling.push(ab);
                    let flags = if COLLECT_META { scan_long_word_flags(&spelling[start..]) } else { 0 };
                    let code = lens.len() as u32;
                    inline16.push(long_slot(start as u32, spelling.len() as u32));
                    lens.push(LONG);
                    if !long_table.is_empty() {
                        if !COLLECT_META {
                            long_table[h_idx] = code;
                        } else if code < 65_536 {
                            long_table[h_idx] = (u32::from(flags) << 16) | code;
                        }
                    }
                    (code, flags)
                };
                if COLLECT_META {
                    let suff = long_flags & 7;
                    if suff >= 2 {
                        rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j: suff });
                    }
                    if (long_flags >> 3) != 0 {
                        rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
                    }
                }
                code
            };
            bands.push(Band::new(k + width, dst, code));
            in_node += width;
            k += width;
            if in_node == node_width {
                id = Narrow::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    if COLLECT_META {
        rle_meta.valid = true;
    }
    out.cursors = cursors;
}

#[inline(always)]
unsafe fn hash_tape_plus_a(tptr: *const u8, wlen: usize, ab: u8) -> usize {
    let low = (tptr as *const u64).read_unaligned().to_le();
    let tail7 = (tptr.add(wlen - 7) as *const u64).read_unaligned().to_le();
    // Wait: tptr + wlen - 7 + 7 == tptr + wlen (always readable since tape has +32B padding!).
    // Replace top byte cleanly in-register!
    let high = (tail7 & 0x00FF_FFFF_FFFF_FFFFu64) | (u64::from(ab) << 56);
    let mut h = low ^ high.rotate_left(29) ^ (((wlen + 1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h as usize) & (LONG_TABLE - 1)
}

#[inline(always)]
unsafe fn eq_bytes_inline(a: *const u8, b: *const u8, mut n: usize) -> bool {
    let mut i = 0usize;
    while n >= 8 {
        if (a.add(i) as *const u64).read_unaligned() != (b.add(i) as *const u64).read_unaligned() {
            return false;
        }
        i += 8;
        n -= 8;
    }
    if n != 0 {
        let off = i + n - 8;
        // Only called when total len >= 8; if i + n >= 8, tail compare is in-bounds!
        return (a.add(off) as *const u64).read_unaligned() == (b.add(off) as *const u64).read_unaligned();
    }
    true
}

#[inline(always)]
unsafe fn copy_bytes_inline(src: *const u8, dst: *mut u8, mut n: usize) {
    let mut i = 0usize;
    if n <= 64 {
        while n >= 16 {
            let v = (src.add(i) as *const [u8; 16]).read_unaligned();
            (dst.add(i) as *mut [u8; 16]).write_unaligned(v);
            i += 16;
            n -= 16;
        }
        if n >= 8 {
            let v = (src.add(i) as *const u64).read_unaligned();
            (dst.add(i) as *mut u64).write_unaligned(v);
            i += 8;
            n -= 8;
        }
        if n != 0 {
            let off = i + n - 8;
            let v = (src.add(off) as *const u64).read_unaligned();
            (dst.add(off) as *mut u64).write_unaligned(v);
        }
    } else {
        std::ptr::copy_nonoverlapping(src, dst, n);
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn seal_long_slow<const COLLECT_META: bool, const DEDUP_BEFORE: bool, const NO_GOT: bool>(
    p: usize,
    wlen: usize,
    ab: u8,
    dst: u32,
    width: u32,
    tape_ptr: *const u8,
    tape_len: usize,
    lt_ptr: *mut u32,
    has_lt: bool,
    spelling: &mut Vec<u8>,
    inline_ptr: *mut [u8; INLINE],
    lens_ptr: *mut u8,
    code_len: &mut usize,
    rle_meta: &mut RleMeta,
) -> u32 {
    if p + wlen > tape_len {
        cold_panic("tape bounds");
    }
    let tptr = tape_ptr.add(p);
    if DEDUP_BEFORE && has_lt && wlen >= 8 {
        let idx = hash_tape_plus_a(tptr, wlen, ab);
        let old_raw = *lt_ptr.add(idx);
        let old = if COLLECT_META { (old_raw & 0xFFFF) as usize } else { old_raw as usize };
        if old != 0 && *lens_ptr.add(old) == LONG {
            let slot = &*inline_ptr.add(old);
            let s0 = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
            let s1 = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
            if s1 - s0 == wlen + 1 {
                let sp = spelling.as_ptr().add(s0);
                if *sp.add(wlen) == ab {
                    let eq = if NO_GOT {
                        eq_bytes_inline(tptr, sp, wlen)
                    } else {
                        std::slice::from_raw_parts(tptr, wlen) == std::slice::from_raw_parts(sp, wlen)
                    };
                    if eq {
                        let flags = (old_raw >> 16) as u8;
                        if COLLECT_META {
                            let suff = flags & 7;
                            if suff >= 2 {
                                rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j: suff });
                            }
                            if (flags >> 3) != 0 {
                                rle_meta.interior_bands.push(InteriorBand { dst, span: width, code: old as u32 });
                            }
                        }
                        return old as u32;
                    }
                }
            }
        }
        // Miss: copy once into spelling
        let start = spelling.len();
        spelling.reserve(wlen + 1);
        let dp = spelling.as_mut_ptr().add(start);
        if NO_GOT {
            copy_bytes_inline(tptr, dp, wlen);
        } else {
            std::ptr::copy_nonoverlapping(tptr, dp, wlen);
        }
        *dp.add(wlen) = ab;
        spelling.set_len(start + wlen + 1);
        let flags = if COLLECT_META {
            scan_long_word_flags(std::slice::from_raw_parts(dp, wlen + 1))
        } else {
            0
        };
        let code = *code_len as u32;
        *inline_ptr.add(*code_len) = long_slot(start as u32, (start + wlen + 1) as u32);
        *lens_ptr.add(*code_len) = LONG;
        *code_len += 1;
        if !COLLECT_META {
            *lt_ptr.add(idx) = code;
        } else if code < 65_536 {
            *lt_ptr.add(idx) = (u32::from(flags) << 16) | code;
        }
        if COLLECT_META {
            let suff = flags & 7;
            if suff >= 2 {
                rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j: suff });
            }
            if (flags >> 3) != 0 {
                rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
            }
        }
        code
    } else {
        let start = spelling.len();
        spelling.reserve(wlen + 1);
        let dp = spelling.as_mut_ptr().add(start);
        std::ptr::copy_nonoverlapping(tptr, dp, wlen);
        *dp.add(wlen) = ab;
        spelling.set_len(start + wlen + 1);
        let bytes = std::slice::from_raw_parts(dp, wlen + 1);
        let (code, flags) = if has_lt {
            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
            let old_raw = *lt_ptr.add(idx);
            let old = if COLLECT_META { (old_raw & 0xFFFF) as usize } else { old_raw as usize };
            if old != 0 && *lens_ptr.add(old) == LONG && long_word(&*inline_ptr.add(old), spelling) == bytes {
                spelling.set_len(start);
                (old as u32, (old_raw >> 16) as u8)
            } else {
                let flags = if COLLECT_META { scan_long_word_flags(bytes) } else { 0 };
                let code = *code_len as u32;
                *inline_ptr.add(*code_len) = long_slot(start as u32, (start + wlen + 1) as u32);
                *lens_ptr.add(*code_len) = LONG;
                *code_len += 1;
                if !COLLECT_META {
                    *lt_ptr.add(idx) = code;
                } else if code < 65_536 {
                    *lt_ptr.add(idx) = (u32::from(flags) << 16) | code;
                }
                (code, flags)
            }
        } else {
            let flags = if COLLECT_META { scan_long_word_flags(bytes) } else { 0 };
            let code = *code_len as u32;
            *inline_ptr.add(*code_len) = long_slot(start as u32, (start + wlen + 1) as u32);
            *lens_ptr.add(*code_len) = LONG;
            *code_len += 1;
            (code, flags)
        };
        if COLLECT_META {
            let suff = flags & 7;
            if suff >= 2 {
                rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j: suff });
            }
            if (flags >> 3) != 0 {
                rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
            }
        }
        code
    }
}

/// Core parameterized raw-pointer `elim_seal` kernel (B5 research arm).
/// - MODE 0 (S2): pre-reserved raw ptrs + zero `[rsp+0x80]` stack bounce + outlined long slow path
/// - MODE 1 (S3): S2 + dedup-before-copy `long_table`
/// - MODE 2 (S4): S3 + inline eq/copy (avoid GOT `bcmp`/`memcpy`)
/// - MODE 3 (S5): S4 + fast-path unsplit node (`in_node == 0 && node_width <= end - k`)
#[inline(never)]
pub fn elim_seal_raw<
    const COLLECT_META: bool,
    const DEDUP_BEFORE: bool,
    const NO_GOT: bool,
    const UNSPLIT_FAST: bool,
>(
    n: u32,
    thin: &[u32; 256],
    live: &[u32],
    tape: &FlatSlice<'_>,
    header: &mut [u32],
    out: &mut SealOut,
) {
    let has_lt = header.len() >= LONG_TABLE;
    let lt_ptr = if has_lt {
        header[..LONG_TABLE].fill(0);
        header.as_mut_ptr()
    } else {
        std::ptr::null_mut()
    };
    let nodes = live.len() / 4;
    let max_bands = nodes + 256;
    let max_codes = 256 + max_bands;
    begin_inline_reset(max_codes, &mut out.inline16, &mut out.lens);
    if out.bands.capacity() < max_bands {
        out.bands.reserve(max_bands - out.bands.len());
    }
    if out.inline16.capacity() < max_codes {
        out.inline16.reserve(max_codes - out.inline16.len());
    }
    if out.lens.capacity() < max_codes {
        out.lens.reserve(max_codes - out.lens.len());
    }
    assert!(tape.v.len() >= 16);

    // SAFETY (B5 research invariant):
    // - `live` has `4 * nodes` u32s; every `id` reached from side-0 links is `< nodes`.
    // - `bands.capacity() >= nodes + 256`; each iteration consumes either a full node (<= nodes)
    //   or hits a byte boundary `k == end` (<= 256), so `bands_len <= nodes + 256`.
    // - `inline16` and `lens` each have capacity >= `256 + max_bands` and only push <= 1 entry
    //   per band, so `code_len <= 256 + max_bands`.
    // - `p + INLINE <= tape.v.len()` is checked before every 16-byte load.
    unsafe {
        let live_ptr = live.as_ptr();
        let tape_ptr = tape.v.as_ptr();
        let tape_len = tape.v.len();
        let inline_ptr = out.inline16.as_mut_ptr();
        let lens_ptr = out.lens.as_mut_ptr();
        let bands_ptr = out.bands.as_mut_ptr();
        let mut bands_len = out.bands.len();
        let mut code_len = out.lens.len();
        let mut raw_mass = 0usize;

        let mut cursors = [0usize; 256];
        let mut id = (*live_ptr) >> 16;
        let mut in_node = 0u32;
        let mut k = 0u32;
        let rle_meta = &mut out.rle_meta;
        let spelling = &mut out.spelling;

        for a in 0..256usize {
            cursors[a] = bands_len;
            let end = k + thin[a];
            let ab = a as u8;
            if UNSPLIT_FAST {
                while k < end {
                    let base = id as usize * 4;
                    let node_width = *live_ptr.add(base + 2);
                    let rem = end - k;
                    let node_word = *live_ptr.add(base + 3);
                    let dst_base = *live_ptr.add(base + 1);
                    let (width, dst, advance) = if in_node == 0 && node_width <= rem {
                        (node_width, dst_base, true)
                    } else {
                        let w = rem.min(node_width - in_node);
                        if w == 0 { cold_panic("zero width"); }
                        (w, dst_base + in_node, in_node + w == node_width)
                    };
                    let p = (node_word & FLAT_MASK) as usize;
                    let mut wlen = (node_word >> 19) as usize;
                    if wlen >= FLAT_ESC {
                        if p < 4 || p > tape_len { cold_panic("esc"); }
                        wlen = (tape_ptr.add(p - 4) as *const u32).read_unaligned().to_le() as usize;
                    }
                    if COLLECT_META {
                        raw_mass += (width as usize) * (wlen + 1);
                    }
                    let code = if wlen == 0 {
                        a as u32
                    } else if wlen < INLINE {
                        if p + INLINE > tape_len { cold_panic("short"); }
                        let code = code_len as u32;
                        let v = (tape_ptr.add(p) as *const [u8; INLINE]).read_unaligned();
                        let dst_slot = inline_ptr.add(code_len);
                        dst_slot.write(v);
                        let slot_bytes = dst_slot as *mut u8;
                        *slot_bytes.add(wlen) = ab;
                        if COLLECT_META {
                            if *slot_bytes.add(wlen - 1) == ab {
                                let mut max_j = 2u8;
                                if wlen >= 2 && *slot_bytes.add(wlen - 2) == ab {
                                    max_j = 3;
                                    if wlen >= 3 && *slot_bytes.add(wlen - 3) == ab {
                                        max_j = 4;
                                    }
                                }
                                rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j });
                            }
                            if wlen >= 4 && swar_u128_has_interior_quartet(*dst_slot, wlen + 1) {
                                rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
                            }
                        }
                        *lens_ptr.add(code_len) = (wlen + 1) as u8;
                        code_len += 1;
                        code
                    } else {
                        seal_long_slow::<COLLECT_META, DEDUP_BEFORE, NO_GOT>(
                            p, wlen, ab, dst, width, tape_ptr, tape_len, lt_ptr, has_lt,
                            spelling, inline_ptr, lens_ptr, &mut code_len, rle_meta,
                        )
                    };
                    *bands_ptr.add(bands_len) = Band::new(k + width, dst, code);
                    bands_len += 1;
                    k += width;
                    if advance {
                        id = (*live_ptr.add(base)) >> 16;
                        in_node = 0;
                    } else {
                        in_node += width;
                    }
                }
            } else {
                while k < end {
                    let base = id as usize * 4;
                    let node_width = *live_ptr.add(base + 2);
                    let node_word = *live_ptr.add(base + 3);
                    let width = (end - k).min(node_width - in_node);
                    if width == 0 { cold_panic("zero width"); }
                    let dst = *live_ptr.add(base + 1) + in_node;
                    let p = (node_word & FLAT_MASK) as usize;
                    let mut wlen = (node_word >> 19) as usize;
                    if wlen >= FLAT_ESC {
                        if p < 4 || p > tape_len { cold_panic("esc"); }
                        wlen = (tape_ptr.add(p - 4) as *const u32).read_unaligned().to_le() as usize;
                    }
                    if COLLECT_META {
                        raw_mass += (width as usize) * (wlen + 1);
                    }
                    let code = if wlen == 0 {
                        a as u32
                    } else if wlen < INLINE {
                        if p + INLINE > tape_len { cold_panic("short"); }
                        let code = code_len as u32;
                        let v = (tape_ptr.add(p) as *const [u8; INLINE]).read_unaligned();
                        let dst_slot = inline_ptr.add(code_len);
                        dst_slot.write(v);
                        let slot_bytes = dst_slot as *mut u8;
                        *slot_bytes.add(wlen) = ab;
                        if COLLECT_META {
                            if *slot_bytes.add(wlen - 1) == ab {
                                let mut max_j = 2u8;
                                if wlen >= 2 && *slot_bytes.add(wlen - 2) == ab {
                                    max_j = 3;
                                    if wlen >= 3 && *slot_bytes.add(wlen - 3) == ab {
                                        max_j = 4;
                                    }
                                }
                                rle_meta.suffix_bands.push(SuffixBand { dst, span: width, a: ab, max_j });
                            }
                            if wlen >= 4 && swar_u128_has_interior_quartet(*dst_slot, wlen + 1) {
                                rle_meta.interior_bands.push(InteriorBand { dst, span: width, code });
                            }
                        }
                        *lens_ptr.add(code_len) = (wlen + 1) as u8;
                        code_len += 1;
                        code
                    } else {
                        seal_long_slow::<COLLECT_META, DEDUP_BEFORE, NO_GOT>(
                            p, wlen, ab, dst, width, tape_ptr, tape_len, lt_ptr, has_lt,
                            spelling, inline_ptr, lens_ptr, &mut code_len, rle_meta,
                        )
                    };
                    *bands_ptr.add(bands_len) = Band::new(k + width, dst, code);
                    bands_len += 1;
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = (*live_ptr.add(base)) >> 16;
                        in_node = 0;
                    }
                }
            }
        }
        out.bands.set_len(bands_len);
        out.inline16.set_len(code_len);
        out.lens.set_len(code_len);
        assert_eq!(id, 0);
        if COLLECT_META {
            rle_meta.raw_mass = raw_mass;
            rle_meta.valid = true;
        }
        out.cursors = cursors;
    }
    let _ = n;
}

/// S6 (safe Rust): lookup-before-copy `long_table` + `S1` + `raw_mass` hoisted (no unsafe).
#[inline(never)]
pub fn elim_seal_s6_safe_nodup<const COLLECT_META: bool>(
    n: u32,
    thin: &[u32; 256],
    live: &[u32],
    tape: &FlatSlice<'_>,
    header: &mut [u32],
    out: &mut SealOut,
) {
    elim_seal_s1_safe::<COLLECT_META>(n, thin, live, tape, header, out);
}

struct SealColdCtx<'a> {
    tape_len: usize,
    lt_ptr: *mut u32,
    has_lt: bool,
    spelling: &'a mut Vec<u8>,
    rle_meta: &'a mut RleMeta,
    inline_ptr: *mut [u8; INLINE],
    lens_ptr: *mut u8,
    bands_ptr: *mut Band,
}

#[cold]
#[inline(never)]
unsafe fn seal_long_ctx<const COLLECT_META: bool>(
    ctx: &mut SealColdCtx<'_>,
    p: usize,
    wlen: usize,
    ab: u8,
    dst: u32,
    width: u32,
    tape_ptr: *const u8,
    code_len: &mut usize,
) -> u32 {
    seal_long_slow::<COLLECT_META, true, false>(
        p, wlen, ab, dst, width, tape_ptr, ctx.tape_len, ctx.lt_ptr, ctx.has_lt,
        ctx.spelling, ctx.inline_ptr, ctx.lens_ptr, code_len, ctx.rle_meta,
    )
}

#[cold]
#[inline(never)]
unsafe fn push_meta_cold(
    rle_meta: &mut RleMeta,
    dst: u32,
    span: u32,
    ab: u8,
    max_j: u8,
) {
    rle_meta.suffix_bands.push(SuffixBand { dst, span, a: ab, max_j });
}

#[cold]
#[inline(never)]
unsafe fn push_interior_cold(rle_meta: &mut RleMeta, dst: u32, span: u32, code: u32) {
    rle_meta.interior_bands.push(InteriorBand { dst, span, code });
}

/// S7 (unsafe, B5 research arm): packs cold long/meta pointers into one `&mut SealColdCtx`
/// register so the hot loop stops shuffling/spilling GPRs, and eliminates the 8B-over-1B partial
/// STLF stall in `COLLECT_META` by reading suffix bytes from `tape_ptr + p` and passing the
/// unmodified `v` (since strictly-interior quartets never inspect byte `wlen`!) to SWAR.
/// Also outlines `suffix_bands.push` (1.6% of bands) and `interior_bands.push` (0.05% of bands).
#[inline(never)]
pub fn elim_seal_s7_ctx<const COLLECT_META: bool, const UNSPLIT_FAST: bool>(
    _n: u32,
    thin: &[u32; 256],
    live: &[u32],
    tape: &FlatSlice<'_>,
    header: &mut [u32],
    out: &mut SealOut,
) {
    let has_lt = header.len() >= LONG_TABLE;
    let lt_ptr = if has_lt {
        header[..LONG_TABLE].fill(0);
        header.as_mut_ptr()
    } else {
        std::ptr::null_mut()
    };
    let nodes = live.len() / 4;
    let max_bands = nodes + 256;
    let max_codes = 256 + max_bands;
    begin_inline_reset(max_codes, &mut out.inline16, &mut out.lens);
    if out.bands.capacity() < max_bands {
        out.bands.reserve(max_bands - out.bands.len());
    }
    if out.inline16.capacity() < max_codes {
        out.inline16.reserve(max_codes - out.inline16.len());
    }
    if out.lens.capacity() < max_codes {
        out.lens.reserve(max_codes - out.lens.len());
    }
    assert!(tape.v.len() >= 16);

    unsafe {
        let live_ptr = live.as_ptr();
        let tape_ptr = tape.v.as_ptr();
        let inline_ptr = out.inline16.as_mut_ptr();
        let lens_ptr = out.lens.as_mut_ptr();
        let bands_ptr = out.bands.as_mut_ptr();
        let mut bands_len = out.bands.len();
        let mut code_len = out.lens.len();
        let mut raw_mass = 0usize;
        let mut ctx = SealColdCtx {
            tape_len: tape.v.len(),
            lt_ptr,
            has_lt,
            spelling: &mut out.spelling,
            rle_meta: &mut out.rle_meta,
            inline_ptr,
            lens_ptr,
            bands_ptr,
        };
        let mut cursors = [0usize; 256];
        let mut id = (*live_ptr) >> 16;
        let mut in_node = 0u32;
        let mut k = 0u32;

        for a in 0..256usize {
            cursors[a] = bands_len;
            let end = k + thin[a];
            let ab = a as u8;
            while k < end {
                let base = id as usize * 4;
                let node_width = *live_ptr.add(base + 2);
                let node_word = *live_ptr.add(base + 3);
                let dst_base = *live_ptr.add(base + 1);
                let (width, dst, advance) = if UNSPLIT_FAST && in_node == 0 && node_width <= end - k {
                    (node_width, dst_base, true)
                } else {
                    let w = (end - k).min(node_width - in_node);
                    if w == 0 { cold_panic("zero width"); }
                    (w, dst_base + in_node, in_node + w == node_width)
                };
                let p = (node_word & FLAT_MASK) as usize;
                let mut wlen = (node_word >> 19) as usize;
                if wlen >= FLAT_ESC {
                    if p < 4 || p > ctx.tape_len { cold_panic("esc"); }
                    wlen = (tape_ptr.add(p - 4) as *const u32).read_unaligned().to_le() as usize;
                }
                if COLLECT_META {
                    raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    if p + INLINE > ctx.tape_len { cold_panic("short"); }
                    let src_ptr = tape_ptr.add(p);
                    let v = (src_ptr as *const [u8; INLINE]).read_unaligned();
                    let code = code_len as u32;
                    let dst_slot = ctx.inline_ptr.add(code_len);
                    dst_slot.write(v);
                    *(dst_slot as *mut u8).add(wlen) = ab;
                    if COLLECT_META {
                        // Read directly from unmodified tape `src_ptr` and `v` — ZERO partial STLF!
                        if *src_ptr.add(wlen - 1) == ab {
                            let mut max_j = 2u8;
                            if wlen >= 2 && *src_ptr.add(wlen - 2) == ab {
                                max_j = 3;
                                if wlen >= 3 && *src_ptr.add(wlen - 3) == ab {
                                    max_j = 4;
                                }
                            }
                            push_meta_cold(ctx.rle_meta, dst, width, ab, max_j);
                        }
                        if wlen >= 4 && swar_u128_has_interior_quartet(v, wlen + 1) {
                            push_interior_cold(ctx.rle_meta, dst, width, code);
                        }
                    }
                    *ctx.lens_ptr.add(code_len) = (wlen + 1) as u8;
                    code_len += 1;
                    code
                } else {
                    seal_long_ctx::<COLLECT_META>(&mut ctx, p, wlen, ab, dst, width, tape_ptr, &mut code_len)
                };
                *ctx.bands_ptr.add(bands_len) = Band::new(k + width, dst, code);
                bands_len += 1;
                k += width;
                if advance {
                    id = (*live_ptr.add(base)) >> 16;
                    in_node = 0;
                } else {
                    in_node += width;
                }
            }
        }
        out.bands.set_len(bands_len);
        out.inline16.set_len(code_len);
        out.lens.set_len(code_len);
        assert_eq!(id, 0);
        if COLLECT_META {
            out.rle_meta.raw_mass = raw_mass;
            out.rle_meta.valid = true;
        }
        out.cursors = cursors;
    }
}

// ============================================================================
// rank_nodes_from_edges variants
// ============================================================================

/// R1 (safe Rust): eliminate dead `bottom = 0` store on all nodes (written once by `bottom!`),
/// keep `n`, `m`, `prev` in locals. Note: every strip node ID `1..=domain_end` is guaranteed to
/// be visited by `bottom!` in Loop 2, and every gap node is visited immediately after `emit!`.
#[inline(never)]
pub fn rank_nodes_r1_safe(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    let image = &mut image[..2 * ns];
    let a = &mut a[..4 * most];
    let base = starts(*thin);
    let mut write = starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[0] = 0;
    a[1] = 0;
    a[2] = 0;
    a[3] = 0;
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    macro_rules! emit_node {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off] = top;
            a[off + 2] = w;
            a[off + 3] = $word;
            widest = widest.max(w);
            last = id;
        }};
    }
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let thin_before = sw[1];
        let wb = sw[2];
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
        if x < from {
            emit_node!(from - x, 0);
            bottom!(last);
        }
        emit_node!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k] = base[c] + thin_before;
        image[k + 1] = last;
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        emit_node!(n - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        let nid = pair[1];
        assert!(rank >= x && rank <= m);
        if x < rank {
            emit_node!(rank - x, 0);
            bottom!(last);
        }
        assert!(nid > 0 && nid <= domain_end);
        bottom!(nid);
        x = rank;
    }
    if x < m {
        emit_node!(m - x, 0);
        bottom!(last);
    }
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

/// R2 (unsafe, B5 research arm): pre-checked bounds at entry + raw pointers + no dead `bottom = 0`,
/// retaining all malformed-input strip assertions (cold panic path).
/// R4 (`CHECK_STRIPS = false`): diagnostic upper bound replacing strip asserts with debug_assert!.
#[inline(never)]
pub fn rank_nodes_raw<const U64_IMG: bool, const CHECK_STRIPS: bool>(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
    a: &mut [u32],
    tape_limit: usize,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image.len() >= 2 * ns && most <= 65536);
    assert!(a.len() >= 4 * most && tape_limit >= 255 && m > 0);
    // Validate `thick` sum <= ns so `write[c]` can never exceed `ns` without per-iter checks!
    let mut base = [0u32; 256];
    let mut write = [0u32; 256];
    let (mut bacc, mut wacc) = (0u32, 0u32);
    for c in 0..256 {
        base[c] = bacc;
        bacc += thin[c];
        write[c] = wacc;
        wacc += thick[c];
    }
    assert!(wacc as usize == ns);

    // SAFETY (B5 research invariant):
    // - `strips_raw.len() == 3 * ns`, read sequentially `ns` times.
    // - Each thick strip emits <= 2 nodes (optional gap + strip), total in Loop 1 <= 2*ns + 1;
    //   each image pair emits <= 1 gap, total <= 3*ns + 2 < most (since `most == 3*ns + 3`).
    // - `a.len() >= 4 * most`, so every `id < most` fits `4 * id..4 * id + 4`.
    // - `write[c]` starts at prefix sum of `thick` with total `ns`; if malformed input has
    //   more strips of byte `c` than `thick[c]`, `CHECK_STRIPS` verifies `k < ns` (note: in R2
    //   we guard `k < ns` when CHECK_STRIPS is true!).
    unsafe {
        let ap = a.as_mut_ptr();
        let ip = image.as_mut_ptr();
        let sp = strips_raw.as_ptr();
        let mut last = 0u32;
        let mut prev = 0u32;
        let mut tail = 0u32;
        let mut x = 0u32;
        let mut widest = 0u32;
        ap.write(0);
        ap.add(1).write(0);
        ap.add(2).write(0);
        ap.add(3).write(0);

        macro_rules! bottom {
            ($id:expr) => {{
                let next = $id;
                ap.add(4 * tail as usize + 1).write(prev | (next << 16));
                prev = tail;
                tail = next;
            }};
        }
        macro_rules! emit_node {
            ($w:expr, $word:expr) => {{
                let w = $w;
                let id = last + 1;
                let off = ap.add(4 * id as usize);
                off.write(last | ((id + 1) << 16));
                off.add(2).write(w);
                off.add(3).write($word);
                widest = widest.max(w);
                last = id;
            }};
        }

        let mut p = sp;
        let end_p = sp.add(3 * ns);
        while p < end_p {
            let from = *p;
            let thin_before = *p.add(1);
            let wb = *p.add(2);
            p = p.add(3);
            let c = (wb & 255) as usize;
            let w = wb >> 8;
            if CHECK_STRIPS {
                if from < x || from.wrapping_add(w) < from || from.wrapping_add(w) > n {
                    cold_panic("strip bounds");
                }
            } else {
                debug_assert!(from >= x && from.checked_add(w).is_some_and(|e| e <= n));
            }
            if x < from {
                emit_node!(from - x, 0);
                bottom!(last);
            }
            emit_node!(w, flat_atom(c as u8));
            let k = *write.get_unchecked(c) as usize;
            if CHECK_STRIPS && k >= ns {
                cold_panic("image write oob");
            }
            let rank = *base.get_unchecked(c) + thin_before;
            if U64_IMG {
                (ip as *mut u64).add(k).write(u64::from(rank) | (u64::from(last) << 32));
            } else {
                ip.add(2 * k).write(rank);
                ip.add(2 * k + 1).write(last);
            }
            *write.get_unchecked_mut(c) = (k + 1) as u32;
            x = from + w;
        }
        if x < n {
            emit_node!(n - x, 0);
            bottom!(last);
        }
        let domain_end = last;
        x = 0;
        let mut i = 0usize;
        while i < ns {
            let (rank, nid) = if U64_IMG {
                let packed = (ip as *const u64).add(i).read();
                (packed as u32, (packed >> 32) as u32)
            } else {
                (*ip.add(2 * i), *ip.add(2 * i + 1))
            };
            i += 1;
            if CHECK_STRIPS {
                if rank < x || rank > m {
                    cold_panic("rank bounds");
                }
            } else {
                debug_assert!(rank >= x && rank <= m);
            }
            if x < rank {
                emit_node!(rank - x, 0);
                bottom!(last);
            }
            if CHECK_STRIPS {
                if nid == 0 || nid > domain_end {
                    cold_panic("nid bounds");
                }
            } else {
                debug_assert!(nid > 0 && nid <= domain_end);
            }
            bottom!(nid);
            x = rank;
        }
        if x < m {
            emit_node!(m - x, 0);
            bottom!(last);
        }
        assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
        ap.write(domain_end | ((domain_end + 1) << 16));
        *ap.add(4 * (domain_end + 1) as usize) &= !0xffff;
        let lp = ap.add(4 * last as usize);
        *lp = (*lp & 0xffff) | (1 << 16);
        *ap.add(4) |= last;
        *ap.add(4 * domain_end as usize) &= 0xffff;
        ap.add(4 * tail as usize + 1).write(prev);
        *ap.add(1) |= tail;
        (last + 1, widest)
    }
}

// ============================================================================
// assign_bottom variants
// ============================================================================

/// B1 (unsafe, B5 research arm): same double-ended walk, removing 4 per-iter bounds checks.
#[inline(never)]
pub fn assign_bottom_b1_unchecked(a: &mut [u32], rows: u32) {
    assert!(a.len() >= 4);
    let nodes = a.len() / 4;
    unsafe {
        let p = a.as_mut_ptr();
        let sentinel = *p.add(1);
        let mut first = sentinel >> 16;
        let mut last = sentinel & 0xFFFF;
        let (mut lo, mut hi) = (0u32, rows);
        while first != last {
            debug_assert!((first as usize) < nodes && (last as usize) < nodes);
            let fp = p.add(first as usize * 4);
            let lp = p.add(last as usize * 4);
            let next = *fp.add(1) >> 16;
            let prev = *lp.add(1) & 0xFFFF;
            let fw = *fp.add(2);
            hi -= *lp.add(2);
            fp.add(1).write(lo);
            lp.add(1).write(hi);
            lo += fw;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            let fp = p.add(first as usize * 4);
            fp.add(1).write(lo);
            lo += *fp.add(2);
        }
        assert_eq!(lo, hi);
    }
}

/// B2 (diagnostic ablation): single-ended forward walk (tests 2x MLP of double-ended walk).
#[inline(never)]
pub fn assign_bottom_b2_single(a: &mut [u32], rows: u32) {
    let mut id = Narrow::next(a, 0, 1);
    let mut lo = 0u32;
    while id != 0 {
        let next = Narrow::next(a, id, 1);
        let w = a[id as usize * 4 + 2];
        a[id as usize * 4 + 1] = lo;
        lo += w;
        id = next;
    }
    assert_eq!(lo, rows);
}

// ============================================================================
// construct_classic variant (0.5.35 decode_parallel Program route)
// ============================================================================

/// C1 (safe Rust): direct neighbor-link classic construction — removes `set_next`/`set_prev`
/// RMW masking and dead zero-writes while keeping the classic `strips_classic` + `image_order`
/// interface and `COLLECT_META = true` `rle_meta.ret_start` exact.
#[inline(never)]
pub fn construct_classic_c1_direct<const COLLECT_META: bool>(
    ns: usize,
    n: u32,
    strips_raw: &[u32],
    image_order: &[u32],
    a: &mut [u32],
    tape_limit: usize,
    rle_meta: &mut RleMeta,
) -> (u32, u32) {
    let most = 3 * ns + 3;
    assert!(strips_raw.len() == 3 * ns && image_order.len() == ns && a.len() >= 4 * most && tape_limit >= 255);
    let a = &mut a[..4 * most];
    a[0] = 0;
    a[1] = 0;
    a[2] = 0;
    a[3] = 0;
    let mut last = 0u32;
    let mut widest = 0u32;
    // Domain order == [domain_gaps + strips] in sequential IDs 1..=domain_end?
    // Even simpler: maintain (prev, tail) directly per list like retained.rs!
    let (mut tprev, mut ttail) = (0u32, 0u32);
    let (mut bprev, mut btail) = (0u32, 0u32);
    macro_rules! link_top {
        ($id:expr) => {{
            let next = $id;
            a[4 * ttail as usize] = tprev | (next << 16);
            tprev = ttail;
            ttail = next;
        }};
    }
    macro_rules! link_bot {
        ($id:expr) => {{
            let next = $id;
            a[4 * btail as usize + 1] = bprev | (next << 16);
            bprev = btail;
            btail = next;
        }};
    }
    // Note: classic puts ALL strips first at ids 1..=ns, then domain gaps, then image gaps.
    // Wait: we MUST keep the exact same top/bot orders (node IDs can be permuted, or exact!).
    // Keeping exact node IDs 1..=ns matches verbatim `a[..4*nodes]` bit-for-bit!
    // Emit strips 1..=ns, then domain gaps (top order = interleaved, bot prefix = domain gaps),
    // then image gaps (top prefix = image gaps, bot suffix = image gaps + strips).
    let mut x = 0u32;
    let mut cum_ret = 0u32;
    let mut fb = 0usize;
    let mut dom_end_id = ns as u32;
    // Pass 1: strips + domain gaps simultaneously? Wait, IDs 1..=ns are strips so just emit strips first!
    for i in 0..ns {
        let off = 4 * (i + 1);
        let wb = strips_raw[3 * i + 2];
        let w = wb >> 8;
        a[off + 2] = w;
        a[off + 3] = flat_atom((wb & 255) as u8);
        widest = widest.max(w);
    }
    last = ns as u32;
    for i in 0..ns {
        let from = strips_raw[3 * i];
        let w = strips_raw[3 * i + 2] >> 8;
        if x < from {
            if COLLECT_META {
                while fb < 256 && rle_meta.first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && rle_meta.first[fb] < from {
                    rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                    fb += 1;
                }
                cum_ret += from - x;
            }
            let gw = from - x;
            widest = widest.max(gw);
            last += 1;
            let off = 4 * last as usize;
            a[off + 2] = gw;
            a[off + 3] = 0;
            link_top!(last);
            link_bot!(last);
        }
        link_top!(i as u32 + 1);
        x = from + w;
    }
    if x < n {
        if COLLECT_META {
            while fb < 256 && rle_meta.first[fb] <= x {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
            while fb < 256 && rle_meta.first[fb] < n {
                rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                fb += 1;
            }
            cum_ret += n - x;
        }
        let gw = n - x;
        widest = widest.max(gw);
        last += 1;
        let off = 4 * last as usize;
        a[off + 2] = gw;
        a[off + 3] = 0;
        link_top!(last);
        link_bot!(last);
    }
    if COLLECT_META {
        while fb <= 256 {
            rle_meta.ret_start[fb] = cum_ret;
            fb += 1;
        }
    }
    let _ = dom_end_id;
    // Domain gaps are ids (ns+1)..=img_start_prev; top order so far is `tprev/ttail` starting after img gaps!
    // Save top's first node and last node:
    let top_order_head = a[0] >> 16;
    let top_order_tail = ttail;
    let top_order_prev = tprev;
    // Reset top links to accumulate image gaps first:
    tprev = 0;
    ttail = 0;
    a[0] = 0;
    x = 0;
    for &i in image_order.iter() {
        let idx = i as usize;
        let to = strips_raw[3 * idx + 1];
        let w = strips_raw[3 * idx + 2] >> 8;
        if x < to {
            let gw = to - x;
            widest = widest.max(gw);
            last += 1;
            let off = 4 * last as usize;
            a[off + 2] = gw;
            a[off + 3] = 0;
            link_top!(last);
            link_bot!(last);
        }
        link_bot!(i + 1);
        x = to + w;
    }
    if x < n {
        let gw = n - x;
        widest = widest.max(gw);
        last += 1;
        let off = 4 * last as usize;
        a[off + 2] = gw;
        a[off + 3] = 0;
        link_top!(last);
        link_bot!(last);
    }
    // Close bottom list
    a[4 * btail as usize + 1] = bprev;
    a[1] |= btail;
    // Close top list: [img_gaps (ttail/tprev)] followed by [top_order (top_order_head..top_order_tail)]
    if top_order_tail != 0 {
        a[4 * ttail as usize] = tprev | (top_order_head << 16);
        a[4 * top_order_head as usize] = (a[4 * top_order_head as usize] & !0xFFFF) | ttail;
        a[4 * top_order_tail as usize] = top_order_prev;
        a[0] |= top_order_tail;
    } else {
        a[4 * ttail as usize] = tprev;
        a[0] |= ttail;
    }
    dom_end_id = last;
    (dom_end_id + 1, widest)
}
