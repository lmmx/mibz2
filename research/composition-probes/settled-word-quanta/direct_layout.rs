//! Width classes allocated while the existing seal emits its bands.
//! Dense numbering only has to be reconstructed on a cold refusal.
#![forbid(unsafe_code)]

use super::{interval_rle, Band, Kernel, INLINE, LONG};
use interval_rle::InteriorBand;

pub(super) const STRIPES: bool = true;
pub(super) const SLOTS: usize = 17 * 512;
pub(super) const PACKED: usize = 4 * SLOTS + INLINE;
type Slot = [u8; INLINE];

#[inline(always)]
fn count(key: &'static str, n: usize) {
    #[cfg(feature = "sq-count")]
    crate::sq::inc(key, n);
    #[cfg(not(feature = "sq-count"))]
    let _ = (key, n);
}

const fn literals() -> [Slot; 256] {
    let mut a = [[0; INLINE]; 256];
    let mut i = 0;
    while i < 256 {
        a[i][0] = i as u8;
        i += 1;
    }
    a
}

const fn small_literals() -> [u8; 1024] {
    let mut a = [0; 1024];
    let mut i = 0;
    while i < 256 {
        a[4 * i] = i as u8;
        i += 1;
    }
    a
}

static LITERALS: [Slot; 256] = literals();
static CELLS: [u8; 1024] = small_literals();

#[derive(Default)]
pub(super) struct Layout {
    pub(super) first: usize,
    pub(super) raw_end: usize,
    pub(super) certified: bool,
    pub(super) exhausted: bool,
    pub(super) packed: Vec<u8>,
    next: [u16; 17],
    assigned: usize,
    forward: Vec<u16>,
    spare: Vec<Slot>,
    tags: Vec<u8>,
}

impl Layout {
    pub(super) fn clear(&mut self) {
        self.first = 0;
        self.raw_end = 0;
        self.certified = false;
        self.exhausted = false;
        self.assigned = 0;
    }

    pub(super) fn begin(&mut self, nodes: usize, dict: &mut Vec<Slot>, lens: &mut Vec<u8>) -> bool {
        self.clear();
        count("preflight", 1);
        if !cfg!(feature = "spell-inline-long") || nodes > 65535 - 256 - SLOTS {
            count("early_dense", 1);
            return false;
        }
        count("direct_seal", 1);
        count("preflight_nodes", nodes);
        self.first = SLOTS;
        self.certified = true;
        self.next = [0; 17];
        self.next[0] = 256;
        self.next[1] = 256;
        count("spare_zero", 16 * SLOTS.saturating_sub(dict.len()));
        count("packed_zero", PACKED.saturating_sub(self.packed.len()));
        dict.resize(SLOTS, [0; INLINE]);
        lens.clear();
        lens.resize(SLOTS, 0);
        self.packed.resize(PACKED, 0);
        // Keep the ordinary literals for the original emitter and the
        // next job even when no raw code refers to them in this image.
        dict[..256].copy_from_slice(&LITERALS);
        dict[512..768].copy_from_slice(&LITERALS);
        lens[..256].fill(1);
        lens[512..768].fill(1);
        self.packed[2048..3072].copy_from_slice(&CELLS);
        true
    }

    #[inline(always)]
    fn place(&mut self, slot: &Slot, w: u8) -> Option<usize> {
        let width = w as usize;
        let cursor = self.next.get_mut(width)?;
        let at = *cursor;
        if at > 508 {
            return None;
        }
        *cursor = at + (u16::from(w) + 3) / 4;
        let id = width * 512 + at as usize;
        self.packed[4 * id..4 * id + INLINE].copy_from_slice(slot);
        count("short_writes", 1);
        Some(id)
    }

    #[inline(always)]
    pub(super) fn insert(
        &mut self,
        slot: Slot,
        w: u8,
        dict: &mut Vec<Slot>,
        lens: &mut Vec<u8>,
    ) -> u32 {
        if let Some(id) = self.place(&slot, w) {
            dict[id] = slot;
            lens[id] = w;
            self.assigned += 1;
            count("direct_short", 1);
            id as u32
        } else {
            self.certified = false;
            count("seal_overflow", 1);
            let code = lens.len() as u32;
            dict.push(slot);
            lens.push(w);
            code
        }
    }

