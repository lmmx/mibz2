//! Timing boundary shared by the two arms on post-edit specimens.
#![forbid(unsafe_code)]
use super::*;
use std::time::Instant;
#[derive(Default)]
pub(crate) struct Runner {
    links: Vec<u32>,
    dst: Vec<u8>,
    arena: Arena,
}

impl Runner {
    pub(crate) fn prepare(&mut self, b: &crate::specimen::Block) {
        if self.links.len() < b.m {
            self.links.resize(b.m, 0);
        }
        self.links[..b.m].copy_from_slice(&b.links);
        self.dst.resize(b.end, 0);
    }

    #[inline(never)]
    pub(crate) fn time(
        &mut self,
        b: &crate::specimen::Block,
        k: Kernels,
        raw: bool,
    ) -> (Phase1Setup, u32, u128, u128) {
        let mut back = BackDirect {
            out: &mut self.dst,
            n: b.end,
        };
        let max = b.m / DIRECT_CODES + N + 2;
        assert!(Arena::can_direct_into(b.m, b.end));
        let bits = b.bits as u32;
        let root = b.root as u32;
        let stop = (u32::MAX >> bits).min(65535);
        let t = Instant::now();
        let result = if raw {
            self.arena
                .chase_raw(&mut self.links, b.m, root, bits, stop, max, &mut back)
        } else {
            self.arena
                .chase_pages(&mut self.links[..b.m], root, bits, stop, max, &mut back)
        }
        .unwrap();
        let chase = t.elapsed().as_nanos();
        let (path, pages, heads, tails, counts) = &result;
        let crc = self
            .arena
            .spell_direct_crc(
                path,
                heads,
                tails,
                counts,
                b.end - pages * DIRECT_PAGE_BYTES,
                &b.slots,
                &b.lens,
                &b.long,
                &mut self.dst,
                &mut self.links[..b.m],
                k,
            )
            .unwrap();
        let total = t.elapsed().as_nanos();
        (result, crc, chase, total)
    }
    pub(crate) fn verify(&self, b: &crate::specimen::Block, other: &Self, k: Kernels, crc: u32) {
        assert_eq!(self.arena.next_page, other.arena.next_page);
        assert!(self.dst == other.dst);
        let mut x = b.root;
        let mut at = 0;
        for _ in 0..b.m {
            let word = b.word(b.code(x));
            assert!(self.dst[at..at + word.len()] == *word);
            at += word.len();
            x = b.target(x);
        }
        assert_eq!((x, at), (b.root, b.end));
        assert_eq!(crc, crate::crc::crc32(&self.dst, k));
    }
}
