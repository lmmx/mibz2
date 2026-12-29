// Separate verifier. Compile this file alone, without mibz2, a staged
// checkout, or the constructor harness. Never use the implementation's
// band list, RLE projection, final dictionary or itinerary as an oracle.
#![forbid(unsafe_code)]
use std::{env, fs};
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn get(&mut self) -> usize {
        u32::from_le_bytes(self.bytes(4).try_into().unwrap()) as usize
    }
    fn many(&mut self, n: usize) -> Vec<usize> {
        (0..n).map(|_| self.get()).collect()
    }
    fn words(&mut self, n: usize) -> Vec<&'a [u8]> {
        (0..n)
            .map(|_| {
                let k = self.get();
                self.bytes(k)
            })
            .collect()
    }
}
fn read_be(data: &[u8], pos: usize, k: usize) -> usize {
    let mut v = 0;
    for j in pos..pos + k {
        v = (v << 1) | ((data[j / 8] >> (7 - j % 8)) & 1) as usize;
    }
    v
}
fn headers(data: &[u8]) -> Vec<(usize, usize)> {
    let mut h = vec![];
    let mut acc = 0u64;
    for (j, &b) in data.iter().enumerate() {
        acc = (acc << 8) | u64::from(b);
        for t in 0..8 {
            if (acc >> t) & 0xffffffffffff == 0x314159265359 {
                let z = j * 8 + 8 - t;
                assert_eq!(read_be(data, z + 32, 1), 0);
                h.push((read_be(data, z, 32), read_be(data, z + 33, 24)));
            }
        }
    }
    h
}
fn crc(data: &[u8], t: &[u32; 256]) -> usize {
    let mut c = !0u32;
    for &x in data {
        c = (c << 8) ^ t[((c >> 24) as u8 ^ x) as usize];
    }
    (!c) as usize
}
fn expand(bytes: &[u8]) -> (Vec<u8>, usize) {
    let mut raw = vec![];
    let mut cnt = 0usize;
    let mut tags = 0;
    for &b in bytes {
        if cnt == 4 {
            raw.extend(std::iter::repeat_n(*raw.last().unwrap(), b as usize));
            tags += 1;
            cnt = 0;
        } else {
            if raw.last() == Some(&b) {
                cnt += 1;
            } else {
                cnt = 1;
            }
            raw.push(b);
        }
    }
    assert_ne!(cnt, 4);
    (raw, tags)
}
fn pre(r: &mut Reader<'_>, expected: &[u8], p: usize) -> (usize, usize, usize) {
    let [n, m, root, ns, nb, bits, codes] = std::array::from_fn(|_| r.get());
    let thin = r.many(256);
    let histogram = r.many(256);
    assert_eq!(n, histogram.iter().sum::<usize>());
    assert_eq!(m, thin.iter().sum::<usize>());
    let mut last = vec![0u8; n];
    let mut retained = vec![usize::MAX; n];
    let mut rows = Vec::with_capacity(m);
    let mut x = 0;
    // Rebuild L rather than consulting the compressed itinerary.
    for _ in 0..ns {
        let (start, _before, wb) = (r.get(), r.get(), r.get());
        assert!(start >= x);
        rows.extend(x..start);
        x = start + (wb >> 8);
        last[start..x].fill(wb as u8);
    }
    rows.extend(x..n);
    assert_eq!(rows.len(), m);
    assert_eq!(rows[root], p, "marked row moved");
    for (letter, &count) in thin.iter().enumerate() {
        let mut prev = None;
        for _ in 0..count {
            let rank = r.get();
            assert!(prev.is_none_or(|x| x < rank));
            prev = Some(rank);
            let physical = rows[rank];
            assert_eq!(std::mem::replace(&mut retained[physical], rank), usize::MAX);
            last[physical] = letter as u8;
        }
    }
    r.bytes(nb * 12); // skip all claimed bands
    let edges = r.many(m);
    let book = r.words(codes);
    let mut freq = [0usize; 256];
    for &b in &last {
        freq[b as usize] += 1;
    }
    assert_eq!(&freq[..], &histogram[..]);
    // Stable scatter of physical row numbers, no piecewise transfer.
    let mut sum = 0;
    let mut start = freq.map(|c| {
        let p = sum;
        sum += c;
        p
    });
    let mut psi = vec![usize::MAX; n];
    for (i, &b) in last.iter().enumerate() {
        let k = &mut start[b as usize];
        psi[*k] = i;
        *k += 1;
    }
    let mut path = 0;
    for (j, &v) in rows.iter().enumerate() {
        let mut y = v;
        let e = edges[j];
        let mut remaining = book[e >> bits];
        loop {
            y = psi[y];
            path += 1;
            assert!(path <= n);
            assert_eq!(remaining.first(), Some(&last[y]), "unprojected label");
            remaining = &remaining[1..];
            if retained[y] != usize::MAX {
                break;
            }
        }
        assert!(remaining.is_empty());
        assert_eq!(e & ((1 << bits) - 1), retained[y], "first return");
    }
    let mut at = p;
    let mut bytes = Vec::with_capacity(n);
    for _ in 0..n {
        at = psi[at];
        bytes.push(last[at]);
    }
    assert_eq!(at, p);
    let (decoded, edits) = expand(&bytes);
    assert!(decoded == expected, "independent inverse output");
    (m, path, edits)
}
fn post(r: &mut Reader<'_>, expected: &[u8]) -> (usize, usize) {
    let [m, root, bits, size, ncodes] = std::array::from_fn(|_| r.get());
    let edges = r.many(m);
    let words = r.words(ncodes);
    let marker = r.get();
    let segments = marker & !(1 << 30);
    let cap = if marker == segments { 256 } else { 1024 };
    assert_eq!(size, expected.len());
    assert_eq!(segments, 96);
    let mut seen = vec![false; m];
    let mut pages = vec![false; m.div_ceil(cap) + 98];
    let mut x = root;
    let (mut visits, mut spelled) = (0, 0);
    for _ in 0..segments {
        let mut full = true;
        loop {
            let id = r.get();
            if id == 65535 {
                break;
            }
            assert!(full && !std::mem::replace(&mut pages[id], true));
            let count = r.get();
            assert!((1..=cap).contains(&count));
            full = count == cap;
            for v in r.bytes(count * 2).chunks_exact(2) {
                let k = u16::from_le_bytes([v[0], v[1]]) as usize;
                let e = edges[x];
                assert_eq!(k, e >> bits, "page name");
                assert!(!std::mem::replace(&mut seen[x], true));
                x = e & ((1 << bits) - 1);
                let word = words[k];
                assert!(
                    word == &expected[spelled..spelled + word.len()],
                    "edited payload"
                );
                visits += 1;
                spelled += word.len();
            }
        }
    }
    assert_eq!((visits, spelled, x), (m, size, root));
    (m, pages.into_iter().filter(|&u| u).count())
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let prefix = format!("{}/{}", a[1], a[2]);
    let stream = fs::read(format!("{prefix}.bz2")).unwrap();
    let expected = fs::read(format!("{prefix}.ref")).unwrap();
    let mark = headers(&stream);
    let prefix = format!("{prefix}.{}", a[3]);
    let csv = fs::read_to_string(format!("{prefix}.export.csv")).unwrap();
    let pre_bytes = fs::read(format!("{prefix}.original")).unwrap();
    let mut before = Reader(&pre_bytes);
    let post_bytes = fs::read(format!("{prefix}.edited")).unwrap();
    let mut after = Reader(&post_bytes);
    let table = std::array::from_fn(|j| {
        let mut x = (j as u32) << 24;
        for _ in 0..8 {
            x = if (x >> 31) != 0 {
                (x << 1) ^ 0x04c11db7
            } else {
                x << 1
            };
        }
        x
    });
    let mut lines = csv.lines();
    let fields: Vec<_> = lines.next().unwrap().split(',').collect();
    let mut sums = [0usize; 9];
    for (i, line) in lines.enumerate() {
        let v: Vec<usize> = line.split(',').map(|x| x.parse().unwrap()).collect();
        let get = |key: &str| v[fields.iter().position(|&k| k == key).unwrap()];
        let count = get("len");
        let end = sums[0] + count;
        let bytes = &expected[sums[0]..end];
        let (check, p) = mark[i];
        assert_eq!(crc(bytes, &table), check, "block CRC");
        assert_eq!(get("id"), i);
        sums[0] = end;
        sums[1] += 1;
        if get("m") != 0 {
            let (kept, walk, tags) = pre(&mut before, bytes, p);
            assert_eq!(kept, get("m"));
            sums[2] += 1;
            sums[3] += kept;
            sums[4] += walk;
            sums[5] += tags;
        }
        if get("chased") != 0 {
            let (k, n) = post(&mut after, bytes);
            sums[6] += 1;
            sums[7] += k;
            sums[8] += n;
        }
    }
    assert!(before.0.is_empty() && after.0.is_empty());
    assert_eq!(sums[..2], [expected.len(), mark.len()]);
    println!(
        "{} {} bytes blocks ranked ranks covered edits programs visits pages {:?}",
        a[2], a[3], sums
    );
}
