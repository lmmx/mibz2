//! Chase of block k+1 stepped between groups of codes of block k's spelling (../../PREDICTIONS.md).
//! Research probe over captured, trusted blocks: needs AVX2, and checks nothing about its input.
use std::arch::x86_64::*;
use std::time::Instant;

const N: usize = 96;
const Q: usize = 32;
const LONG: u8 = 255;

struct Block {
    m: usize,
    root: usize,
    bits: u32,
    end: usize,
    links: Vec<u32>,
    slots: Vec<[u8; 16]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

fn load(p: &std::path::Path) -> Block {
    let d = std::fs::read(p).unwrap();
    let w = |i: usize| u32::from_le_bytes(d[i * 4..i * 4 + 4].try_into().unwrap());
    let (m, words, long, end) = (w(0) as usize, w(3) as usize, w(4) as usize, w(5) as usize);
    let mut at = 24;
    let links = (0..m).map(|i| w(6 + i)).collect();
    at += 4 * m;
    let slots = d[at..at + 16 * words]
        .chunks_exact(16)
        .map(|c| c.try_into().unwrap())
        .collect();
    at += 16 * words;
    let widths = d[at..at + words].to_vec();
    at += words;
    assert_eq!(d.len(), at + long);
    Block {
        m,
        root: w(1) as usize,
        bits: w(2),
        end,
        links,
        slots,
        widths,
        long: d[at..].to_vec(),
    }
}

/// Segment tapes, `CAP` codes apart, and where each segment ends.
struct Tape {
    codes: Vec<u16>,
    cap: usize,
    len: [usize; N],
    next: [usize; N],
    flat: Vec<u16>,
}

/// The lane bookkeeping every arm shares: quanta land in segment tapes, and a finished lane takes the next segment.
struct Lanes<const L: usize> {
    state: [u32; L],
    owner: [usize; L],
    next: usize,
    done: usize,
    init: [u32; N],
    at: [usize; N],
}

impl<const L: usize> Lanes<L> {
    fn new(b: &Block, links: &mut [u32], shift: u32, t: &mut Tape) -> Self {
        let at: [usize; N] = std::array::from_fn(|i| (b.root + i * b.m / N) % b.m);
        let stop = u32::MAX >> b.bits;
        let init = std::array::from_fn(|i| {
            std::mem::replace(&mut links[at[i] << shift], (stop << b.bits) | at[i] as u32)
        });
        t.len = [0; N];
        Lanes {
            state: std::array::from_fn(|k| init[k]),
            owner: std::array::from_fn(|k| k),
            next: L,
            done: 0,
            init,
            at,
        }
    }

    #[inline(always)]
    fn quantum(&mut self, b: &Block, batch: &[[u16; Q]; L], t: &mut Tape) {
        let stop = u32::MAX >> b.bits;
        for k in 0..L {
            let s = self.owner[k];
            if s == N {
                continue;
            }
            let ended = self.state[k] >> b.bits == stop;
            let len = if ended {
                batch[k].iter().position(|&c| c == stop as u16).unwrap_or(Q)
            } else {
                Q
            };
            let to = s * t.cap + t.len[s];
            t.codes[to..to + Q].copy_from_slice(&batch[k]);
            t.len[s] += len;
            if ended {
                let a = (self.state[k] & ((1 << b.bits) - 1)) as usize;
                let off = (a + b.m - b.root) % b.m;
                t.next[s] = (off * N).div_ceil(b.m);
                self.done += 1;
                self.owner[k] = self.next.min(N);
                if self.next < N {
                    self.state[k] = self.init[self.next];
                    self.next += 1;
                }
            }
        }
    }

