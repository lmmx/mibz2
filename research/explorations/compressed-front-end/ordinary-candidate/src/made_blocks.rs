//! (test only) Blocks for any column given as runs, as symbols and as files, so that a test can
//! meet every line that a route draws to the row, which no encoder's block does.
#[cfg(not(feature = "scan-oracle"))]
use crate::block::{CompactSymbols, SymBuf};

/// The bits of a file, most significant first
#[derive(Default)]
struct Out {
    bytes: Vec<u8>,
    len: u64,
}

impl Out {
    fn put(&mut self, value: u64, bits: u32) {
        for k in (0..bits).rev() {
            if self.len % 8 == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= ((value >> k & 1) as u8) << (7 - self.len % 8);
            self.len += 1;
        }
    }
}

/// The bytes that occur in `runs`, and the runs as symbols, without the end of block: a literal is
/// the place in the list plus one
fn symbols(runs: &[(u8, u32)]) -> (Vec<u8>, Vec<u16>) {
    let used: Vec<u8> = (0..=255)
        .filter(|&c| runs.iter().any(|x| x.0 == c))
        .collect();
    let (mut list, mut symbols) = (used.clone(), Vec::new());
    for (i, &(c, mut n)) in runs.iter().enumerate() {
        let k = list.iter().position(|&x| x == c).unwrap();
        assert!(k > 0 || i == 0, "neighbouring runs of one byte");
        if k > 0 {
            list[..=k].rotate_right(1);
            symbols.push(k as u16 + 1);
            n -= 1;
        }
        while n > 0 {
            symbols.push(u16::from(n & 1 == 0));
            n = (n - 1) / 2;
        }
    }
    (used, symbols)
}

/// The block of `runs` as the reader of the bits leaves it, in a buffer as large as a decoder's
#[cfg(not(feature = "scan-oracle"))]
pub(crate) fn compact(runs: &[(u8, u32)], p: u32, max_len: usize) -> CompactSymbols {
    let (used, symbols) = symbols(runs);
    let mut bytes = Vec::with_capacity(crate::block::MAX_SYMS);
    bytes.extend(symbols.iter().map(|&s| s.min(255) as u8));
    let mut seq_to_unseq = [0; 256];
    seq_to_unseq[..used.len()].copy_from_slice(&used);
    CompactSymbols {
        crc: 0,
        orig_ptr: p,
        seq_to_unseq,
        syms: SymBuf {
            bytes,
            pos256: (0..symbols.len() as u32)
                .filter(|&i| symbols[i as usize] == 256)
                .collect(),
        },
        eob: used.len() as u16 + 1,
        max_len,
    }
}

/// The block's bytes: the transform undone a step at a time from the row `p`, then RLE1
fn plain(column: &[u8], p: usize) -> Vec<u8> {
    let mut first = [0usize; 257];
    for &c in column {
        first[usize::from(c) + 1] += 1;
    }
    for c in 0..256 {
        first[c + 1] += first[c];
    }
    let mut from = vec![0u32; column.len()];
    for (row, &c) in column.iter().enumerate() {
        from[first[usize::from(c)]] = row as u32;
        first[usize::from(c)] += 1;
    }
    let mut out = Vec::with_capacity(column.len());
    let mut row = from[p] as usize;
    let (mut same, mut last) = (0, None);
    for _ in 0..column.len() {
        let c = column[row];
        row = from[row] as usize;
        if same == 4 {
            out.resize(out.len() + usize::from(c), last.unwrap());
            (same, last) = (0, None);
            continue;
        }
        same = if last == Some(c) { same + 1 } else { 1 };
        last = Some(c);
        out.push(c);
    }
    out
}

/// Huffman's code lengths, all counts taken as one at least
fn lengths(counts: &[u64]) -> Vec<u32> {
    use std::cmp::Reverse;
    let mut up = vec![0; 2 * counts.len()];
    let mut heap: std::collections::BinaryHeap<_> = counts
        .iter()
        .enumerate()
        .map(|(i, &x)| Reverse((x.max(1), i)))
        .collect();
    let mut node = counts.len();
    while heap.len() > 1 {
        let (Reverse(a), Reverse(b)) = (heap.pop().unwrap(), heap.pop().unwrap());
        (up[a.1], up[b.1]) = (node, node);
        heap.push(Reverse((a.0 + b.0, node)));
        node += 1;
    }
    (0..counts.len())
        .map(|mut i| {
            let mut n = 0;
            while i != node - 1 {
                i = up[i];
                n += 1;
            }
            n
        })
        .collect()
}

