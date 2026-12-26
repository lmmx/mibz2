//! Relabel before wiring so the bounded short-kernel test is also dispatch.
//! Dense compaction leaves the code count unchanged. The width-ordinal arm
//! keeps a dense rollback image for the exceptional edit-capacity exit.
#![forbid(unsafe_code)]

use super::{interval_rle, Band, Kernel, INLINE, LONG};
use interval_rle::InteriorBand;

pub(super) const STRIPES: bool = SQ_STRIPES;
pub(super) const SLOTS: usize = 16 * 512;
pub(super) const PACKED: usize = SLOTS * 8 + 8;
type Slot = [u8; INLINE];

#[inline(always)]
fn count(key: &'static str, n: usize) {
    #[cfg(feature = "sq-count")]
    crate::sq::inc(key, n);
    #[cfg(not(feature = "sq-count"))]
    let _ = (key, n);
}

#[derive(Default)]
pub(super) struct Layout {
    pub(super) first: usize,
    pub(super) exhausted: bool,
    pub(super) packed: Vec<u8>,
    forward: Vec<u16>,
    spare: Vec<Slot>,
    tags: Vec<u8>,
}

impl Layout {
    pub(super) fn clear(&mut self) {
        self.first = 0;
        self.exhausted = false;
    }

    pub(super) fn begin(&mut self, dict: &mut Vec<Slot>, lens: &mut Vec<u8>) {
        self.clear();
        if STRIPES {
            // A successful capture rotates the previous Program's sparse
            // vectors into Kernel. Recover that capacity before the stock
            // literal initializer resets this job's dense vectors.
            std::mem::swap(dict, &mut self.spare);
            std::mem::swap(lens, &mut self.tags);
        }
    }

    pub(super) fn assign(
        &mut self,
        stop: usize,
        dict: &mut Vec<Slot>,
        lens: &mut Vec<u8>,
        bands: &mut [Band],
        interior: &mut [InteriorBand],
    ) {
        let n = dict.len();
        if n != lens.len() || n < 256 || n > stop || stop > 65535 {
            return;
        }
        // Each of the first 256 codes remains its original literal.
        debug_assert!(lens[..256].iter().all(|&x| x == 1));
        count("dict_start", n);
        if STRIPES && n - 256 + SLOTS > stop {
            count("seal_decline", 1);
            return;
        }
        self.forward.clear();
        if STRIPES {
            self.stripes(dict, lens);
        } else {
            self.compact(dict, lens);
        }
        translate(&self.forward, bands, interior);
        count("band_relabel", bands.len());
        count("interior_relabel", interior.len());
        count("dict_end", lens.len());
        count("short_bound", self.first);
        debug_assert!(lens.len() <= stop);
    }

    fn compact(&mut self, dict: &mut [Slot], lens: &mut [u8]) {
        self.forward.extend(0..lens.len() as u16);
        let mut hi = lens.len();
        let mut lo = 256;
        while lo < hi {
            if lens[lo] != LONG {
                lo += 1;
            } else {
                hi -= 1;
                if lens[hi] != LONG {
                    dict.swap(lo, hi);
                    lens.swap(lo, hi);
                    // Distinct pairs. Neither ID was previously moved.
                    self.forward.swap(lo, hi);
                    count("swaps", 1);
                    lo += 1;
                }
            }
        }
        self.first = hi;
        debug_assert!(lens[..hi].iter().all(|&w| w <= 16));
        debug_assert!(lens[hi..].iter().all(|&w| w == LONG));
    }

    fn stripes(&mut self, dict: &mut Vec<Slot>, lens: &mut Vec<u8>) {
        // Holes never receive an edge. Clear their tags for the regular
        // fallback and keep all their old, initialized payload bytes.
        count("spare_zero", SLOTS.saturating_sub(self.spare.len()) * 16);
        count("tag_zero", SLOTS);
        count("packed_zero", PACKED.saturating_sub(self.packed.len()));
        self.spare.resize(SLOTS, [0; INLINE]);
        self.tags.clear();
        self.tags.resize(SLOTS, 0);
        self.packed.resize(PACKED, 0);
        self.forward.reserve(dict.len());
        let mut next = [0usize; 16];
        for (slot, &w) in dict.iter().zip(lens.iter()) {
            if (1..=16).contains(&w) {
                let class = w as usize - 1;
                let cells = if w <= 8 { 1 } else { 2 };
                let i = next[class];
                if i + cells <= 512 {
                    let token = class * 512 + i;
                    next[class] = i + cells;
                    self.forward.push(token as u16);
                    self.spare[token] = *slot;
                    self.tags[token] = w;
                    // A small entry must leave its neighbour untouched.
                    let off = token * 8;
                    if w <= 8 {
                        self.packed[off..off + 8].copy_from_slice(&slot[..8]);
                    } else {
                        self.packed[off..off + 16].copy_from_slice(slot);
                    }
                    count("ordinal_bytes", cells * 8);
                    count("ordinals", 1);
                    continue;
                }
                count("ordinal_overflow", 1);
            }
            self.forward.push(self.tags.len() as u16);
            self.tags.push(w);
            self.spare.push(*slot);
        }
        self.first = SLOTS;
        std::mem::swap(dict, &mut self.spare);
        std::mem::swap(lens, &mut self.tags);
    }

    fn exchange(&mut self, o: &mut Kernel, m: usize, bits: u32, to_dense: bool) {
        let back;
        let map: &[u16] = if to_dense {
            back = self.inverse(o.lens.len());
            &back
        } else {
            &self.forward
        };
        let mask = (1u32 << bits) - 1;
        for e in &mut o.edges[..m] {
            let id = map[(*e >> bits) as usize];
            assert_ne!(id, u16::MAX);
            *e = (u32::from(id) << bits) | (*e & mask);
        }
        translate(map, &mut o.bands, &mut o.rle_meta.interior_bands);
        std::mem::swap(&mut o.inline16, &mut self.spare);
        std::mem::swap(&mut o.lens, &mut self.tags);
    }

    fn inverse(&self, len: usize) -> Vec<u16> {
        let mut inverse = vec![u16::MAX; len];
        for (i, &v) in self.forward.iter().enumerate() {
            assert_eq!(inverse[v as usize], u16::MAX);
            inverse[v as usize] = i as u16;
        }
        inverse
    }
}

fn translate(map: &[u16], bands: &mut [Band], interior: &mut [InteriorBand]) {
    for b in bands {
        *b = Band::new(b.end(), b.dst(), u32::from(map[b.code() as usize]));
    }
    for b in interior {
        b.code = u32::from(map[b.code as usize]);
    }
}

// An ordinal dictionary may exhaust the reserved payload during editing.
// The first attempt restores every changed row and suffix on refusal.
// Translate the pristine image back to the original code space and run
// the same editor there. A second refusal must restore the sparse image
// too, as required by Program::capture.
pub(super) fn edit(o: &mut Kernel, n: usize, m: usize, root: u32, bits: u32) -> Option<usize> {
    let ans = interval_rle::edited_length(o, n, m, root, bits);
    if STRIPES && ans.is_none() && o.rle_meta.layout.exhausted && o.rle_meta.layout.first == SLOTS {
        count("retry", 1);
        let mut layout = std::mem::take(&mut o.rle_meta.layout);
        layout.exchange(o, m, bits, true);
        let retry = interval_rle::edited_length(o, n, m, root, bits);
        if retry.is_some() {
            layout.clear();
        } else {
            layout.exchange(o, m, bits, false);
        }
        o.rle_meta.layout = layout;
        return retry;
    }
    ans
}
