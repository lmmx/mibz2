//! Overlay the destination's as yet unobservable prefix with the narrow table.
//! The settled caller transfers the symbols exactly once, after all refusal
//! points in the constructor. No rank bytes are sacrificed by this schedule.
#![forbid(unsafe_code)]

use super::{
    edges_as_bytes_mut, Back, Kernels, PageSettlement, Run, INLINE, N, NONE_PAGE, PAGE_CODES,
    U16_PAGE_BYTES,
};
use crate::open::{lanes, starts, wire_fwd_edges, Counts, Kernel, CHUNK, STRIDE};
use crate::runs::ranks::Ranks;

fn reservation(m: usize) -> usize {
    (m / PAGE_CODES + N + 2) * U16_PAGE_BYTES
}

impl Kernel {
    pub(in crate::open) fn can_overlay(&self, r: &Ranks) -> bool {
        let m = r.m as usize;
        !self.rle_meta.enabled
            && (N..=900_000).contains(&m)
            && r.n <= 900_000
            && 4 * m <= r.n + INLINE
            && reservation(m) <= (4 * m).min(r.n)
    }

    // Same growth policy as seat_strips. Only the overlay route needs the
    // smaller arena. A failed spell may grow it once to the ordinary size.
    fn make_room(&mut self, need: usize) {
        if self.edges.len() < need {
            let cap = self.edges.capacity();
            if cap >= 65_536 && need > cap {
                let target = need.max(cap + cap / 8);
                self.edges.reserve_exact(target - self.edges.len());
            }
            self.edges.resize(need, 0);
        }
    }

    #[inline(never)]
    pub(in crate::open) fn run_overlay(
        &mut self,
        r: &Ranks,
        queues: &mut [u8],
        runs: &mut Vec<Run>,
        k: Kernels,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        debug_assert!(self.can_overlay(r));
        let (n, m) = (r.n, r.m as usize);
        let ns = r.strips.len() / 3;
        if self.wide(ns) {
            return None;
        }
        let end = reservation(m);
        let max_pages = end / U16_PAGE_BYTES;
        self.rle_meta.reset();
        self.make_room((5 * ns + 4 * Self::nodes_most(ns)).max(end / 4));
        self.edges[..3 * ns].copy_from_slice(&r.strips);
        let heads = r.queues.heads.as_ref()?;
        let (queues, tape) = queues.split_at_mut(heads.free_offset(STRIDE));
        // Identical rank construction up to the wire. The transient headers
        // fit by nodes_most, and all sealing and spill tests still run.
        self.elim_avx2 = k.avx2;
        let mut stats = Counts {
            n,
            runs: r.runs,
            retained: m,
            thick: ns,
            ..Counts::default()
        };
        self.tiles.clear();
        self.bands.clear();
        self.spelling.clear();
        self.spelling.reserve(48 * 1024);
        self.offsets.clear();
        self.extra.clear();
        self.predecessor = None;
        self.rle_meta.first = starts(r.rows.0);
        let cursors =
            self.induced_rank_edges(ns, n as u32, r.m, &r.thin.0, &r.thick.0, &mut stats, tape)?;
        kernel_hit!(RankBuilt);
        let bits = (u32::BITS - (r.m - 1).leading_zeros()).max(1);
        if self.lens.len() - 1 > (u32::MAX >> bits) as usize
            || !lanes::fits(false, self.lens.len(), r.m, bits)
        {
            return None;
        }
        self.rle_meta.enabled = false;
        #[cfg(test)]
        crate::settled_ranks_test::count(0);
        // No None return after this transfer. Failure of the checked cast
        // skips the overlay and wires the retained queues into ordinary links.
        let mut out = take(n);
        out.resize(n + INLINE, 0);
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if (r.mark as usize) < m
            && (1..=20).contains(&bits)
            && m <= 1usize << bits
            && self.lens.len() <= stop as usize
            && self.inline16.len() == self.lens.len()
            && max_pages < usize::from(NONE_PAGE)
        {
            if let Ok(links) = bytemuck::try_cast_slice_mut::<u8, u32>(&mut out[..4 * m]) {
                wire_fwd_edges::<CHUNK, STRIDE, _>(
                    &*queues,
                    &r.queues.spill,
                    heads,
                    &self.bands,
                    &cursors,
                    bits,
                    false,
                    links,
                    &mut self.extra,
                    &mut self.rle_meta,
                );
                // The arena is dead after sealing. No more references to its
                // nodes. The narrow table carries exactly the released codes,
                // its targets are ranks in 0..m, and anchors have room.
                let released = edges_as_bytes_mut(&mut self.edges[..end / 4]);
                let pages = self.tour.chase_pages(
                    links,
                    r.mark,
                    bits,
                    stop,
                    max_pages,
                    &mut Back {
                        out: released,
                        n: end,
                    },
                );
                let Some((order, _, head, tail, used)) = pages else {
                    // Every anchor was restored. Save the intact links before
                    // giving the destination back to the plain walk.
                    self.make_room(m);
                    self.edges[..m].copy_from_slice(links);
                    self.walk(n, m, r.mark, bits, &mut out);
                    return Some((out, None));
                };
                // No access to links below here. Arbitrary output overwrites
                // are now legal even when a later page or CRC declines.
                let mut st = PageSettlement::<true>::new(k, runs);
                let mut spell = || {
                    let mut d = 0usize;
                    for s in order {
                        let mut p = head[s];
                        while p != NONE_PAGE {
                            let count = if p == tail[s] {
                                usize::from(used[s])
                            } else {
                                PAGE_CODES
                            };
                            let base = super::page_start(end, p, U16_PAGE_BYTES);
                            let ceiling = st.ceiling(n);
                            if ceiling > 2 * n || d > ceiling {
                                return None;
                            }
                            if out.len() < ceiling + INLINE {
                                out.reserve_exact(ceiling + INLINE - out.len());
                                out.resize(ceiling + INLINE, 0);
                            }
                            // Only non-sentinel live codes in each fragment.
                            // Same sealed slots, widths and long bytes as the
                            // original wire. Never expose page padding.
                            let page = &released[base..base + 2 * count];
                            d += super::spell_program_page(
                                page,
                                &mut out[d..ceiling + INLINE],
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                                k.avx2,
                            )?;
                            if d > ceiling || !st.page(&mut out, &mut d, None, n) {
                                return None;
                            }
                            p = self.tour.next_page[usize::from(p)];
                        }
                    }
                    st.complete(&mut out, d, n)
                };
                if let Some(crc) = spell() {
                    return Some((out, Some(crc)));
                }
                #[cfg(test)]
                crate::settled_ranks_test::count(1);
            }
        }
        // Restore the permutation from still-live ranks and the same cursors.
        // Spelling never changes the dictionary or the original band table.
        self.make_room(m);
        wire_fwd_edges::<CHUNK, STRIDE, _>(
            &*queues,
            &r.queues.spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            false,
            &mut self.edges[..m],
            &mut self.extra,
            &mut self.rle_meta,
        );
        self.walk(n, m, r.mark, bits, &mut out);
        Some((out, None))
    }
}
