// Reconstruct III's priority-N selector cuts from the actual input.
// Offline supply for valid data only. The policy reads the header. The
// map of disclosed links grants the full decoding and the inverse order.
use crate::{cursor::Cursor, layout::Pieces};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    Kernels,
};
use std::ops::Range;

fn pick(mut br: Bits, b: &Symbols) -> Vec<bool> {
    assert_eq!(br.bits(24), 0x314159);
    assert_eq!(br.bits(24), 0x265359);
    assert_eq!(br.bits(32), b.crc);
    assert!(!br.bit());
    assert_eq!(br.bits(24), b.orig_ptr);
    let flags = br.bits(16);
    let mut alphabet = 0;
    for _ in 0..flags.count_ones() {
        alphabet += br.bits(16).count_ones();
    }
    assert_eq!(alphabet + 1, u32::from(b.eob));
    let tables = br.bits(3) as usize;
    let n = br.bits(15) as usize;
    let mut front: Vec<_> = (0..tables).collect();
    let mut which = Vec::with_capacity(n);
    for _ in 0..n {
        let mut i = 0;
        while br.bit() {
            i += 1;
            assert!(i < tables);
        }
        front[..=i].rotate_right(1);
        which.push(front[0]);
    }
    let mut h = vec![0; tables];
    for weight in &mut h {
        let mut len = br.bits(5);
        for j in 0..alphabet + 2 {
            while br.bit() {
                if br.bit() {
                    len -= 1;
                } else {
                    len += 1;
                }
                assert!((1..=20).contains(&len));
            }
            if j < 2 {
                *weight += 1u32 << (20 - len);
            }
        }
    }
    assert!(!br.overran() && n >= b.syms.len().div_ceil(50));
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by_key(|&i| {
        let score = 3 * h[which[i]] + h[which[i.saturating_sub(1)]] + h[which[(i + 1).min(n - 1)]];
        (std::cmp::Reverse(score), i)
    });
    let mut active = vec![false; n];
    for &i in &order[..n / 2] {
        active[i] = true;
    }
    active
}

pub fn scan(data: &[u8], mut accept: impl FnMut(&Symbols, &[bool]), mut end: impl FnMut(u32)) {
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            let base = br.bit_pos();
            match read_item(&mut br, 9, syms).unwrap() {
                Item::Block(b) => {
                    let chosen = pick(Bits::at(data, base), &b);
                    accept(&b, &chosen);
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(crc) => {
                    end(crc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
}

// For each text boundary return its row and whether its incoming link
// is among those bought by the selector mask. Ignore the primary link.
pub(crate) fn path(b: &Symbols, active: &[bool], raw: &[u8]) -> Vec<(u32, bool)> {
    let mut l = Vec::new();
    let mut counts = [0; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    assert_eq!(raw.len(), l.len());
    assert_eq!(b.syms.last(), Some(&b.eob));
    let mut selected = Vec::with_capacity(l.len());
    let mut factor = 1;
    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
        selected.resize(selected.len() + width, active[j / 50]);
        factor = if s < 2 { factor * 2 } else { 1 };
    }
    assert_eq!(selected.len(), l.len());
    let mut head = 0;
    for c in &mut counts {
        let prev = *c;
        *c = head;
        head += prev;
    }
    let mut psi = vec![0u32; l.len()];
    for (i, &a) in l.iter().enumerate() {
        let v = &mut counts[a as usize];
        psi[*v as usize] = i as u32;
        *v += 1;
    }
    let mut x = b.orig_ptr as usize;
    let mut result = Vec::with_capacity(l.len());
    for (i, &letter) in raw.iter().enumerate() {
        result.push((x as u32, i != 0 && selected[x]));
        x = psi[x] as usize;
        assert_eq!(l[x], letter);
    }
    assert_eq!(x, b.orig_ptr as usize);
    result
}

#[derive(Debug, Default)]
pub struct Totals {
    pub selectors: usize,
    pub picked: usize,
    pub links: usize,
    pub mass: usize,
    pub spans: usize,
    pub paid: usize,
    pub kept: usize,
    pub pieces: usize,
    pub tails: usize,
    pub trimmed: usize,
    pub crc_short: usize,
    pub short_bytes: usize,
}
pub struct Partition {
    pub expanded: Vec<(usize, bool)>,
    // Some(row) for an early piece, None for a late gap.
    entries: Vec<(Range<usize>, Option<u32>)>,
}

#[derive(Clone, Copy)]
pub enum Storage {
    Natural,
    Stable,
    Row,
}

impl Partition {
    pub fn select(b: &Symbols, active: &[bool], raw: &[u8], t: &mut Totals) -> Self {
        t.selectors += active.len();
        t.picked += active.len() / 2;
        let states = path(b, active, raw);
        t.links += states.iter().filter(|p| p.1).count();
        let edits = Cursor::classify(raw);
        let mut entries = Vec::new();
        let (mut start, mut unpaid) = (0, 0);
        for stop in 1..=raw.len() {
            if stop < raw.len() && states[stop].1 {
                continue;
            }
            if stop - start >= 32 {
                t.mass += stop - start;
                t.spans += 1;
                // A boundary k cuts the five-byte edit ending at c iff c-4 < k <= c.
                let crossing = |k: usize| {
                    edits
                        .get(edits.partition_point(|&c| c < k))
                        .copied()
                        .filter(|&c| c - 4 < k)
                };
                let lo = crossing(start).map_or(start, |c| c + 1);
                let hi = crossing(stop).map_or(stop, |c| c - 4);
                if lo != start || hi != stop {
                    t.trimmed += 1;
                }
                if hi - lo >= 32 {
                    if lo > unpaid {
                        entries.push((unpaid..lo, None));
                    }
                    entries.push((lo..hi, Some(states[lo].0)));
                    unpaid = hi;
                    t.paid += hi - lo;
                    t.kept += 1;
                }
            }
            start = stop;
        }
        if unpaid < raw.len() {
            entries.push((unpaid..raw.len(), None));
        }
        assert_eq!(
            entries.iter().map(|(s, _)| s.len()).sum::<usize>(),
            raw.len()
        );
        assert!(entries.len() <= u16::MAX as usize);
        t.pieces += entries.len();
        let mut count = 0;
        let mut expanded = Vec::new();
        for (span, key) in &entries {
            let mut size = span.len();
            while count < edits.len() && edits[count] < span.end {
                assert!(edits[count] >= span.start + 4);
                size = size + raw[edits[count]] as usize - 1;
                count += 1;
            }
            if size < 128 {
                t.crc_short += 1;
                t.short_bytes += size;
            }
            expanded.push((size, key.is_some()));
            t.tails += size % 8;
        }
        assert_eq!(count, edits.len());
        Self { entries, expanded }
    }

    pub fn layout(&self, storage: Storage) -> Pieces {
        let mut ids: Vec<_> = (0..self.entries.len()).collect();
        match storage {
            Storage::Natural => {}
            Storage::Stable => ids.sort_by_key(|&i| self.entries[i].1.is_none()),
            Storage::Row => ids.sort_by_key(|&i| self.entries[i].1.unwrap_or(u32::MAX)),
        }
        let mut indices = vec![0; ids.len()];
        let mut spans = Vec::with_capacity(ids.len());
        for (physical, i) in ids.into_iter().enumerate() {
            indices[i] = physical as u16;
            spans.push(self.entries[i].0.clone());
        }
        Pieces {
            spans,
            order: [indices, Vec::new()],
        }
    }
}
