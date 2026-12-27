//! A bzip2 block for any column given as runs, and its checksum from a plain decoder of its own: so that every line the route draws can be
//! met to the row, which no encoder's block does.

/// A maximal run: its byte, its rows. Neighbours have different bytes.
pub type Column = Vec<(u8, u32)>;

struct Bits {
    bytes: Vec<u8>,
    len: u64,
}

impl Bits {
    fn put(&mut self, value: u64, bits: u32) {
        for k in (0..bits).rev() {
            if self.len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= ((value >> k & 1) as u8) << (7 - self.len % 8);
            self.len += 1;
        }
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
            out.extend(std::iter::repeat_n(last.unwrap(), usize::from(c)));
            (same, last) = (0, None);
            continue;
        }
        same = if last == Some(c) { same + 1 } else { 1 };
        last = Some(c);
        out.push(c);
    }
    out
}

fn crc(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|i| (0..8).fold((i as u32) << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }));
    !bytes.iter().fold(!0, |c, &x| c << 8 ^ table[(c >> 24) as usize ^ usize::from(x)])
}

/// Huffman's code lengths, all counts taken as one at least
fn lengths(counts: &[u64]) -> Vec<u32> {
    use std::cmp::Reverse;
    let mut up = vec![0; 2 * counts.len()];
    let mut heap: std::collections::BinaryHeap<_> = counts.iter().enumerate().map(|(i, &x)| Reverse((x.max(1), i))).collect();
    let mut node = counts.len();
    while heap.len() > 1 {
        let (Reverse(a), Reverse(b)) = (heap.pop().unwrap(), heap.pop().unwrap());
        (up[a.1], up[b.1]) = (node, node);
        heap.push(Reverse((a.0 + b.0, node)));
        node += 1;
    }
    let depth = |mut i: usize| {
        let mut n = 0;
        while i != node - 1 {
            i = up[i];
            n += 1;
        }
        n
    };
    (0..counts.len()).map(depth).collect()
}

fn block(w: &mut Bits, runs: &[(u8, u32)], p: u32) -> u32 {
    let mut column = Vec::new();
    let mut used = [false; 256];
    for &(c, n) in runs {
        used[usize::from(c)] = true;
        column.resize(column.len() + n as usize, c);
    }
    let sum = crc(&plain(&column, p as usize));
    w.put(0x3141_5926_5359, 48);
    w.put(u64::from(sum), 32);
    w.put(0, 1);
    w.put(u64::from(p), 24);
    for part in used.chunks(16) {
        w.put(part.contains(&true).into(), 1);
    }
    for part in used.chunks(16).filter(|x| x.contains(&true)) {
        for &x in part {
            w.put(x.into(), 1);
        }
    }
    let mut list: Vec<u8> = (0..=255).filter(|&c| used[usize::from(c)]).collect();
    let alphabet = list.len() + 2;
    let mut symbols: Vec<usize> = Vec::new();
    for (i, &(c, mut n)) in runs.iter().enumerate() {
        let k = list.iter().position(|&x| x == c).unwrap();
        assert!(k > 0 || i == 0, "neighbouring runs of one byte");
        if k > 0 {
            list[..=k].rotate_right(1);
            symbols.push(k + 1);
            n -= 1;
        }
        while n > 0 {
            symbols.push(usize::from(n & 1 == 0));
            n = (n - 1) / 2;
        }
    }
    symbols.push(alphabet - 1);
    let mut counts = vec![0u64; alphabet];
    for &s in &symbols {
        counts[s] += 1;
    }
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
    assert!(groups <= 18_001, "{groups} groups");
    w.put(2, 3);
    w.put(groups as u64, 15);
    for _ in 0..groups {
        w.put(0, 1);
    }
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
        w.put(code[s], lens[s]);
    }
    sum
}

/// A file of these blocks, each with its primary row, and their list as `check` and `each` read it
pub fn file(level: u32, blocks: &[(Column, u32)]) -> (Vec<u8>, String) {
    let mut w = Bits { bytes: Vec::new(), len: 0 };
    w.put(0x42_5a68_30 + u64::from(level), 32);
    let (mut all, mut list) = (0u32, String::new());
    for (i, (runs, p)) in blocks.iter().enumerate() {
        list += &format!("{i} {level} {} 0 {} {} 0\n", w.len, runs.len(), runs.iter().map(|x| x.1).sum::<u32>());
        all = all.rotate_left(1) ^ block(&mut w, runs, *p);
    }
    w.put(0x1772_4538_5090, 48);
    w.put(all.into(), 32);
    (w.bytes, list)
}
