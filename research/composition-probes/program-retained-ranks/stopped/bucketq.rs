//! Research (`bucket-queues`): the thin-rank queues at their own F-bucket addresses.
//!
//! The front has already counted each byte's rows (`Runs::counts`), and a byte's retained rows
//! are at most its rows. So byte `a`'s queue can start at `C[a] + GUARD * a` and never reach the
//! next one: no chunk links, no overflow chunks, no capacity check a run, and the wiring reads
//! one contiguous slice a byte. The address range is about `2n` bytes, zeroed on demand, of which
//! a block touches `2m` bytes and at most one partial page at each end of a queue.
//!
//! A queue keeps a rank's low 16 bits, as `outq` does: `cuts` records every queue's position when
//! the retained rows reach a multiple of 2^16.

use super::{interval_rle, Band, LIMIT};
use std::arch::x86_64 as arch;

const EPOCH: u32 = 1 << 16;
/// A 32-byte store of 16 ranks starts inside its queue and ends inside its guard
const GUARD: usize = 16;
const BATCH: usize = 256;

#[derive(Default)]
pub(super) struct BucketQ {
    q: Vec<u16>,
    base: Vec<u32>,
    cuts: Vec<[u32; 256]>,
}

/// What the first pass found
pub(super) struct Pass1 {
    pub(super) thin: [u32; 256],
    pub(super) thick: [u32; 256],
    pub(super) m: u32,
    pub(super) mark: u32,
    pub(super) mark_byte: u8,
    pub(super) merged: usize,
    /// strips, three words each: first row, retained rows of the byte before it, width << 8 | byte
    pub(super) ns: usize,
}

struct Strips<'a> {
    words: &'a mut Vec<u32>,
    ns: usize,
    cap: usize,
    thick: [u32; 256],
    rows: u32,
}

impl Strips<'_> {
    #[inline(always)]
    fn push(&mut self, a: usize, from: u32, w: u32, thin: u32) {
        if self.ns < self.cap {
            let at = 3 * self.ns;
            if self.words.len() < at + 3 {
                self.grow(at);
            }
            self.words[at..at + 3].copy_from_slice(&[from, thin, (w << 8) | a as u32]);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.rows += w;
    }

    #[cold]
    #[inline(never)]
    fn grow(&mut self, at: usize) {
        let need = (at + 3).max(2 * self.words.len()).max(1024);
        self.words.resize(need, 0);
    }
}

impl BucketQ {
    /// Room for the queues of a block with these byte counts, or false on a refused allocation
    fn reserve(&mut self, counts: &[u32; 256]) -> bool {
        self.base.clear();
        let mut at = 0usize;
        for &c in counts {
            self.base.push(at as u32);
            at += c as usize + GUARD;
        }
        if self.q.len() < at {
            // a fresh zeroed vector: its pages are touched only where a queue is written
            self.q = Vec::new();
            self.q = vec![0u16; at];
        }
        at <= (u32::MAX >> 1) as usize
    }

