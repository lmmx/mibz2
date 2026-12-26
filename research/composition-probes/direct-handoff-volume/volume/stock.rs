//! Private single-worker diagnostic. No timed paths use these traversals.
#![forbid(unsafe_code)]

use super::{page_start, Program, INLINE, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};
use std::cell::Cell;
use std::mem::{size_of, size_of_val};

thread_local! {
    static CAPTURE: Cell<Option<(usize,usize)>> = const { Cell::new(None) };
}

pub(super) fn capture(links: usize, pages: usize) {
    CAPTURE.with(|x| assert!(x.replace(Some((links, pages))).is_none()));
}

impl Program {
    // The final two fields count retained storage separately. None of the
    // capacities or unused page bytes enter the logical publication size.
    pub(crate) fn handoff_volume(prog: Option<&Self>, pre: &[u8], live: bool) -> [usize; 10] {
        let captured = CAPTURE.with(Cell::take);
        let mut v = [0; 10];
        let Some(p) = prog else {
            assert!(!live && captured.is_none());
            return v;
        };
        v[8] = size_of::<Self>()
            + p.arena.next_page.capacity() * size_of::<u16>()
            + p.segments.capacity() * size_of::<(u16, u16, u16)>();
        v[9] = p.slots.capacity() * INLINE + p.widths.capacity() + p.long.capacity();
        if !live {
            assert!(captured.is_none() && p.len == 0);
            return v;
        }
        let (m, pages) = captured.expect("live program without capture");
        assert_eq!(p.slots.len(), p.widths.len());
        assert!(p.arena.next_page.len() <= pages);
        assert!(pages * U16_PAGE_BYTES <= pre.len());
        let mut seen = vec![false; p.arena.next_page.len()];
        let mut used = vec![false; p.widths.len()];
        for &(first, last, count) in &p.segments {
            let mut page = first;
            loop {
                assert_ne!(page, NONE_PAGE);
                let i = usize::from(page);
                assert!(!std::mem::replace(&mut seen[i], true), "page reused");
                let n = if page == last {
                    usize::from(count)
                } else {
                    PAGE_CODES
                };
                assert!(n <= PAGE_CODES);
                let start = page_start(pre.len(), page, U16_PAGE_BYTES);
                let bytes = &pre[start..start + 2 * n];
                for code in bytes.chunks_exact(2) {
                    let key = u16::from_le_bytes([code[0], code[1]]);
                    used[usize::from(key)] = true;
                }
                v[0] += bytes.len();
                v[1] += U16_PAGE_BYTES;
                if page == last {
                    break;
                }
                v[2] += size_of::<u16>();
                page = p.arena.next_page[i];
            }
        }
        assert_eq!(v[0], m * 2);
        assert_eq!(v[1] / U16_PAGE_BYTES, v[2] / 2 + p.segments.len());
        v[3] = size_of_val(&p.segments[..]);
        v[4] = size_of_val(&p.slots[..]);
        v[5] = p.widths.len();
        v[6] = p.long.len();
        v[7] = used.iter().filter(|&&b| b).count();
        assert!(v[7] > 0 && v[7] <= v[5]);
        v
    }
}
