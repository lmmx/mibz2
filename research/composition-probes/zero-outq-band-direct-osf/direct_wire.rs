//! M1: Strip-only Pass 1 + Direct Interval-Cursor Band Wiring into `edges` (Zero `OutQ16`).
//!
//! `M1d` eliminates the `w == 1 / w == 2 / w <= 4` branch mispredicts (+650K Bcm seen in `M1b`)
//! by executing a single 16-byte branchless `[u32; 4]` iota store whenever `w <= 4 && c.rem >= 4`
//! (~90% of all thin runs), staying strictly within the current band `[dst..dst+rem)`.
//!
//! 100% `#![forbid(unsafe_code)]`.
#![forbid(unsafe_code)]

use super::{Band, Cap, First, StripState, LIMIT};

/// Compact 16-byte per-byte wiring cursor (256 * 16 B = 4 KiB, L1d-resident).
#[derive(Clone, Copy, Default)]
#[repr(C, align(16))]
struct BandCur {
    dst: u32,
    rem: u32,
    pack: u32,
    bi: u32,
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick_strip_only(
    records: &[u16],
    rec_start: usize,
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    thin: &mut [u32; 256],
    st: &mut StripState<'_>,
    mark_thick_rec: &mut usize,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
            st.merged += 1;
        }
    }
    let thin_a = thin[a];
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        *mark_thick_rec = rec_start;
        thin[a] = thin_a + 1;
        m += 1;
        if p + 1 < end {
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a + 1);
        }
    }
    (i, m, pos + width)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn scan_strips_chunk<const NO_MARK: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    thin: &mut [u32; 256],
    st: &mut StripState<'_>,
    mark_thick_rec: &mut usize,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec_start = i;
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            thin[a] += w;
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick_strip_only(
                records,
                rec_start,
                i,
                rec,
                w,
                a,
                p,
                thin,
                st,
                mark_thick_rec,
                m,
                pos,
            );
        }
    }
    (i, m, pos)
}

/// Strip-only Pass 1 for injective `Runs` (`limit == LIMIT`): ZERO writes to `out`, ZERO `OutQ16`!
#[inline(never)]
pub(super) fn construct_first_strip_only(
    edges: &mut Vec<u32>,
    records: &[u16],
    p: u32,
    cap: Cap,
) -> (First, usize, usize) {
    const BATCH: usize = 256;
    let mut thin = [0u32; 256];
    let mut st = StripState {
        edges,
        ns: 0,
        cap_strips: cap.strips,
        thick: [0; 256],
        thick_rows: [0; 256],
        mark: 0,
        mark_byte: 0,
        merged: 0,
    };
    let mut mark_thick_rec = usize::MAX;
    let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
    let total_recs = records.len();
    while i < total_recs {
        let end_i = (i + BATCH).min(total_recs);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        (i, m, pos) = if no_mark {
            scan_strips_chunk::<true>(
                records, i, end_i, p, &mut thin, &mut st, &mut mark_thick_rec, m, pos,
            )
        } else {
            scan_strips_chunk::<false>(
                records, i, end_i, p, &mut thin, &mut st, &mut mark_thick_rec, m, pos,
            )
        };
    }
    let f = First {
        thick_rows: st.thick_rows,
        thin,
        thick: st.thick,
        m,
        mark: st.mark,
        mark_byte: st.mark_byte,
        runs: total_recs - st.merged,
    };
    (f, st.ns, mark_thick_rec)
}

#[inline(always)]
fn write_interval(dst: &mut [u32], mut val: u32) {
    for e in dst {
        *e = val;
        val = val.wrapping_add(1);
    }
}

/// Cold handler when `w > 4` or `c.rem < 4` (only ~10% of thin runs in `M1d`), or `w > c.rem` in `M1a`.
#[cold]
#[inline(never)]
fn wire_slow(
    edges: &mut [u32],
    bands: &[Band],
    c: &mut BandCur,
    bits: u32,
    mut m: u32,
    mut w: u32,
) -> u32 {
    if w <= c.rem {
        let dst = c.dst as usize;
        write_interval(&mut edges[dst..dst + w as usize], c.pack | m);
        c.dst += w;
        c.rem -= w;
        return m + w;
    }
    while w > 0 {
        let take = w.min(c.rem);
        if take > 0 {
            let dst = c.dst as usize;
            write_interval(&mut edges[dst..dst + take as usize], c.pack | m);
            c.dst += take;
            c.rem -= take;
            m += take;
            w -= take;
        }
        if c.rem == 0 && w > 0 {
            let prev_end = bands[c.bi as usize].end();
            let bi = c.bi as usize + 1;
            let b = bands[bi];
            c.bi = bi as u32;
            c.dst = b.dst();
            c.rem = b.end() - prev_end;
            c.pack = b.code() << bits;
        }
    }
    m
}

