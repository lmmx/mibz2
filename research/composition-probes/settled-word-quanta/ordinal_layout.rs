//! Upper five bits of the fourteen-bit payload give the actual
//! short width. No short may escape on the certified path.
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

#[derive(Default)]
pub(super) struct Layout {
    pub(super) first: usize,
    pub(super) certified: bool,
    pub(super) exhausted: bool,
    pub(super) packed: Vec<u8>,
    next: [u16; 17],
    forward: Vec<u16>,
    spare: Vec<Slot>,
    tags: Vec<u8>,
}

impl Layout {
    pub(super) fn clear(&mut self) {
        self.first = 0;
        self.certified = false;
        self.exhausted = false;
    }

    pub(super) fn begin(&mut self, dict: &mut Vec<Slot>, lens: &mut Vec<u8>) {
        self.clear();
        std::mem::swap(dict, &mut self.spare);
        std::mem::swap(lens, &mut self.tags);
    }

    #[inline(always)]
    fn place(&mut self, slot: &Slot, w: u8) -> Option<usize> {
        let class = w as usize;
        let next = self.next.get_mut(class)?;
        let cells = ((u16::from(w) + 3) / 4).max(1);
        let off = *next;
        if off + cells > 512 {
            return None;
        }
        *next += cells;
        let id = 512 * class + off as usize;
        let b = id * 4;
        // Only initialized padding can be consumed by the next short.
        // A 12-byte write is split so no byte of its neighbour changes.
        let dst = &mut self.packed[b..b + INLINE];
        match cells {
            1 => dst[..4].copy_from_slice(&slot[..4]),
            2 => dst[..8].copy_from_slice(&slot[..8]),
            3 => dst[..12].copy_from_slice(&slot[..12]),
            _ => dst.copy_from_slice(slot),
        }
        count("ordinal_bytes", cells as usize * 4);
        count("ordinals", 1);
        Some(id)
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
        count("dict_start", n);
        // Preserve the old literal table even on inactive/tiny variants.
        if !cfg!(feature = "spell-inline-long") || n - 256 + SLOTS > stop {
            count("seal_decline", 1);
            return;
        }
        debug_assert!(lens[..256].iter().all(|&w| w == 1));
        self.forward.clear();
        self.forward.reserve(n);
        count("spare_zero", SLOTS.saturating_sub(self.spare.len()) * 16);
        count("tag_zero", SLOTS);
        count("packed_zero", PACKED.saturating_sub(self.packed.len()));
        self.spare.resize(SLOTS, [0; INLINE]);
        self.tags.clear();
        self.tags.resize(SLOTS, 0);
        self.packed.resize(PACKED, 0);
        self.next = [0; 17];
        // Keep 0..256 as untouched one-byte literals in *all* stock
        // tables. The plan itself uses 512..768. Zero edits use 256.
        self.next[0] = 256;
        self.spare[..256].copy_from_slice(&dict[..256]);
        self.tags[..256].fill(1);
        count("literal_mirror", 256 * 17);
        self.certified = true;
        for (slot, &w) in dict.iter().zip(lens.iter()) {
            if w != LONG {
                if let Some(token) = self.place(slot, w) {
                    self.forward.push(token as u16);
                    self.spare[token] = *slot;
                    self.tags[token] = w;
                    continue;
                }
                self.certified = false;
                count("seal_overflow", 1);
            }
            self.forward.push(self.tags.len() as u16);
            self.tags.push(w);
            self.spare.push(*slot);
        }
        self.first = SLOTS;
        std::mem::swap(dict, &mut self.spare);
        std::mem::swap(lens, &mut self.tags);
        translate(&self.forward, bands, interior);
        count("band_relabel", bands.len());
        count("interior_relabel", interior.len());
        count("dict_end", lens.len());
        debug_assert!(lens.len() <= stop);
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
