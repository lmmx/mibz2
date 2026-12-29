//! Two destinations per five bytes. Caller checks the Runs tiling,
//! origin and 900k bound. No raw memory accesses.
#![forbid(unsafe_code)]
use super::{prefetch, random_rows, SegScratch, PREFETCH};
use crate::Kernels;

const MASK: u32 = (1 << 20) - 1;
const MARK: u32 = (1 << 20) - 512;
const L: usize = 32;
const W: usize = 128;

#[inline(always)]
fn offset(i: u32) -> usize {
    (i * 5 >> 1) as usize
}
#[inline(always)]
fn load(t: &[u8], i: u32) -> u32 {
    let a = offset(i);
    (u32::from_le_bytes(t[a..a + 4].try_into().unwrap()) >> ((i & 1) * 4)) & MASK
}

fn mark(t: &mut [u8], i: u32, v: u32) {
    let a = offset(i);
    let s = (i & 1) * 4;
    let x = u32::from_le_bytes(t[a..a + 4].try_into().unwrap());
    t[a..a + 4].copy_from_slice(&((x & !(MASK << s)) | (v << s)).to_le_bytes());
}

#[inline(always)]
fn hint(t: &[u8], r: u32) {
    prefetch::<PREFETCH>(t.as_ptr().wrapping_add(offset(r)).cast(), 0);
}

struct Table {
    t: Vec<u8>,
    first: [u8; 4096],
    gaps: [u32; 256],
    ends: [u32; 256],
}

impl Table {
    fn map(&self, row: u32) -> u32 {
        let j = self.ends.partition_point(|&end| end <= row);
        row + self.gaps[j]
    }
    #[inline(never)]
    fn build(records: &[u16], counts: &[u32; 256]) -> Self {
        let mut first = [0u8; 4096];
        let mut gaps = [0u32; 256];
        let mut ends = [0u32; 256];
        let mut next = [0u32; 256];
        let (mut logical, mut phys) = (0u32, 0u32);
        for (c, &count) in counts.iter().enumerate() {
            gaps[c] = phys - logical;
            next[c] = phys;
            logical += count;
            ends[c] = logical;
            phys += (count + 255) & !255;
            first[(next[c] >> 8) as usize..(phys >> 8) as usize].fill(c as u8);
        }
        assert!(phys < MARK);
        let mut t = vec![0u8; offset(phys) + 16];
        let mut f = 0;
        let mut pos = 0;
        let mut pending = 0u64;
        for &z in records {
            let c = (z >> 8) as usize;
            let len = u32::from(z & 255);
            let mut dst = next[c];
            next[c] += len;
            let end = pos + len;
            while pos < end {
                while pos == ends[f] {
                    f += 1;
                }
                let limit = end.min(ends[f]);
                let mut r = pos + gaps[f];
                let width = limit - pos;
                let mut remaining = width;
                // The next store rewrites any speculative suffix. If this
                // run starts in the second half, re-emit its left neighbor.
                while remaining != 0 {
                    let odd = r & 1;
                    let word = u64::from(dst) * 0x10000100001 + (1 << 20) + (2 << 40);
                    let value = if odd == 0 {
                        word
                    } else {
                        pending | (word << 20)
                    };
                    let a = (r >> 1) as usize * 5;
                    t[a..a + 8].copy_from_slice(&value.to_le_bytes());
                    let step = remaining.min(3 - odd);
                    r += step;
                    remaining -= step;
                    dst += step;
                    pending = u64::from(dst - 1);
                }
                pos = limit;
            }
        }
        Self {
            t,
            first,
            gaps,
            ends,
        }
    }
}

#[inline(never)]
fn walk(tab: &mut Table, n: usize, p: u32, s: &mut SegScratch, out: &mut Vec<u8>, k: Kernels) {
    // Emit F(cur) from cur=LF(p), hence L(p), then L(LF(p)), ...
    let root = load(&tab.t, tab.map(p));
    random_rows(n, 511, &mut s.starts);
    for r in &mut s.starts {
        *r = tab.map(*r);
    }
    s.starts.push(root);
    s.starts.sort_unstable();
    s.starts.dedup();
    let count = s.starts.len();
    s.n = n;
    s.first = s.starts.binary_search(&root).unwrap();
    s.bufs.resize_with(count, Vec::new);
    s.next.resize(count, 0);
    let mut init = [0u32; 512];
    for (i, &r) in s.starts.iter().enumerate() {
        let b = &mut s.bufs[i];
        b.clear();
        b.reserve(2 * n / count + 64);
        b.push(tab.first[(r >> 8) as usize]);
        init[i] = load(&tab.t, r);
        mark(&mut tab.t, r, MARK + i as u32);
    }
    let t = &tab.t;
    let first = &tab.first;
    let mut tile = [[0u8; W]; L];
    let mut seg: [usize; L] = std::array::from_fn(|i| i);
    let mut rows: [u32; L] = std::array::from_fn(|i| init[i]);
    let mut queued = L.min(count);
    let mut live = queued;
    while live != 0 {
        let mut from = [0usize; L];
        for j in 0..W {
            let mut mask = 0u32;
            macro_rules! step {
                ($i:expr) => {{
                    let h = $i;
                    let r = rows[h];
                    let q = load(t, r);
                    if q >= MARK {
                        mask |= 1 << h;
                    } else {
                        tile[h][j] = first[(r >> 8) as usize];
                        rows[h] = q;
                        hint(t, q);
                    }
                }};
            }
            if live == L {
                for c in (0..L).step_by(8) {
                    step!(c);
                    step!(c + 1);
                    step!(c + 2);
                    step!(c + 3);
                    step!(c + 4);
                    step!(c + 5);
                    step!(c + 6);
                    step!(c + 7);
                }
            } else {
                for i in 0..live {
                    step!(i)
                }
            }
            // High lanes first, so a moved last lane has already stepped.
            while mask != 0 {
                let i = (31 - mask.leading_zeros()) as usize;
                mask ^= 1 << i;
                let b = seg[i];
                s.bufs[b].extend_from_slice(&tile[i][from[i]..j]);
                s.next[b] = (load(t, rows[i]) - MARK) as usize;
                from[i] = j + 1;
                if queued < count {
                    seg[i] = queued;
                    rows[i] = init[queued];
                    queued += 1;
                } else {
                    live -= 1;
                    if i != live {
                        s.bufs[seg[live]].extend_from_slice(&tile[live][from[live]..j + 1]);
                        seg[i] = seg[live];
                        rows[i] = rows[live];
                    }
                }
            }
            if live == 0 {
                break;
            }
        }
        for i in 0..live {
            s.bufs[seg[i]].extend_from_slice(&tile[i][from[i]..]);
        }
    }
    s.assemble_reversed_with(out, k);
}

pub(super) fn invert(
    rec: &[u16],
    counts: &[u32; 256],
    n: usize,
    p: u32,
    s: &mut SegScratch,
    out: &mut Vec<u8>,
    k: Kernels,
) {
    let mut tab = Table::build(rec, counts);
    walk(&mut tab, n, p, s, out, k)
}
