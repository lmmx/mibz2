#![forbid(unsafe_code)]
use std::{env, fs, hint::black_box, mem::size_of, time::Instant};
type Result<T> = std::result::Result<T, &'static str>;
const MAX: usize = 900_000;

struct Block {
    alphabet: Vec<u8>,
    tokens: Vec<u16>,
    primary: usize,
    crc: u32,
}

enum Map {
    Explicit(Vec<u32>),
    Radix {
        n: usize,
        b: usize,
        h: usize,
        power: usize,
        bias: usize,
        words: Vec<u8>,
    },
}
fn mtf(seq: &mut [u8], r: usize) -> u8 {
    seq[..=r].rotate_right(1);
    seq[0]
}

// Recognize before performing a full MTF. All members have no adjacent
// equal bytes, so there is exactly one token per row (possibly initial RUNA).
fn detect(block: &Block) -> Option<Map> {
    let a = block.alphabet.len();
    let n = block.tokens.len();
    if !(2..n).contains(&a) || n > MAX {
        return None;
    }
    let inv = (1..a).find(|&k| (k * n) % a == 1)?;
    let mut seq = block.alphabet.clone();
    let mut b = 0;
    for (i, &t) in block.tokens[..a].iter().enumerate() {
        let r = match t {
            0 if i == 0 => 0,
            _ if t >= 2 && t as usize <= a => t as usize - 1,
            _ => return None,
        };
        if i == 0 {
            b = n * r % a;
        }
        if mtf(&mut seq, r) != block.alphabet[(b + a - i) * inv % a] {
            return None;
        }
    }
    if block.tokens[a..].iter().any(|&s| s as usize != a) {
        return None;
    }
    let (mut h, mut power, mut bias) = (1, a, b);
    while h < 8 && power * a <= 4096 {
        h += 1;
        power *= a;
        bias = bias * a + b;
    }
    let mut words = vec![0; h * power];
    for (mut q, w) in words.chunks_exact_mut(h).enumerate() {
        for c in w.iter_mut().rev() {
            *c = block.alphabet[q % a];
            q /= a;
        }
    }
    Some(Map::Radix {
        n,
        b,
        h,
        power,
        bias,
        words,
    })
}

fn explicit(block: &Block) -> Result<Map> {
    let mut seq = block.alphabet.clone();
    let mut pos = [0usize; 256];
    let mut l = Vec::with_capacity(MAX);
    let mut weight = 1usize;
    for &t in &block.tokens {
        let (c, w) = if t < 2 {
            let w = weight << t;
            weight *= 2;
            (seq[0], w)
        } else {
            if t as usize > seq.len() {
                return Err("rank");
            }
            weight = 1;
            (mtf(&mut seq, t as usize - 1), 1)
        };
        if w > MAX - l.len() {
            return Err("length");
        }
        pos[c as usize] += w;
        l.resize(l.len() + w, c);
    }
    let mut at = 0;
    for x in &mut pos {
        let w = *x;
        *x = at;
        at += w;
    }
    let mut links = vec![0; l.len()];
    for (y, &c) in l.iter().enumerate() {
        let x = &mut pos[c as usize];
        links[*x] = (y as u32) << 8 | (c as u32);
        *x += 1;
    }
    Ok(Map::Explicit(links))
}

