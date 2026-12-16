//! Source tiles partition each letter's occurrences into short pages.
use super::{prefetch, repeat_cycle, SegScratch, PF_L1};
const S: usize = 512;
const L: usize = 32;
const Q: usize = 32;
const STRIDE: usize = L * Q;
const TILE: usize = 1 << 15;
const PAGES: usize = 512;
const ANCHOR: u16 = 511 << 7;
const EXTRA: usize = S * Q;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pages {
    pub(crate) words: Vec<u16>,
    pub(crate) base: Vec<u32>,
}

impl Pages {
    // Prepared-table experiment. Require every reconstructed entry to
    // match the input, even on rows outside the primary LF cycle.
    pub(crate) fn from_lf(t: &[u32]) -> Self {
        let mut a = Self::default();
        for tile in t.chunks(TILE) {
            let offset = a.base.len();
            a.base.resize(offset + PAGES, 0);
            let mut ord = [0usize; 256];
            let mut tag = [0; 256];
            let mut next = 0;
            for &e in tile {
                let c = e as u8 as usize;
                let k = ord[c] & 127;
                if k == 0 {
                    assert!(next < 511);
                    tag[c] = next << 7;
                    a.base[offset + next] = e.wrapping_sub((tag[c] as u32) << 8);
                    next += 1;
                }
                a.words.push((tag[c] + k) as u16);
                ord[c] += 1;
            }
        }
        for (r, &e) in t.iter().enumerate() {
            assert_eq!(a.read(r as u32), e);
        }
        a
    }

    #[inline(always)]
    fn read(&self, row: u32) -> u32 {
        let v = self.words[row as usize] as u32;
        let index = ((row >> 6) & !511) | (v >> 7);
        self.base[index as usize].wrapping_add(v << 8)
    }
}
