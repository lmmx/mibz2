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
    n: usize,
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
                    a.base[offset + next] = e.rotate_right(8).wrapping_sub(tag[c] as u32);
                    next += 1;
                }
                a.words.push((tag[c] + k) as u16);
                ord[c] += 1;
            }
        }
        a.n = t.len();
        a.words.resize(WORDS, 0);
        a.base.resize(BASES, 0);
        for (r, &e) in t.iter().enumerate() {
            assert_eq!(a.read(r as u32), e);
        }
        a
    }

    #[inline(always)]
    fn read(&self, row: u32) -> u32 {
        let v = self.words[row as usize] as u32;
        let index = ((row >> 6) & !511) | (v >> 7);
        self.base[index as usize].wrapping_add(v).rotate_left(8)
    }
}

const WORDS: usize = 1 << 20;
const BASES: usize = 1 << 14;
const MASK: u32 = (WORDS - 1) as u32;

#[inline(always)]
fn step<const FULL: bool>(t: &Pages, rows: &mut [u32; L], dst: &mut [u8], active: usize) {
    assert!(active <= L && dst.len() >= active * Q);
    let code: &[u16; WORDS] = t.words.as_slice().try_into().unwrap();
    let dir: &[u32; BASES] = t.base.as_slice().try_into().unwrap();
    let read = |r: u32| {
        let v = code[(r & MASK) as usize] as u32;
        dir[(((r >> 6) & 0x3e00) | (v >> 7)) as usize].wrapping_add(v)
    };
    for j in 0..Q {
        macro_rules! store {
            ($i:expr,$e:expr) => {{
                let e = $e;
                let row = e & MASK;
                dst[$i*Q + Q - 1 - j] = (e >> 24) as u8;
                rows[$i] = row;
                prefetch::<PF_L1>(code.as_ptr().wrapping_add(row as usize).cast(), 0);
            }};
        }
        if FULL {
            macro_rules! bank {
                ($a:expr) => {{
                    let a = $a;
                    let w = [
                        read(rows[a]),
                        read(rows[a + 1]),
                        read(rows[a + 2]),
                        read(rows[a + 3]),
                    ];
                    store!(a, w[0]);
                    store!(a + 1, w[1]);
                    store!(a + 2, w[2]);
                    store!(a + 3, w[3]);
                }};
            }
            const { assert!(L == 32) };
            bank!(0);
            bank!(4);
            bank!(8);
            bank!(12);
            bank!(16);
            bank!(20);
            bank!(24);
            bank!(28);
        } else {
            for i in 0..active {
                store!(i, read(rows[i]));
            }
        }
    }
}