fn build(block: &Block, guarded: bool) -> Result<Map> {
    if block.alphabet.is_empty() || !block.alphabet.windows(2).all(|p| p[0] < p[1]) {
        return Err("alphabet");
    }
    if block.tokens.is_empty() || block.tokens.len() > MAX {
        return Err("length");
    }
    let map = match guarded.then(|| detect(block)).flatten() {
        Some(d) => d,
        None => explicit(block)?,
    };
    if block.primary >= map.len() {
        return Err("primary");
    }
    Ok(map)
}
impl Map {
    fn len(&self) -> usize {
        match self {
            Self::Explicit(v) => v.len(),
            Self::Radix { n, .. } => *n,
        }
    }
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + match self {
                Self::Explicit(v) => 4 * v.capacity(),
                Self::Radix { words, .. } => words.capacity(),
            }
    }
    fn emit(&self, alpha: &[u8], mut x: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len());
        match self {
            Self::Explicit(v) => {
                for _ in 0..v.len() {
                    let w = v[x];
                    out.push(w as u8);
                    x = (w >> 8) as usize;
                }
            }
            &Self::Radix {
                n,
                b,
                h,
                power,
                bias,
                ref words,
            } => {
                for _ in 0..n / h {
                    let z = x * power + bias;
                    let lo = h * (z / n);
                    x = z % n;
                    out.extend_from_slice(&words[lo..lo + h]);
                }
                for _ in 0..n % h {
                    let z = x * alpha.len() + b;
                    out.push(alpha[z / n]);
                    x = z % n;
                }
            }
        }
        out
    }
}

const fn tab() -> [u32; 256] {
    let mut arr = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = (i as u32) << 24;
        let mut j = 0;
        while j < 8 {
            v = (v << 1) ^ if v >> 31 != 0 { 0x04c11db7 } else { 0 };
            j += 1;
        }
        arr[i] = v;
        i += 1;
    }
    arr
}
const TABLE: [u32; 256] = tab();
fn consume(map: &Map, block: &Block) -> Result<Vec<u8>> {
    let raw = map.emit(&block.alphabet, block.primary);
    let mut out = Vec::with_capacity(raw.len());
    let (mut last, mut k) = (0u8, 0u8);
    for c in raw {
        if k == 4 {
            out.resize(out.len() + c as usize, last);
            k = 0;
        } else {
            out.push(c);
            k = if last == c { k + 1 } else { 1 };
            last = c;
        }
    }
    if k == 4 {
        return Err("missing count");
    }
    let mut crc = !0u32;
    for &c in &out {
        crc = (crc << 8) ^ TABLE[((crc >> 24) as u8 ^ c) as usize];
    }
    if !crc != block.crc {
        return Err("crc");
    }
    Ok(out)
}

fn fixture(name: &str) -> (Block, usize) {
    let f = fs::read(name).unwrap();
    let num = |i| u32::from_le_bytes(f[i..i + 4].try_into().unwrap()) as usize;
    let at = 16 + num(0);
    (
        Block {
            alphabet: f[16..at].to_vec(),
            tokens: f[at..]
                .chunks_exact(2)
                .map(|s| u16::from_le_bytes([s[0], s[1]]))
                .collect(),
            primary: num(4),
            crc: num(12) as u32,
        },
        num(8),
    )
}