    /// The first pass. `None` past either cap.
    ///
    /// # Safety
    /// AVX2 is available. `records` are the records of a trusted, injective `Runs` whose
    /// per-byte rows are `counts`: each record is 1 to 127 rows and byte `a`'s sum to `counts[a]`.
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    pub(super) unsafe fn pass1(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        p: u32,
        cap_m: u32,
        cap_strips: usize,
        words: &mut Vec<u32>,
    ) -> Option<Pass1> {
        if !self.reserve(counts) {
            return None;
        }
        self.cuts.clear();
        let base: &[u32; 256] = self.base[..].try_into().unwrap();
        let mut cur = *base;
        let q = self.q.as_mut_ptr();
        let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
        let mut st = Strips {
            words,
            ns: 0,
            cap: cap_strips,
            thick: [0; 256],
            rows: 0,
        };
        let (mut i, mut m, mut mark, mut mark_byte, mut merged) = (0usize, 0u32, 0u32, 0u8, 0);
        while i < records.len() {
            let end = (i + BATCH).min(records.len());
            let pos = m + st.rows;
            // neither the primary row nor a 2^16 boundary can fall in this batch
            let plain = (pos > p || p - pos >= (end - i) as u32 * 127)
                && (m & (EPOCH - 1)) + (end - i) as u32 * LIMIT < EPOCH;
            if plain {
                while i < end {
                    let rec = *records.get_unchecked(i);
                    let w = u32::from(rec & 0xFF);
                    if w > LIMIT {
                        break;
                    }
                    let a = usize::from(rec >> 8);
                    let c = *cur.get_unchecked(a);
                    // SAFETY: the rows of `a` before this record number less than `counts[a]`,
                    // so `c < base[a] + counts[a]` and `c + 16` is within the guard after
                    // `a`'s queue, inside `q`.
                    let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                    arch::_mm256_storeu_si256(q.add(c as usize).cast(), v);
                    *cur.get_unchecked_mut(a) = c + w;
                    m += w;
                    i += 1;
                }
                if i == end {
                    continue;
                }
            }
            while i < end {
                let rec = records[i];
                let mut w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    {
                        let pos = m + st.rows;
                        if p.wrapping_sub(pos) < w {
                            mark = m + (p - pos);
                            mark_byte = a as u8;
                        }
                        for _ in 0..w {
                            // SAFETY: as above, one rank at a time
                            *q.add(cur[a] as usize) = m as u16;
                            cur[a] += 1;
                            m += 1;
                            if m % EPOCH == 0 {
                                self.cuts.push(cur);
                            }
                        }
                    }
                } else {
                    let pos = m + st.rows;
                    if w == 127 {
                        while i < records.len() && usize::from(records[i] >> 8) == a {
                            w += u32::from(records[i] & 0xFF);
                            i += 1;
                            merged += 1;
                        }
                    }
                    let thin = cur[a] - base[a];
                    if p.wrapping_sub(pos) >= w {
                        st.push(a, pos, w, thin);
                    } else {
                        if pos < p {
                            st.push(a, pos, p - pos, thin);
                        }
                        mark = m;
                        mark_byte = a as u8;
                        // SAFETY: the primary is one of `a`'s rows
                        *q.add(cur[a] as usize) = m as u16;
                        cur[a] += 1;
                        m += 1;
                        if m % EPOCH == 0 {
                            self.cuts.push(cur);
                        }
                        if p + 1 < pos + w {
                            st.push(a, p + 1, pos + w - p - 1, thin + 1);
                        }
                    }
                    if plain {
                        break;
                    }
                }
            }
            if m > cap_m || st.ns > cap_strips {
                return None;
            }
        }
        Some(Pass1 {
            thin: std::array::from_fn(|a| cur[a] - base[a]),
            thick: st.thick,
            m,
            mark,
            mark_byte,
            merged,
            ns: st.ns,
        })
    }

    /// `edges[dst..] = code | rank` for every band, each byte's ranks read from one slice
    ///
    /// # Safety
    /// AVX2 is available
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    pub(super) unsafe fn wire(
        &self,
        bands: &[Band],
        cursors: &[usize; 256],
        bits: u32,
        edges: &mut [u32],
        meta: &mut interval_rle::RleMeta,
    ) {
        let mask = (1u32 << bits) - 1;
        let mut k = 0u32;
        for a in 0..256 {
            meta.aa_band_starts[a] = meta.aa_bands.len() as u32;
            let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
            let own = &bands[cursors[a]..end];
            if own.is_empty() {
                continue;
            }
            let mut q = self.base[a] as usize;
            let mut e = 0usize;
            let cut = |e: usize| self.cuts.get(e).map_or(usize::MAX, |c| c[a] as usize);
            let mut next = cut(0);
            let (lo, hi) = (meta.ret_start[a], meta.ret_start[a + 1]);
            for &b in own {
                let span = (b.end() - k) as usize;
                let (dst, pack) = (b.dst() as usize, b.code() << bits);
                let row = &mut edges[dst..dst + span];
                if q + span <= next {
                    fill(row, &self.q[q..q + span], pack | (e as u32) << 16);
                    q += span;
                } else {
                    let mut at = 0;
                    while at < span {
                        while q >= next {
                            e += 1;
                            next = cut(e);
                        }
                        let take = (span - at).min(next - q);
                        fill(
                            &mut row[at..at + take],
                            &self.q[q..q + take],
                            pack | (e as u32) << 16,
                        );
                        q += take;
                        at += take;
                    }
                }
                if lo < hi {
                    let (y_first, y_last) = (row[0] & mask, row[span - 1] & mask);
                    if y_last >= lo && y_first < hi {
                        meta.aa_bands.push(interval_rle::AaBand {
                            dst: dst as u32,
                            span: span as u32,
                            y_first,
                            y_last,
                        });
                    }
                }
                k = b.end();
            }
        }
        meta.aa_band_starts[256] = meta.aa_bands.len() as u32;
    }
}

/// `dst[i] = hi | src[i]`, the tail as one overlapping vector
///
/// # Safety
/// AVX2 is available
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill(dst: &mut [u32], src: &[u16], hi: u32) {
    let n = dst.len();
    assert_eq!(src.len(), n);
    let (d, s) = (dst.as_mut_ptr(), src.as_ptr());
    // SAFETY: every 8- or 4-wide access starts at most that many entries before `n`
    if n >= 8 {
        let h = arch::_mm256_set1_epi32(hi as i32);
        let put = |i: usize| {
            let v = arch::_mm256_cvtepu16_epi32(arch::_mm_loadu_si128(s.add(i).cast()));
            arch::_mm256_storeu_si256(d.add(i).cast(), arch::_mm256_or_si256(v, h));
        };
        let mut i = 0;
        while i < n - 8 {
            put(i);
            i += 8;
        }
        put(n - 8);
    } else if n >= 4 {
        let h = arch::_mm_set1_epi32(hi as i32);
        for i in [0, n - 4] {
            let v = arch::_mm_cvtepu16_epi32(arch::_mm_loadl_epi64(s.add(i).cast()));
            arch::_mm_storeu_si128(d.add(i).cast(), arch::_mm_or_si128(v, h));
        }
    } else if n > 0 {
        // one to three rows without a branch on which: indices clamped to the last
        let (i1, i2) = (usize::from(n >= 2), n - 1);
        let (v0, v1, v2) = (*s, *s.add(i1), *s.add(i2));
        *d = hi | u32::from(v0);
        *d.add(i1) = hi | u32::from(v1);
        *d.add(i2) = hi | u32::from(v2);
    }
}
