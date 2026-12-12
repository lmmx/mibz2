// Appended to archived open.rs. No column, histogram, LF or rank/select
// arguments in the certificate. Words must still have their original spellings.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
struct Pos {
    row: u32,
    offset: u32,
}
#[derive(Default, Clone, Copy)]
struct Summary {
    suffix: u8,
    first: usize,
    last: usize,
}
struct Receipt {
    probes: usize,
    reads: usize,
    tails: usize,
    checked: usize,
    interior: usize,
    scanned: usize,
}
fn entry(k: &Kernel, id: usize) -> &[u8] {
    if k.lens[id] == LONG {
        long_word(&k.inline16[id], &k.spelling)
    } else {
        &k.inline16[id][..k.lens[id] as usize]
    }
}
// Compare the first d bytes at the arrival of a word with a^d. At
// most d further edge reads, even when several returns are singletons.
fn cmp_after(
    k: &Kernel,
    j: u32,
    bits: u32,
    a: u8,
    mut d: usize,
    r: &mut Receipt,
) -> std::cmp::Ordering {
    let mask = (1 << bits) - 1;
    r.probes += 1;
    let mut edge = k.edges[j as usize];
    while d > 0 {
        r.reads += 1;
        edge = k.edges[(edge & mask) as usize];
        let bytes = entry(k, (edge >> bits) as usize);
        for &x in bytes.iter().take(d) {
            if x != a {
                return x.cmp(&a);
            }
            d -= 1;
        }
    }
    std::cmp::Ordering::Equal
}
fn band_begin(bs: &[Band], i: usize) -> u32 {
    if i == 0 {
        0
    } else {
        bs[i - 1].end()
    }
}