/// The file of one block of `runs` with the primary row `p`, its level as said (which need not have
/// room for the rows), and what it decodes to
pub(crate) fn file(level: u32, runs: &[(u8, u32)], p: u32) -> (Vec<u8>, Vec<u8>) {
    let mut column = Vec::new();
    for &(c, n) in runs {
        column.resize(column.len() + n as usize, c);
    }
    let raw = plain(&column, p as usize);
    let sum = crate::crc::crc32(&raw, crate::Kernels::detect());
    let (used, mut symbols) = symbols(runs);
    let mut w = Out::default();
    w.put(0x425a_6830 + u64::from(level), 32);
    w.put(0x3141_5926_5359, 48);
    w.put(sum.into(), 32);
    w.put(0, 1);
    w.put(p.into(), 24);
    let has = |c: usize| used.contains(&(c as u8));
    for part in 0..16 {
        w.put((0..16).any(|i| has(part * 16 + i)).into(), 1);
    }
    for part in (0..16).filter(|part| (0..16).any(|i| has(part * 16 + i))) {
        (0..16).for_each(|i| w.put(has(part * 16 + i).into(), 1));
    }
    let alphabet = used.len() + 2;
    symbols.push(alphabet as u16 - 1);
    let mut counts = vec![0u64; alphabet];
    symbols.iter().for_each(|&s| counts[usize::from(s)] += 1);
    let lens = loop {
        let v = lengths(&counts);
        if v.iter().all(|&x| x <= 17) {
            break v;
        }
        counts.iter_mut().for_each(|x| *x = *x / 2 + 1);
    };
    let (mut code, mut next) = (vec![0u64; alphabet], 0);
    for n in 1..=17 {
        for s in (0..alphabet).filter(|&s| lens[s] == n) {
            code[s] = next;
            next += 1;
        }
        next <<= 1;
    }
    let groups = symbols.len().div_ceil(50);
    w.put(2, 3);
    w.put(groups as u64, 15);
    (0..groups).for_each(|_| w.put(0, 1));
    for _ in 0..2 {
        let mut n = lens[0];
        w.put(n.into(), 5);
        for &x in &lens {
            while n != x {
                w.put(if n < x { 2 } else { 3 }, 2);
                n = if n < x { n + 1 } else { n - 1 };
            }
            w.put(0, 1);
        }
    }
    for s in symbols {
        w.put(code[usize::from(s)], lens[usize::from(s)]);
    }
    w.put(0x1772_4538_5090, 48);
    w.put(sum.into(), 32);
    (w.bytes, raw)
}

/// A column of `n` rows, as runs, and its primary row, for a walk with two long segments: of the
/// rows where the walk starts one, only the `places[0]`th in ascending order lies on a cycle of more
/// than `long[0]` rows, and only the `places[1]`th on one of more than `long[1]`.
///
/// Those starts hang on `n` alone. The long cycles are made of the rows between them, the widest gaps
/// first; the primary row and the one after it are a cycle of two, and all other rows cycles of one.
/// (The walk starts a segment at the primary row too, which `places` does not count.)
#[cfg(test)]
pub(crate) fn long_segments(
    n: usize,
    places: [usize; 2],
    long: [usize; 2],
) -> (Vec<(u8, u32)>, u32) {
    let mut starts = Vec::new();
    crate::bwt::random_rows(n, crate::bwt::FLAGGED_SEGMENTS - 1, &mut starts);
    starts.sort_unstable();
    starts.dedup();
    let mut gaps: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    for to in starts.iter().map(|&x| x as usize).chain([n]) {
        if to > from + 4 {
            gaps.push((from, to));
        }
        from = to + 1;
    }
    gaps.sort_by_key(|&(from, to)| std::cmp::Reverse(to - from));
    let mut gaps = gaps.into_iter();
    let mut cycles = long.map(|least| {
        let mut rows = Vec::new();
        while rows.len() <= least {
            let (from, to) = gaps.next().expect("too few rows");
            rows.extend(from..to);
        }
        rows
    });
    let p = gaps.next().expect("too few rows").0;
    let mut next: Vec<usize> = (0..n).collect();
    for (rows, place) in cycles.iter_mut().zip(places) {
        rows.push(starts[place] as usize);
        rows.sort_unstable();
        for (i, &row) in rows.iter().enumerate() {
            next[row] = rows[(i + 1) % rows.len()];
        }
    }
    (next[p], next[p + 1]) = (p + 1, p);
    let mut place = vec![0; n];
    for (row, &to) in next.iter().enumerate() {
        place[to] = row;
    }
    // the rows of one byte ascend: a further byte wherever they do not
    let (mut column, mut byte) = (vec![0u8; n], 0u8);
    for (i, &row) in place.iter().enumerate() {
        if i > 0 && row < place[i - 1] {
            byte = byte.checked_add(1).expect("more than 256 bytes");
        }
        column[row] = byte;
    }
    let runs = column.chunk_by(|a, b| a == b);
    (runs.map(|r| (r[0], r.len() as u32)).collect(), p as u32)
}

#[test]
fn made_files_decode_to_what_they_say() {
    let runs = [(7, 300), (200, 1), (7, 2), (9, 40), (200, 5), (0, 130)];
    for (p, level) in [(0, 1), (299, 5), (400, 9)] {
        let (file, raw) = file(level, &runs, p);
        assert_eq!(crate::decode(&file), Ok(raw), "row {p}");
    }
}