fn main() {
    println!(
        "case,round,guarded,hit,n,out_len,out_capacity,map_bytes,build_ns,consume_ns,total_ns"
    );
    for file in env::args().skip(1) {
        let (blk, n) = fixture(&file);
        let name = file.rsplit('/').next().unwrap();
        let dense = build(&blk, false).unwrap();
        let candidate = build(&blk, true).unwrap();
        assert_eq!(candidate.len(), n);
        assert_eq!(
            matches!(candidate, Map::Radix { .. }),
            name.starts_with('a')
        );
        assert_eq!(
            dense.emit(&blk.alphabet, blk.primary),
            candidate.emit(&blk.alphabet, blk.primary)
        );
        let expected = consume(&dense, &blk).unwrap();
        assert_eq!(consume(&candidate, &blk).unwrap(), expected);
        if let (Map::Explicit(v), Map::Radix { b, .. }) = (&dense, &candidate) {
            for (x, w) in v.iter().enumerate() {
                let z = blk.alphabet.len() * x + b;
                assert_eq!(*w, ((z % n) as u32) << 8 | blk.alphabet[z / n] as u32);
            }
        }
        drop((candidate, dense));
        if env::var_os("CHECK_ONLY").is_some() {
            continue;
        }
        for round in 0..11 {
            for guarded in [round % 2 == 1, round % 2 == 0] {
                let t = Instant::now();
                let map = build(black_box(&blk), guarded).unwrap();
                let split = Instant::now();
                let bytes = black_box(consume(&map, &blk).unwrap());
                let end = Instant::now();
                assert_eq!(bytes, expected);
                if round >= 2 {
                    println!(
                        "{name},{},{guarded},{},{n},{},{},{},{},{},{}",
                        round - 2,
                        matches!(map, Map::Radix { .. }),
                        bytes.len(),
                        bytes.capacity(),
                        map.bytes(),
                        (split - t).as_nanos(),
                        (end - split).as_nanos(),
                        (end - t).as_nanos()
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn encode(l: &[u8], a: u8) -> Block {
        let alphabet: Vec<u8> = (0..a).collect();
        let mut seq = alphabet.clone();
        let mut tokens = vec![];
        let mut i = 0;
        while i < l.len() {
            if seq[0] == l[i] {
                let mut k = l[i..].iter().take_while(|&&z| z == seq[0]).count();
                i += k;
                while k > 0 {
                    k -= 1;
                    tokens.push((k % 2) as u16);
                    k /= 2;
                }
            } else {
                let j = seq.iter().position(|&z| z == l[i]).unwrap();
                tokens.push((1 + j) as u16);
                mtf(&mut seq, j);
                i += 1;
            }
        }
        Block {
            alphabet,
            tokens,
            primary: 0,
            crc: 0,
        }
    }

    #[test]
    fn exhaustive() {
        let (mut total, mut marks, mut hits) = (0, 0, 0);
        for (a, limit) in [(2usize, 12u32), (3, 8)] {
            for n in 1..=limit {
                for mut k in 0..a.pow(n) {
                    let l: Vec<u8> = (0..n)
                        .map(|_| {
                            let c = k % a;
                            k /= a;
                            c as u8
                        })
                        .collect();
                    let mut order: Vec<usize> = (0..l.len()).collect();
                    order.sort_by_key(|&i| l[i]);
                    let blk = encode(&l, a as u8);
                    let d = build(&blk, false).unwrap();
                    let m = build(&blk, true).unwrap();
                    let n = l.len();
                    let expected = n > a
                        && (0..a).any(|b| {
                            order
                                .iter()
                                .enumerate()
                                .all(|(x, &y)| a * x + b == n * l[y] as usize + y)
                        });
                    assert_eq!(matches!(m, Map::Radix { .. }), expected);
                    if expected {
                        hits += 1;
                    }
                    total += 1;
                    for p in 0..n {
                        let mut x = p;
                        let raw: Vec<u8> = (0..n)
                            .map(|_| {
                                x = order[x];
                                l[x]
                            })
                            .collect();
                        assert_eq!(m.emit(&blk.alphabet, p), raw);
                        assert_eq!(d.emit(&blk.alphabet, p), raw);
                        marks += 1;
                    }
                }
            }
        }
        println!("columns={total} marks={marks} hits={hits}");
    }

    #[test]
    fn malformed() {
        let mut x = encode(&[0; 4], 1);
        for arm in [false, true] {
            assert_eq!(consume(&build(&x, arm).unwrap(), &x), Err("missing count"));
        }
        x = encode(&[1, 0, 1, 0, 1], 2);
        assert!(matches!(build(&x, true), Ok(Map::Radix { .. })));
        assert_eq!(consume(&build(&x, true).unwrap(), &x), Err("crc"));
        x.primary = 5;
        assert_eq!(build(&x, true).err(), Some("primary"));
        x.primary = 0;
        x.tokens[3] = 3;
        assert_eq!(build(&x, true).err(), Some("rank"));
        x.tokens = vec![1; 20];
        assert_eq!(build(&x, true).err(), Some("length"));
        x.alphabet = vec![1, 1];
        assert_eq!(build(&x, true).err(), Some("alphabet"));
    }
}
