//! A settling-only continuation with an intact table on both declines.
#![forbid(unsafe_code)]

use super::{
    page_start, Arena, Back, Kernels, PageSettlement, Run, INLINE, N, NONE_PAGE, PAGE_CODES,
    U16_PAGE_BYTES,
};

impl Arena {
    /// None leaves ranks intact for the ordinary settling route.
    /// Some(None) leaves links intact for the plain walk. Ranks are spent.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn retired(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        runs: &mut Vec<Run>,
        k: Kernels,
        released: &mut [u8],
    ) -> Option<Option<u32>> {
        let m = links.len();
        if !(N..=900_000).contains(&m)
            || root as usize >= m
            || !(1..=20).contains(&bits)
            || slots.len() != widths.len()
        {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        let max_pages = m / PAGE_CODES + N + 2;
        let end = max_pages * U16_PAGE_BYTES;
        if widths.len() > stop as usize
            || m > (1usize << bits)
            || max_pages >= usize::from(NONE_PAGE)
            || end > n
            || end > released.len()
        {
            return None;
        }
        // Exactly the original narrow wire and phase1_setup checks. Every source
        // has a code in the dictionary. Stops cannot be dictionary entries.
        let pages = self.chase_pages(
            links,
            root,
            bits,
            stop,
            max_pages,
            &mut Back {
                out: &mut released[..end],
                n: end,
            },
        );
        // chase_pages restores all anchors, even on an incomplete cycle. The
        // remaining steps have no link borrow and cannot overwrite the table.
        let Some((order, _, head, tail, used)) = pages else {
            return Some(None);
        };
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
                    let base = page_start(end, p, U16_PAGE_BYTES);
                    let ceiling = st.ceiling(n);
                    if ceiling > 2 * n || d > ceiling {
                        return None;
                    }
                    if out.len() < ceiling + INLINE {
                        out.reserve_exact(ceiling + INLINE - out.len());
                        out.resize(ceiling + INLINE, 0);
                    }
                    // The tape contains only valid codes from the same, unedited
                    // dictionary. Never pass page padding or a planted sentinel.
                    // Non-LONG widths are in 1..=INLINE and literals are unedited.
                    let page = &released[base..base + count * 2];
                    d += super::spell_program_page(
                        page,
                        &mut out[d..ceiling + INLINE],
                        slots,
                        widths,
                        long,
                        k.avx2,
                    )?;
                    if d > ceiling || !st.page(out, &mut d, None, n) {
                        return None;
                    }
                    p = self.next_page[usize::from(p)];
                }
            }
            st.complete(out, d, n)
        };
        let result = spell();
        #[cfg(test)]
        if result.is_none() {
            crate::settled_ranks_test::reused();
        }
        Some(result)
    }
}
