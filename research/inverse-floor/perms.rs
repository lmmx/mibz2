// Shared independent unpacker for same-line programs.
use std::io::Read;
pub(crate) fn load(r: &mut impl Read) -> u32 {
    let mut a = [0; 4];
    r.read_exact(&mut a).unwrap();
    u32::from_le_bytes(a)
}
pub(crate) fn item(bytes: &[u8], j: usize) -> u32 {
    u32::from_le_bytes(bytes[4 * j..4 * j + 4].try_into().unwrap())
}
// An independent unpacker. No C++ tables, marker mask, letters,
// frequency counts or rank stream are passed to the evaluator.
fn choose(n: usize, k: usize) -> usize {
    if n < k {
        return 0;
    }
    let mut y = 1;
    for d in 1..=k {
        y = y * (n - k + d) / d;
    }
    y
}
fn fact(n: usize) -> usize {
    (1..=n).product()
}
fn cuts(mut r: usize, n: usize) -> (usize, usize) {
    for i in 0..=n {
        if r <= n - i {
            return (i, i + r);
        }
        r -= n + 1 - i;
    }
    unreachable!()
}
// Ties in each length group are resolved with the low bits of
// actual target slots. No look through a target is necessary.
fn rank(line: &[u8], a: usize, b: usize, split: &[usize], base: usize, mode: usize) -> usize {
    let key = |i: usize| {
        let mut shape = [0u8; 16];
        let mut next = (item(line, i) & 0xfffff) as usize;
        let mut len = 0;
        while mode != 0 && next / 16 == base {
            let pos = next % 16;
            if mode == 1 && !(a..b).contains(&pos) {
                break;
            }
            let idx = split.partition_point(|&end| end <= pos);
            assert!(idx < split.len() && len < 15);
            // Group ordinal instead of the C++ group start. They give
            // the same lexicographic order for equal-length paths.
            shape[len] = idx as u8;
            len += 1;
            next = (item(line, pos) & 0xfffff) as usize;
        }
        (len, shape, next)
    };
    let mut ord = [(0, [0u8; 16], 0); 16];
    for i in a..b {
        ord[i - a] = key(i);
    }
    let n = b - a;
    ord[..n].sort_unstable();
    assert!(ord[..n].windows(2).all(|w| w[0] < w[1]));
    let mut total = 0;
    for i in a..b {
        let j = ord[..b - i].binary_search(&key(i)).unwrap();
        total += j * fact(b - i - 1);
        ord.copy_within(j + 1..b - i, j);
    }
    total
}
#[derive(Default)]
struct Bits(Vec<u8>, usize);
impl Bits {
    fn append(&mut self, v: usize, n: usize) {
        for j in 0..n {
            self.0.push(((v >> j) & 1) as u8);
        }
    }
    fn next(&mut self, n: usize) -> usize {
        let mut v = 0;
        for j in 0..n {
            v += usize::from(self.0[self.1 + j]) << j;
        }
        self.1 += n;
        v
    }
}
fn comb(mut v: usize, n: usize, k: usize) -> [usize; 16] {
    assert!(k <= 16 && v < choose(n, k));
    let mut z = [0; 16];
    let mut i = k;
    for m in (0..n).rev() {
        if i == 0 {
            break;
        }
        let c = choose(m, i);
        if c <= v {
            i -= 1;
            z[i] = m;
            v -= c;
        }
    }
    assert_eq!((i, v), (0, 0));
    z
}
fn bytes(v: usize, n: usize) -> ([u8; 3], usize) {
    assert!(v <= 0xffffff && (1..=3).contains(&n));
    ([(v >> 16) as u8, (v >> 8) as u8, v as u8], n)
}
fn hidden(line: &[u8], h: usize, j: usize, line_id: usize, mode: usize) -> ([u8; 3], usize) {
    let mut b = Bits::default();
    b.append(h, 3);
    b.append(h >> 8, 24);
    let k = if b.next(1) == 0 { 16 } else { b.next(4) };
    for i in k..16 {
        b.append(item(line, i) as usize, 30);
    }
    let t = if b.next(1) == 0 {
        2
    } else if b.next(1) == 0 {
        3
    } else {
        b.next(4) + 4
    };
    let base = choose(t + 2, 2);
    let total = choose(k - 1, t - 1) * base;
    let a = b.next((total - 1).ilog2() as usize + 1);
    let (first, second) = cuts(a % base, t);
    let mut split = comb(a / base, k - 1, t - 1);
    for s in &mut split[..t - 1] {
        *s += 1
    }
    split[t - 1] = k;
    let mut extra = 0usize;
    let mut combinations = 1usize;
    for i in (0..t).rev() {
        let begin = if i > 0 { split[i - 1] } else { 0 };
        let end = split[i];
        extra = extra * fact(end - begin) + rank(line, begin, end, &split[..t], line_id, mode);
        combinations *= fact(end - begin);
    }
    b.append(extra, combinations.ilog2() as usize);
    let common = if t == 2 { 0 } else { b.next(2) };
    let high = b.next(common * 8) << ((3 - common) * 8);
    for (i, &end) in split[..t].iter().enumerate() {
        let d = 1 + usize::from(i >= first) + usize::from(i >= second);
        let word = high | b.next(d.saturating_sub(common) * 8) << ((3 - d) * 8);
        if j < end {
            return bytes(word, d);
        }
    }
    unreachable!()
}
pub(crate) fn message(line: &[u8], j: usize, counts: &mut [usize; 4]) -> ([u8; 3], usize) {
    localized(line, j, counts, 0, 0)
}
pub(crate) fn localized(
    line: &[u8],
    j: usize,
    counts: &mut [usize; 4],
    line_id: usize,
    sense: usize,
) -> ([u8; 3], usize) {
    let mut h = 0usize;
    for i in (0..16).rev() {
        h = (h << 2) + ((item(line, i) >> 30) as usize);
    }
    let tag = h & 255;
    if tag < 153 {
        let (a, b) = cuts(tag, 16);
        counts[0] += 1;
        return bytes(h >> 8, 1 + usize::from(j >= a) + usize::from(j >= b));
    }
    if tag >= 248 {
        counts[3] += 1;
        return hidden(line, h, j, line_id, sense);
    }
    if let Some(q) = [153, 168, 183, 198, 213, 228, 243, 244]
        .iter()
        .position(|&x| x == tag)
    {
        counts[2] += 1;
        let v = (q << 24) + (h >> 8);
        let size = choose(26, 16);
        let group = v / size;
        let base = if group == 24 { 32 } else { group * 11 };
        let x = base + comb(v % size, 26, 16)[j] - j;
        assert!(x <= 255);
        return bytes(x << 16, 1);
    }
    counts[1] += 1;
    let k = 1 + (tag - 153) % 15;
    let mode = (tag - 153) / 15;
    assert!(mode < 6 && j < k);
    let a = (h >> 8) & 15;
    let c = (h >> 12) & 15;
    let mut z = Bits::default();
    z.append(h >> 16, 16);
    for i in k..16 {
        z.append(item(line, i) as usize, 30);
    }
    let common = mode % 3;
    let top = z.next(8 * common) << (8 * (3 - common));
    let mut last = 0;
    let mut current = top;
    for i in 0..=j {
        let d = 1 + usize::from(i >= a) + usize::from(i >= a + c);
        if d > common && (mode <= 2 || last != d || z.next(1) != 0) {
            current = top | (z.next(8 * (d - common)) << (8 * (3 - d)));
        }
        last = d;
    }
    bytes(current, last)
}
pub(crate) fn expand(raw: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let mut i = 0;
    while i < raw.len() {
        let a = raw[i];
        let mut length = 1;
        while length < 4 && raw.get(i + length) == Some(&a) {
            length += 1;
        }
        i += length;
        if length == 4 {
            length += raw[i] as usize;
            i += 1;
        }
        out.resize(out.len() + length, a);
    }
}