    fn close(self, links: &mut [u32], shift: u32, t: &mut Tape) {
        for (a, e) in self.at.into_iter().zip(self.init) {
            links[a << shift] = e;
        }
        t.flat.clear();
        let mut s = 0;
        for _ in 0..N {
            t.flat
                .extend_from_slice(&t.codes[s * t.cap..s * t.cap + t.len[s]]);
            s = t.next[s];
        }
        assert_eq!(s, 0);
    }
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    if len <= 64 {
        if len < 16 {
            return std::ptr::copy_nonoverlapping(src, dst, len);
        }
        let a = (len - 16).min(16);
        let (b, c) = (len - 16 - a, len - 16);
        let v = [0, a, b, c].map(|i| _mm_loadu_si128(src.add(i) as *const __m128i));
        for (i, v) in [0, a, b, c].into_iter().zip(v) {
            _mm_storeu_si128(dst.add(i) as *mut __m128i, v);
        }
        return;
    }
    let mut i = 0;
    while i + 32 <= len {
        _mm256_storeu_si256(
            dst.add(i) as *mut __m256i,
            _mm256_loadu_si256(src.add(i) as *const __m256i),
        );
        i += 32;
    }
    _mm256_storeu_si256(
        dst.add(len - 32) as *mut __m256i,
        _mm256_loadu_si256(src.add(len - 32) as *const __m256i),
    );
}

/// The shipped speller's loop, over `codes[from..to]`.
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn spell(b: &Block, mut p: *const u16, e: *const u16, mut d: *mut u8) -> *mut u8 {
    let (w, s, l) = (b.widths.as_ptr(), b.slots.as_ptr(), b.long.as_ptr());
    while p < e {
        let c = *p as usize;
        let n = *w.add(c);
        if n != LONG {
            _mm_storeu_si128(
                d as *mut __m128i,
                _mm_loadu_si128(s.add(c) as *const __m128i),
            );
            d = d.add(n as usize);
        } else {
            let r = s.add(c) as *const u32;
            let (from, to) = (
                r.read_unaligned() as usize,
                r.add(1).read_unaligned() as usize,
            );
            copy_long(d, l.add(from), to - from);
            d = d.add(to - from);
        }
        p = p.add(1);
    }
    d
}

/// Shipped shape: twelve lanes in registers.
#[inline(never)]
unsafe fn chase<const BITS: u32, const SHIFT: u32>(b: &Block, links: &mut [u32], t: &mut Tape) {
    let mut g = Lanes::<12>::new(b, links, SHIFT, t);
    let mut batch = [[0u16; Q]; 12];
    let p = links.as_ptr();
    while g.done < N {
        let mut state = g.state;
        for step in 0..Q {
            for k in 0..12 {
                let x = state[k];
                batch[k][step] = (x >> BITS) as u16;
                state[k] = *p.add(((x & ((1 << BITS) - 1)) as usize) << SHIFT);
            }
        }
        g.state = state;
        g.quantum(b, &batch, t);
    }
    g.close(links, SHIFT, t);
}

/// `L` lanes in memory; after each hop of all of them, `L` codes of `old` are spelled.
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn under<const BITS: u32, const SHIFT: u32, const L: usize>(
    b: &Block,
    links: &mut [u32],
    t: &mut Tape,
    old: &Block,
    tape: &[u16],
    out: *mut u8,
) -> *mut u8 {
    let mut g = Lanes::<L>::new(b, links, SHIFT, t);
    let mut batch = [[0u16; Q]; L];
    let p = links.as_ptr();
    let (mut c, e) = (tape.as_ptr(), tape.as_ptr().add(tape.len()));
    let mut d = out;
    while g.done < N {
        for step in 0..Q {
            for k in 0..L {
                let x = g.state[k];
                batch[k][step] = (x >> BITS) as u16;
                let y = *p.add(((x & ((1 << BITS) - 1)) as usize) << SHIFT);
                g.state[k] = y;
                _mm_prefetch::<_MM_HINT_T0>(
                    p.add(((y & ((1 << BITS) - 1)) as usize) << SHIFT) as *const i8
                );
            }
            let to = if (e.offset_from(c) as usize) > L {
                c.add(L)
            } else {
                e
            };
            d = spell(old, c, to, d);
            c = to;
        }
        g.quantum(b, &batch, t);
    }
    g.close(links, SHIFT, t);
    spell(old, c, e, d)
}

unsafe fn arm<const BITS: u32, const SHIFT: u32>(
    a: usize,
    b: &Block,
    links: &mut [u32],
    t: &mut Tape,
    old: &Block,
    tape: &[u16],
    out: *mut u8,
) -> *mut u8 {
    match a {
        0 | 5 => {
            chase::<BITS, SHIFT>(b, links, t);
            spell(old, tape.as_ptr(), tape.as_ptr().add(tape.len()), out)
        }
        1 => under::<BITS, SHIFT, 12>(b, links, t, old, tape, out),
        2 => under::<BITS, SHIFT, 16>(b, links, t, old, tape, out),
        3 => under::<BITS, SHIFT, 24>(b, links, t, old, tape, out),
        _ => under::<BITS, SHIFT, 32>(b, links, t, old, tape, out),
    }
}

fn run<const SHIFT: u32>(blocks: &[Block], label: &str, rounds: usize) {
    const NAMES: [&str; 6] = ["control", "L12", "L16", "L24", "L32", "control2"];
    let spread: Vec<Vec<u32>> = blocks
        .iter()
        .map(|b| {
            let mut v = vec![0; b.m << SHIFT];
            for (i, &e) in b.links.iter().enumerate() {
                v[i << SHIFT] = e;
            }
            v
        })
        .collect();
    let mut links = spread.clone();
    let tape = || Tape {
        codes: vec![0; N * 300_000],
        cap: 300_000,
        len: [0; N],
        next: [0; N],
        flat: Vec::with_capacity(300_000),
    };
    let mut out = vec![0u8; 2_000_000];
    // the true tapes, by a one-lane walk
    let tapes: Vec<Vec<u16>> = blocks
        .iter()
        .map(|b| {
            let (mut r, mask) = (b.root, (1u32 << b.bits) - 1);
            (0..b.m)
                .map(|_| {
                    let x = b.links[r];
                    r = (x & mask) as usize;
                    (x >> b.bits) as u16
                })
                .collect()
        })
        .collect();
    let mut t = tape();
    let mut time = vec![vec![0f64; rounds]; NAMES.len()];
    let mut want: Vec<Vec<u8>> = vec![Vec::new(); blocks.len()];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for r in 0..=rounds {
        for i in 0..blocks.len() {
            let j = (i + 1) % blocks.len();
            // A fresh random order each time: with a rotated one every arm always followed the same arm,
            // and two copies of the control differed by up to 20%.
            let mut order: [usize; 6] = std::array::from_fn(|q| q);
            for q in (1..6).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                order.swap(q, (seed % (q as u64 + 1)) as usize);
            }
            for a in order {
                let start = Instant::now();
                let d = unsafe {
                    let (b, l, o, c, d) = (
                        &blocks[j],
                        &mut links[j][..],
                        &blocks[i],
                        &tapes[i][..],
                        out.as_mut_ptr(),
                    );
                    match b.bits {
                        17 => arm::<17, SHIFT>(a, b, l, &mut t, o, c, d),
                        18 => arm::<18, SHIFT>(a, b, l, &mut t, o, c, d),
                        _ => continue,
                    }
                };
                let s = start.elapsed().as_secs_f64();
                let len = d as usize - out.as_ptr() as usize;
                if r == 0 {
                    assert_eq!(len, blocks[i].end);
                    assert!(t.flat == tapes[j], "tape {} {i}", NAMES[a]);
                    if want[i].is_empty() {
                        want[i] = out[..len].to_vec();
                    }
                    assert!(want[i] == out[..len], "bytes {} {i}", NAMES[a]);
                } else {
                    time[a][r - 1] += s;
                }
            }
        }
    }
    assert!(links == spread);
    let hops: usize = blocks.iter().map(|b| b.m).sum();
    let med = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 10], v[v.len() / 2], v[v.len() * 9 / 10])
    };
    for a in 0..NAMES.len() {
        let ns = med(time[a].iter().map(|s| s * 1e9 / hops as f64).collect()).1;
        let q = med((0..rounds).map(|r| time[a][r] / time[0][r]).collect());
        println!(
            "{label:16} {:9} {ns:.3} ns/hop+code   over control {:.3} [{:.3}, {:.3}]",
            NAMES[a], q.1, q.0, q.2
        );
    }
}

fn main() {
    let mut a = std::env::args().skip(1);
    let dir = a.next().unwrap();
    let rounds: usize = a.next().map_or(15, |v| v.parse().unwrap());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let blocks: Vec<Block> = files
        .iter()
        .map(|p| load(p))
        .filter(|b| b.bits == 17 || b.bits == 18)
        .collect();
    println!(
        "{} blocks, {} retained rows",
        blocks.len(),
        blocks.iter().map(|b| b.m).sum::<usize>()
    );
    run::<0>(&blocks, "natural", rounds);
    run::<4>(&blocks, "line a link", rounds);
}
