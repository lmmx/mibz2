//! B. Directly read the source of each high demand from the high F suffix.
//! No hash, prefix table, buffered kept list, alphabet sort or recursion.
#![forbid(unsafe_code)]
const CUT: usize = 53;

/// Upper bits select the capped record, low byte is the consumed prefix.
#[inline(always)]
fn seek(records: &[u16], i: &mut usize, left: &mut u32, rows: u32) -> u32 {
    while *left < rows {
        *i -= 1;
        *left += u32::from(records[*i] & 255);
    }
    *left -= rows;
    ((*i as u32) << 8) | *left
}

#[inline(always)]
fn consume(records: &[u16], pos: &mut u32, mut w: u32, b: u32, out: &mut Vec<u32>) {
    let mut cur = *pos;
    loop {
        let s = u32::from(records[(cur >> 8) as usize]);
        let avail = (s & 255) - (cur & 255);
        let take = w.min(avail);
        // Pairs start with a low byte, literals end with a zero tag.
        let label = if s < ((CUT as u32) << 8) {
            ((s & 0xff00) << 8) | (b << 8)
        } else {
            b << 16
        };
        out.push(label | take);
        cur = if take == avail {
            (cur & !255) + 256
        } else {
            cur + take
        };
        w -= take;
        if w == 0 {
            break;
        }
    }
    *pos = cur;
}

#[derive(Default)]
pub struct Zipper {
    out: Vec<u32>,
    anchor: (u32, u32),
    suffix: usize,
}

impl Zipper {
    /// Work in two contiguous regions. Only an L run cut by the region
    /// boundary can require both actions for its low letter.
    #[inline(never)]
    pub fn build(&mut self, records: &[u16], counts: &[u32; 256], p: u32) {
        let mut cursors = [0u32; 256];
        let low: u32 = counts[..CUT].iter().sum();
        let mut i = records.len();
        let mut left = 0u32;
        for a in (CUT..256).rev() {
            cursors[a] = seek(records, &mut i, &mut left, counts[a]);
        }
        let split = i;
        let offset = left;
        self.suffix = records.len() - split;
        // Only a mark in the high F suffix can move.
        self.anchor = if p < low {
            (p, 0)
        } else {
            let n: u32 = low + counts[CUT..].iter().sum::<u32>();
            let (mut j, mut used) = (records.len(), 0);
            seek(records, &mut j, &mut used, n - p);
            let a = usize::from(records[j] >> 8);
            if a < CUT {
                // Deleted. Its predecessor is in the kept F prefix.
                let before: u32 = records[..j]
                    .iter()
                    .map(|&r| {
                        if usize::from(r >> 8) == a {
                            u32::from(r & 255)
                        } else {
                            0
                        }
                    })
                    .sum();
                (counts[..a].iter().sum::<u32>() + before + used, 1)
            } else {
                let hi: u32 = records[split..j]
                    .iter()
                    .map(|&r| {
                        if usize::from(r >> 8) >= CUT {
                            u32::from(r & 255)
                        } else {
                            0
                        }
                    })
                    .sum();
                let adjust = if usize::from(records[split] >> 8) >= CUT {
                    offset
                } else {
                    0
                };
                (low + hi + used - adjust, 0)
            }
        };
        let out = &mut self.out;
        out.clear();
        for &r in &records[..split] {
            let a = usize::from(r >> 8);
            let w = u32::from(r & 255);
            if a >= CUT {
                consume(records, &mut cursors[a], w, a as u32, out);
            } else {
                out.push(((a as u32) << 16) | w);
            }
        }
        if split < records.len() && offset != 0 && usize::from(records[split] >> 8) < CUT {
            out.push((u32::from(records[split] >> 8) << 16) | offset);
        }
        for &r in &records[split..] {
            let a = usize::from(r >> 8);
            if a >= CUT {
                consume(records, &mut cursors[a], u32::from(r & 255), a as u32, out);
            }
        }
        std::hint::black_box((&*out, self.anchor));
    }
    pub fn occupied(&self) -> [usize; 4] {
        [0, self.suffix, self.out.len(), self.out.len() * 4]
    }
    pub fn check(&self, p: usize, h: usize, mut visit: impl FnMut(&[u8], usize)) {
        assert_eq!((self.anchor.0 as usize, self.anchor.1 as usize), (p, h));
        for &f in &self.out {
            let word = [(f >> 16) as u8, (f >> 8) as u8];
            let w = (f & 255) as usize;
            assert!(w > 0);
            visit(&word[..1 + usize::from(word[1] != 0)], w);
        }
    }
}
