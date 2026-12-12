// Appended to archived open.rs. No column, histogram, LF or rank/select
// arguments in the certificate. Words must still have their original spellings.
#[derive(Clone, Copy)]
struct Summary {
    suffix: u8,
    starts4: bool,
    carry: bool,
    delta: i32,
    hits: usize,
}
impl Summary {
    const LITERAL: Self = Summary {
        suffix: 1,
        starts4: false,
        carry: false,
        delta: 0,
        hits: 0,
    };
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
// A band maps consecutive starting coordinates to increasing
// arrivals. Test the first element >= a^d by lower_bound.
fn inside(k: &Kernel, i: usize, bits: u32, a: u8, d: usize, r: &mut Receipt) -> bool {
    let b = k.bands[i];
    let (mut l, mut h) = (b.dst(), b.dst() + b.end() - band_begin(&k.bands, i));
    while l < h {
        let m = (l + h) / 2;
        match cmp_after(k, m, bits, a, d, r) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Less => l = m + 1,
            std::cmp::Ordering::Greater => h = m,
        }
    }
    false
}
// For all last letters a, the concatenation of these band images
// is again increasing. Find the first crossing after one a.
fn triple(k: &Kernel, mut i: usize, end: usize, bits: u32, a: u8, r: &mut Receipt) -> bool {
    let mut h = end;
    while i < h {
        let b = (i + h) / 2;
        let band = k.bands[b];
        let last = band.dst() + band.end() - band_begin(&k.bands, b) - 1;
        match cmp_after(k, last, bits, a, 3, r) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Less => i = b + 1,
            std::cmp::Ordering::Greater => h = b,
        }
    }
    i < end && inside(k, i, bits, a, 3, r)
}
fn summary(v: &[u8], buf: &mut Vec<u8>) -> Summary {
    let mut s = Summary::LITERAL;
    if v.len() > 1 && v[v.len() - 1] == v[v.len() - 2] {
        s.suffix = 2;
        if v.len() > 2 && v[v.len() - 1] == v[v.len() - 3] {
            s.suffix = 3;
        }
    }
    if v.len() < 4 {
        return s;
    }
    let (mut i, mut start) = (0, 0);
    while i + 4 <= v.len() {
        let a = v[i];
        if v[i + 1] == a && v[i + 2] == a && v[i + 3] == a {
            if i == 0 {
                s.starts4 = true
            }
            if i + 4 == v.len() {
                s.carry = true;
                break;
            }
            if start == 0 {
                buf.clear()
            }
            buf.extend_from_slice(&v[start..i + 4]);
            let copies = v[i + 4] as usize;
            buf.resize(buf.len() + copies, a);
            s.delta += copies as i32 - 1;
            s.hits += 1;
            i += 5;
            start = i;
        } else {
            i += 1;
        }
    }
    if start != 0 {
        buf.extend_from_slice(&v[start..]);
    }
    s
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
    let mut v = vec![Summary::LITERAL; k.lens.len()];
    let mut buf = Vec::new();
    let mut changes = Vec::new();
    let mut space = 0;
    for (id, s) in v.iter_mut().enumerate().skip(256) {
        let word = entry(k, id);
        r.scanned += word.len();
        *s = summary(word, &mut buf);
        if s.hits != 0 {
            space += buf.len();
            if space > 1280000 {
                return None;
            }
            changes.push((id, buf.clone()));
        }
    }
    let mask = (1 << bits) - 1;
    let mut pending = Vec::new();
    let mut expected = n as i64;
    for a in 0..256 {
        let lo = k.boundaries[a];
        let hi = k.boundaries.get(a + 1).copied().unwrap_or(k.bands.len());
        if lo == hi {
            continue;
        }
        if triple(k, lo, hi, bits, a as u8, &mut r) {
            return None;
        }
        for i in lo..hi {
            let b = k.bands[i];
            let id = b.code() as usize;
            let s = v[id];
            let width = b.end() - band_begin(&k.bands, i);
            if s.suffix >= 2 {
                r.checked += 1;
                if inside(k, i, bits, a as u8, 4 - s.suffix as usize, &mut r) {
                    return None;
                }
            }
            expected += s.delta as i64 * width as i64;
            r.interior += s.hits * width as usize;
            if s.carry {
                if pending.len() + width as usize > 2048 {
                    return None;
                }
                for j in b.dst()..b.dst() + width {
                    let dest = k.edges[j as usize] & mask;
                    if dest == mark {
                        return None;
                    }
                    pending.push((dest, a as u8));
                }
            }
        }
    }
    // Certificate checked using original words. Each destination is distinct.
    for (id, b) in changes {
        put_entry(k, id, &b)
    }
    r.tails = pending.len();
    for (j, a) in pending {
        let e = k.edges[j as usize];
        let id = (e >> bits) as usize;
        if v[id].starts4 {
            return None;
        }
        let w = entry(k, id);
        let copies = w[0] as usize;
        expected += copies as i64 - 1;
        space += copies + w.len() - 1;
        if space > 1280000 {
            return None;
        }
        buf.clear();
        buf.resize(copies, a);
        buf.extend_from_slice(&w[1..]);
        let c = k.lens.len();
        put_entry(k, c, &buf);
        k.edges[j as usize] = (e & mask) | ((c as u32) << bits);
    }
    if !lanes::fits(false, k.lens.len(), stats.retained as u32, bits)
        || !(1..=1280000).contains(&expected)
    {
        return None;
    }
    Some((expected as usize, r))
}