    // The ordinary producer assigns each nonliteral its next dense
    // index at first use. Only exact LONG hits reuse an existing one.
    #[cold]
    fn reconstruct(&mut self, dict: &[Slot], lens: &[u8], bands: &[Band]) -> Vec<u16> {
        let mut inverse = vec![u16::MAX; lens.len()];
        self.forward.clear();
        self.spare.clear();
        self.tags.clear();
        for i in 0..256 {
            let token = i + 512;
            inverse[token] = i as u16;
            self.forward.push(token as u16);
            self.spare.push(dict[token]);
            self.tags.push(1);
        }
        for b in bands {
            let i = b.code() as usize;
            if inverse[i] == u16::MAX {
                inverse[i] = self.forward.len() as u16;
                self.forward.push(i as u16);
                self.spare.push(dict[i]);
                self.tags.push(lens[i]);
            }
        }
        assert_eq!(self.forward.len(), self.ordinary(lens.len()));
        count("cold_bands", bands.len());
        inverse
    }

    #[inline(always)]
    fn ordinary(&self, n: usize) -> usize {
        256 + self.assigned + (n - SLOTS)
    }

    pub(super) fn finish(
        &mut self,
        stop: usize,
        dict: &mut Vec<Slot>,
        lens: &mut Vec<u8>,
        bands: &mut [Band],
        interior: &mut [InteriorBand],
    ) {
        if self.first == 0 {
            return;
        }
        count("band_count", bands.len());
        count("raw_words", self.ordinary(lens.len()));
        assert!(lens.len() <= 65535);
        if lens.len() > stop {
            count("late_dense", 1);
            let back = self.reconstruct(dict, lens, bands);
            translate(&back, bands, interior);
            std::mem::swap(dict, &mut self.spare);
            std::mem::swap(lens, &mut self.tags);
            self.clear();
        } else {
            self.raw_end = lens.len();
        }
    }
    // Only after the editor has accepted. IDs above SLOTS of any
    // raw short must already have disabled certification. The revert
    // vector has one entry per new code and one per affected row.
    fn redirect(
        &mut self,
        bits: u32,
        edges: &mut [u32],
        slots: &mut [Slot],
        tags: &mut [u8],
        changes: &[(usize, u32)],
    ) {
        if !self.certified {
            return;
        }
        let mask = (1u32 << bits) - 1;
        for &(row, original) in changes {
            let e = edges[row];
            debug_assert_eq!(e & mask, original & mask);
            let id = (e >> bits) as usize;
            let w = tags[id];
            count("edited", 1);
            if w == LONG {
                continue;
            }
            let slot = slots[id];
            let token = if w == 0 {
                // Count-only empty edits all have the same spelling.
                // There can be more than 256. No later rollback can
                // need to distinguish these now-dead appended IDs.
                count("returned_zero", 1);
                256
            } else if let Some(t) = self.place(&slot, w) {
                t
            } else {
                count("edit_overflow", 1);
                self.certified = false;
                return;
            };
            slots[token] = slot;
            tags[token] = w;
            edges[row] = ((token as u32) << bits) | (e & mask);
            count("returned", 1);
        }
    }

    fn exchange(&mut self, o: &mut Kernel, m: usize, bits: u32, to_dense: bool) {
        let back;
        let map: &[u16] = if to_dense {
            back = self.reconstruct(&o.inline16, &o.lens, &o.bands);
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
    if ans.is_some() {
        let meta = &mut o.rle_meta;
        meta.layout.redirect(
            bits,
            &mut o.edges,
            &mut o.inline16,
            &mut o.lens,
            &meta.revert,
        );
        if meta.layout.certified {
            count("certified", 1);
        }
    }
    ans
}
// Only for the ordinal overlay. Arithmetic eligibility of a deferred
// Program is decided with the same number of sealed words as in stock.
// The actual code range must ALSO fit bits and the reserved tour sentinel.
// This function is never used to enter the actual four-lane walker.
#[inline]
pub(super) fn construction_words(o: &Kernel, rows: u32, bits: u32) -> usize {
    let layout = &o.rle_meta.layout;
    let count_now = o.lens.len();
    if o.rle_meta.enabled && layout.first == SLOTS {
        let n = layout.ordinary(count_now);
        debug_assert!(n <= count_now);
        debug_assert!(count_now <= (u32::MAX >> bits).min(u16::MAX as u32) as usize);
        #[cfg(feature = "sq-count")]
        if !super::lanes::fits(false, count_now, rows, bits)
            && super::lanes::fits(false, n, rows, bits)
        {
            count("construction_restored", 1);
        }
        n
    } else {
        let _ = rows;
        count_now
    }
}