fn successor(k: &Kernel, bits: u32, mut x: Pos) -> Pos {
    let e = k.edges[x.row as usize];
    x.offset += 1;
    if x.offset as usize == entry(k, (e >> bits) as usize).len() {
        x.row = e & ((1 << bits) - 1);
        x.offset = 0;
    }
    x
}
fn at(k: &Kernel, bits: u32, x: Pos) -> u8 {
    entry(k, (k.edges[x.row as usize] >> bits) as usize)[x.offset as usize]
}
const BUDGET: usize = 2048;
// Bands of incoming letter a have increasing arrivals. Binary search the
// last arrival per band to locate the first band that could contain a hit.
fn begin_match(
    k: &Kernel,
    mut start: usize,
    end: usize,
    bits: u32,
    a: u8,
    d: usize,
    r: &mut Receipt,
) -> usize {
    let mut h = end;
    while start < h {
        let j = (start + h) / 2;
        let b = k.bands[j];
        let last = b.dst() + b.end() - band_begin(&k.bands, j) - 1;
        if cmp_after(k, last, bits, a, d, r).is_lt() {
            start = j + 1;
        } else {
            h = j;
        }
    }
    start
}
#[allow(clippy::too_many_arguments)]
fn report(
    k: &Kernel,
    i: usize,
    bits: u32,
    a: u8,
    d: usize,
    r: &mut Receipt,
    hits: &mut Vec<Pos>,
) -> Option<bool> {
    let b = k.bands[i];
    let end = b.dst() + b.end() - band_begin(&k.bands, i);
    let (mut l, mut h) = (b.dst(), end);
    while l < h {
        let j = (l + h) / 2;
        if cmp_after(k, j, bits, a, d, r).is_lt() {
            l = j + 1;
        } else {
            h = j;
        }
    }
    // If we reached this band's end the caller may continue in the next.
    while l < end {
        if !cmp_after(k, l, bits, a, d, r).is_eq() {
            return Some(false);
        }
        if hits.len() >= BUDGET {
            return None;
        }
        hits.push(Pos {
            row: l,
            offset: (entry(k, b.code() as usize).len() - (4 - d)) as u32,
        });
        l += 1;
    }
    Some(true)
}
// The code gives every fully contained quartet. The remaining starts
// have a unique first seam after s=1,2,3 copies of the same letter.
fn locate(k: &Kernel, bits: u32, r: &mut Receipt) -> Option<Vec<Pos>> {
    let mut codes = vec![
        Summary {
            suffix: 1,
            first: 0,
            last: 0
        };
        k.lens.len()
    ];
    let mut offsets = Vec::new();
    for (id, c) in codes.iter_mut().enumerate().skip(256) {
        let w = entry(k, id);
        r.scanned += w.len();
        let n = w.len();
        if n >= 2 && w[n - 2] == w[n - 1] {
            c.suffix = 2;
            if n >= 3 && w[n - 3] == w[n - 1] {
                c.suffix = 3;
            }
        }
        c.first = offsets.len();
        for (i, b) in w.windows(4).enumerate() {
            if b[0] == b[1] && b[0] == b[2] && b[0] == b[3] {
                if offsets.len() >= BUDGET {
                    return None;
                }
                offsets.push(i as u32)
            }
        }
        c.last = offsets.len();
    }
    let mut hits = Vec::new();
    for a in 0..256 {
        let lo = k.boundaries[a];
        let hi = k.boundaries.get(a + 1).copied().unwrap_or(k.bands.len());
        if lo == hi {
            continue;
        }
        let begin = begin_match(k, lo, hi, bits, a as u8, 3, r);
        for i in begin..hi {
            if !report(k, i, bits, a as u8, 3, r, &mut hits)? {
                break;
            }
        }
        for i in lo..hi {
            let b = k.bands[i];
            let s = codes[b.code() as usize];
            if s.suffix >= 2 {
                r.checked += 1;
                for g in 2..=s.suffix {
                    report(k, i, bits, a as u8, 4 - g as usize, r, &mut hits)?;
                }
            }
            if s.first != s.last {
                let width = b.end() - band_begin(&k.bands, i);
                for &offset in &offsets[s.first..s.last] {
                    if hits.len() + width as usize > BUDGET {
                        return None;
                    }
                    r.interior += width as usize;
                    for row in b.dst()..b.dst() + width {
                        hits.push(Pos { row, offset });
                    }
                }
            }
        }
    }
    r.tails = hits.len() - r.interior;
    Some(hits)
}
// Reset at the finite mark. Count words with a=0 can have zero output
// length, so this must finish on unmodified words.
fn accept(k: &Kernel, bits: u32, mark: u32, mut hits: Vec<Pos>) -> Option<Vec<(Pos, u8)>> {
    let seam = Pos {
        row: mark,
        offset: 0,
    };
    #[derive(Default, Clone, Copy)]
    struct H {
        path: [Pos; 4],
        parent: bool,
        next: Option<(usize, u8)>,
    }
    let mut nodes = Vec::with_capacity(hits.len());
    hits.sort_unstable();
    hits.retain(|&x| {
        let mut u = H::default();
        let mut y = x;
        for i in 0..4 {
            y = successor(k, bits, y);
            if i < 3 && y == seam {
                return false;
            }
            u.path[i] = y;
        }
        nodes.push(u);
        true
    });
    for i in 0..hits.len() {
        for (j, y) in nodes[i].path.into_iter().enumerate() {
            if y == seam {
                break;
            }
            if let Ok(v) = hits.binary_search(&y) {
                if nodes[v].parent {
                    return None;
                }
                nodes[v].parent = true;
                nodes[i].next = Some((v, j as u8 + 1));
                break;
            }
        }
    }
    let mut edits = Vec::with_capacity(hits.len());
    let mut reached = 0;
    for i in 0..hits.len() {
        if nodes[i].parent {
            continue;
        }
        let (mut j, mut wait) = (i, 0u8);
        loop {
            reached += 1;
            if reached > hits.len() {
                return None;
            }
            if wait == 0 {
                let x = nodes[j].path[3];
                if x == seam {
                    return None;
                }
                edits.push((x, at(k, bits, hits[j])));
                wait = 5;
            }
            if let Some((v, d)) = nodes[j].next {
                j = v;
                wait = wait.saturating_sub(d);
            } else {
                break;
            }
        }
    }
    // Unreached conflict cycles need the reference treatment.
    if reached != hits.len() {
        return None;
    }
    edits.sort_unstable();
    Some(edits)
}
fn put_entry(k: &mut Kernel, id: usize, bytes: &[u8]) {
    let (slot, len) = if bytes.len() <= INLINE {
        let mut z = [0; INLINE];
        z[..bytes.len()].copy_from_slice(bytes);
        (z, bytes.len() as u8)
    } else {
        let start = k.spelling.len() as u32;
        k.spelling.extend_from_slice(bytes);
        (long_slot(start, k.spelling.len() as u32), LONG)
    };
    if id < k.lens.len() {
        debug_assert!(id >= 256);
        k.lens[id] = len;
        k.inline16[id] = slot;
    } else {
        debug_assert_eq!(id, k.lens.len());
        k.lens.push(len);
        k.inline16.push(slot);
    }
}
fn compile_seams(
    k: &mut Kernel,
    stats: Counts,
    mark: u32,
    bits: u32,
    n: usize,
) -> Option<(usize, Receipt)> {
    if stats.thick_area + stats.retained != n
        || k.predecessor.is_some()
        || !k.extra.is_empty()
        || !lanes::fits(false, k.lens.len(), stats.retained as u32, bits)
    {
        return None;
    }
    let mut r = Receipt {
        probes: 0,
        reads: 0,
        tails: 0,
        checked: 0,
        interior: 0,
        scanned: 0,
    };
    let raw = locate(k, bits, &mut r)?;
    let edits = accept(k, bits, mark, raw)?;
    let mut tail = &edits[..];
    let mut expected = n;
    let mut space = 0;
    let mut buf = Vec::new();
    while let Some(&(start, _)) = tail.first() {
        let e = k.edges[start.row as usize];
        let w = entry(k, (e >> bits) as usize);
        let mut i = 0;
        buf.clear();
        while let Some(&(x, a)) = tail.first().filter(|(x, _)| x.row == start.row) {
            let j = x.offset as usize;
            if j < i {
                return None;
            }
            buf.extend_from_slice(&w[i..j]);
            let copies = w[j] as usize;
            buf.resize(buf.len() + copies, a);
            expected = expected - 1 + copies;
            i = j + 1;
            tail = &tail[1..];
        }
        buf.extend_from_slice(&w[i..]);
        space += buf.len();
        if space > 1280000 {
            return None;
        }
        let id = k.lens.len();
        put_entry(k, id, &buf);
        k.edges[start.row as usize] = (e & ((1 << bits) - 1)) | ((id as u32) << bits);
    }
    if !lanes::fits(false, k.lens.len(), stats.retained as u32, bits)
        || !(1..=1280000).contains(&expected)
    {
        return None;
    }
    Some((expected as usize, r))
}