/// Direct Interval-Cursor Band Wiring: consumes injective `records` directly into `edges[0..m]`
/// using a 4 KiB L1d-hot `[BandCur; 256]` array. ZERO `OutQ16` reads or writes.
///
/// When `SIMD4 == true` (`M1d`), any thin run with `w <= 4 && c.rem >= 4` (~90% of thin runs)
/// executes a single branchless 16-byte `[u32; 4]` store inside the current band, eliminating
/// the `w == 1 / w == 2 / w <= 4` branch mispredicts completely.
#[inline(never)]
pub(super) fn wire_direct_from_records<const SIMD4: bool, const HAS_THICK_MARK: bool>(
    records: &[u16],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark_thick_rec: usize,
    edges: &mut [u32],
) {
    let mut cur = [BandCur::default(); 256];
    let nb = bands.len();
    for a in 0..256 {
        let bi = cursors[a];
        let end = cursors.get(a + 1).copied().unwrap_or(nb);
        if bi < end {
            let b = bands[bi];
            let prev_end = if bi == 0 { 0 } else { bands[bi - 1].end() };
            cur[a] = BandCur {
                dst: b.dst(),
                rem: b.end() - prev_end,
                pack: b.code() << bits,
                bi: bi as u32,
            };
        }
    }

    let mut i = 0usize;
    let mut m = 0u32;
    let total = records.len();
    while i < total {
        let rec_start = i;
        let rec = records[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if SIMD4 {
            // Fast path: w <= 4 (92.5% of thin runs, 81.7% of ALL records!) and c.rem >= 4!
            // Notice: combining w <= 4 ALSO handles w <= LIMIT in ONE branch for 81.7% of records!
            if w <= 4 {
                let c = &mut cur[a];
                if c.rem >= 4 {
                    let dst = c.dst as usize;
                    let v0 = c.pack | m;
                    let quad = [
                        v0,
                        v0.wrapping_add(1),
                        v0.wrapping_add(2),
                        v0.wrapping_add(3),
                    ];
                    edges[dst..dst + 4].copy_from_slice(&quad);
                    c.dst = (dst as u32) + w;
                    c.rem -= w;
                    m += w;
                } else {
                    m = wire_slow(edges, bands, c, bits, m, w);
                }
            } else if w <= LIMIT {
                let c = &mut cur[a];
                m = wire_slow(edges, bands, c, bits, m, w);
            } else {
                if w == 127 {
                    let c_hi = rec & 0xFF00;
                    while i < total && (records[i] & 0xFF00) == c_hi {
                        i += 1;
                    }
                }
                if HAS_THICK_MARK && rec_start == mark_thick_rec {
                    let c = &mut cur[a];
                    m = wire_slow(edges, bands, c, bits, m, 1);
                }
            }
        } else if w <= LIMIT {
            let c = &mut cur[a];
            if w <= c.rem {
                let dst = c.dst as usize;
                let pack_m = c.pack | m;
                if w == 1 {
                    edges[dst] = pack_m;
                } else {
                    write_interval(&mut edges[dst..dst + w as usize], pack_m);
                }
                c.dst = (dst as u32) + w;
                c.rem -= w;
                m += w;
            } else {
                m = wire_slow(edges, bands, c, bits, m, w);
            }
        } else {
            if w == 127 {
                let c_hi = rec & 0xFF00;
                while i < total && (records[i] & 0xFF00) == c_hi {
                    i += 1;
                }
            }
            if HAS_THICK_MARK && rec_start == mark_thick_rec {
                let c = &mut cur[a];
                m = wire_slow(edges, bands, c, bits, m, 1);
            }
        }
    }
}
