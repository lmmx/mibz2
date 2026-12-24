//! Terminal prefix projection, specified and priced in COORDINATES.md.
//! This is a safe constructor diagnostic. No decoder path calls it.
use super::{load_blocks, Block, Strip};
use std::hint::black_box;
use std::time::Instant;

const TAG: u32 = 1 << 31;
const EMPTY: u32 = 0;
const FULL: u8 = 0;
const B: u8 = 1;
const AB: u8 = 2;

#[derive(Default, Clone, Copy)]
struct Piece {
    // Low half is previous, high half is next. TAG | rank has no links.
    link: [u32; 2],
    width: u32,
    word: u32,
}

#[derive(Default)]
struct Arena {
    nodes: Vec<Piece>,
    tape: Vec<u8>,
    // Only used by AB. Entries other than starts are never read.
    starts: Vec<u16>,
    // Same ready-to-seal order in each arm. (bottom rank, width, tape offset)
    out: Vec<[u32; 3]>,
}

impl Arena {
    fn bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Piece>()
            + self.tape.capacity()
            + 2 * self.starts.capacity()
            + 12 * self.out.capacity()
    }

    fn push(&mut self, width: u32, word: u32) -> usize {
        let i = self.nodes.len();
        self.nodes.push(Piece {
            width,
            word,
            link: [0; 2],
        });
        i
    }

    // Link p to q on d, 0 denoting the boundary.
    #[inline(always)]
    fn arc(&mut self, d: usize, p: usize, q: usize) {
        self.nodes[p].link[d] = (self.nodes[p].link[d] & 65535) | ((q as u32) << 16);
        self.nodes[q].link[d] = (self.nodes[q].link[d] & !65535) | p as u32;
    }
    #[inline(always)]
    fn tail(&self, d: usize) -> usize {
        self.nodes[0].link[d] as u16 as usize
    }
    #[inline(always)]
    fn pop(&mut self, d: usize, i: usize) {
        self.arc(d, self.nodes[i].link[d] as u16 as usize, 0);
    }

    // d is the active side of these gaps. Prefix terminals on 1-d
    // are either linked in their original order or assigned a rank.
    fn build_side<const MODE: u8, const D: usize>(&mut self, b: &Block) -> u32 {
        let other = 1 - D;
        let mut previous = 0;
        let mut t0 = 0;
        let mut t1 = 0;
        let mut at = 0;
        let mut rank = 0;
        for j in 0..=b.strips.len() {
            let (id, begin, end) = if j == b.strips.len() {
                (0, b.n, b.n)
            } else {
                let i = if D == 0 { j } else { b.img_idx[j] };
                let s = b.strips[i];
                let a = if D == 0 { s.from } else { s.to };
                (i + 1, a, a + s.width)
            };
            if begin > at {
                let g = self.push(begin - at, EMPTY);
                self.arc(D, previous, g);
                previous = g;
                if MODE == AB || (MODE == B && other == 1) {
                    self.nodes[g].link[other] = TAG | rank;
                } else {
                    if t0 == 0 {
                        t0 = g;
                    } else {
                        self.arc(other, t1, g);
                    }
                    t1 = g;
                }
                rank += begin - at;
            }
            self.arc(D, previous, id);
            previous = id;
            at = end;
        }
        if t0 != 0 {
            let first = (self.nodes[0].link[other] >> 16) as usize;
            self.arc(other, 0, t0);
            self.arc(other, t1, first);
        }
        rank
    }

    fn range(&self, p: u32) -> std::ops::Range<usize> {
        let s = p as usize;
        let len = u32::from_le_bytes(self.tape[s..s + 4].try_into().unwrap()) as usize;
        s + 4..s + 4 + len
    }

    #[inline]
    fn join(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 || y == 0 {
            return x | y;
        }
        let a = self.range(x);
        let b = self.range(y);
        let p = self.tape.len() as u32;
        self.tape
            .extend_from_slice(&((a.len() + b.len()) as u32).to_le_bytes());
        self.tape.extend_from_within(a);
        self.tape.extend_from_within(b);
        p
    }

    // Install the short node at the right end of the wide node's other
    // occurrence. An equal cut replaces that whole occurrence.
    #[inline(always)]
    fn transfer<const MODE: u8, const D: usize, const COUNT: bool>(
        &mut self,
        short: usize,
        wide: usize,
        left: u32,
        splits: &mut [usize; 2],
    ) {
        let side = self.nodes[wide].link[D];
        if (MODE == AB || (MODE == B && D == 1)) && side & TAG != 0 {
            self.nodes[short].link[D] = side + left;
            if COUNT && left != 0 {
                splits[D] += 1;
            }
        } else {
            let p = if left == 0 {
                side as u16 as usize
            } else {
                wide
            };
            self.arc(D, p, short);
            self.arc(D, short, (side >> 16) as usize);
        }
        if MODE == AB {
            let [top, bot] = self.nodes[short].link;
            if top & bot & TAG != 0 {
                self.starts[(top & !TAG) as usize] = short as u16;
            }
        }
    }

    #[inline(never)]
    fn run<const MODE: u8, const COUNT: bool>(&mut self, b: &Block) -> Option<[usize; 6]> {
        if b.n > 900_000 || 3 * b.strips.len() + 3 > 32768 {
            return None;
        }
        self.nodes.clear();
        self.out.clear();
        self.tape.clear();
        self.tape.extend_from_slice(&[0; 4]);
        self.push(0, EMPTY);
        for c in 0..=255u8 {
            self.tape.extend_from_slice(&[1, 0, 0, 0, c]);
        }
        for s in &b.strips {
            self.push(s.width, 4 + 5 * u32::from(s.byte));
        }
        // Build both active lists before attaching the opposite prefixes.
        // Save the first prefix while the second active list is built.
        let m = self.build_side::<MODE, 0>(b);
        let first_prefix = self.nodes[0].link[1];
        self.nodes[0].link[1] = 0;
        let m1 = self.build_side::<MODE, 1>(b);
        assert_eq!(m, m1);
        if MODE == FULL && first_prefix != 0 {
            let first = (self.nodes[0].link[1] >> 16) as usize;
            self.arc(1, 0, (first_prefix >> 16) as usize);
            self.arc(1, first_prefix as u16 as usize, first);
        }
        if MODE == AB {
            self.starts.resize(m as usize, 0);
        }
        let mut rem = b.n;
        let mut splits = [0; 2];
        let mut steps = 0;
        let mut puts = 0;
        let mut gaps = [0; 2];
        if COUNT {
            for node in &self.nodes[1..] {
                for (d, g) in gaps.iter_mut().enumerate() {
                    *g += (node.link[d] & TAG != 0) as usize;
                }
            }
        }
        while rem > 0 {
            let x = self.tail(0);
            let y = self.tail(1);
            let a = self.nodes[x].width;
            let b = self.nodes[y].width;
            let w = a.min(b);
            assert!(w > 0 && w <= rem);
            rem -= w;
            if COUNT {
                steps += 1;
            }
            if x == y {
                self.pop(0, x);
                self.pop(1, y);
                continue;
            }
            let wx = self.nodes[x].word;
            let wy = self.nodes[y].word;
            if COUNT && wx != 0 && wy != 0 {
                puts += 1;
            }
            let word = self.join(wx, wy);
            if self.tape.len() > 1 << 20 {
                return None;
            }
            if a <= b {
                self.pop(0, x);
                self.transfer::<MODE, 0, COUNT>(x, y, b - w, &mut splits);
                self.nodes[x].word = word;
                if a == b {
                    self.pop(1, y);
                } else {
                    self.nodes[y].width = b - w;
                }
            } else {
                self.pop(1, y);
                self.transfer::<MODE, 1, COUNT>(y, x, a - w, &mut splits);
                self.nodes[y].word = word;
                self.nodes[x].width = a - w;
            }
        }
        if MODE == FULL {
            let mut p = 0;
            let mut i = (self.nodes[0].link[1] >> 16) as usize;
            while i != 0 {
                let next = self.nodes[i].link[1] >> 16;
                self.nodes[i].link[1] = TAG | p;
                p += self.nodes[i].width;
                i = next as usize;
            }
            assert_eq!(p, m);
        }
        let mut p = 0;
        let mut i = (self.nodes[0].link[0] >> 16) as usize;
        while p < m {
            if MODE == AB {
                i = self.starts[p as usize] as usize;
            }
            let node = self.nodes[i];
            assert!(node.width > 0 && node.link[1] & TAG != 0);
            self.out.push([node.link[1] & !TAG, node.width, node.word]);
            p += node.width;
            i = (node.link[0] >> 16) as usize;
        }
        assert_eq!(p, m);
        if COUNT {
            for d in 0..2 {
                if MODE == AB || (MODE == B && d == 1) {
                    assert_eq!(gaps[d] + splits[d], self.out.len());
                }
            }
        }
        Some([steps, puts, gaps[0], gaps[1], splits[0], splits[1]])
    }
}

// Independent row oracle. For every bottom terminal in S, follow the
// inverse strip translations in full coordinates up to LF(S). The order
// of the remaining LF(S) positions gives the top terminal ranks.
fn check_rows(b: &Block, a: &Arena) {
    let n = b.n as usize;
    let mut psi = vec![None; n];
    let mut retained = vec![true; n];
    for s in &b.strips {
        for k in 0..s.width {
            let x = (s.to + k) as usize;
            let y = (s.from + k) as usize;
            assert!(psi[x].replace((y, s.byte)).is_none());
            assert!(retained[y]);
            retained[y] = false;
        }
    }
    let s: Vec<_> = (0..n).filter(|&i| retained[i]).collect();
    let t: Vec<_> = (0..n).filter(|&i| psi[i].is_none()).collect();
    let mut seen = vec![false; s.len()];
    let mut top = 0;
    for &[bot, w, word] in &a.out {
        let label = &a.tape[a.range(word)];
        for k in bot..bot + w {
            assert!(!std::mem::replace(&mut seen[k as usize], true));
            let mut x = s[k as usize];
            for &byte in label {
                let (y, c) = psi[x].unwrap();
                assert_eq!(byte, c);
                x = y;
            }
            assert_eq!(x, t[top]);
            top += 1;
        }
    }
    assert_eq!(top, s.len());
}

fn check(b: &Block, arenas: &mut [Arena; 3]) -> [usize; 6] {
    let [full, one, two] = arenas;
    let a = full.run::<FULL, true>(b).unwrap();
    let c = one.run::<B, true>(b).unwrap();
    let d = two.run::<AB, true>(b).unwrap();
    assert_eq!(&a[..2], &c[..2]);
    assert_eq!(&a[..2], &d[..2]);
    for arm in [one, two] {
        assert_eq!(full.out, arm.out);
        assert_eq!(full.tape, arm.tape);
    }
    check_rows(b, full);
    d
}

#[test]
fn binary_columns() {
    for n in 1..=7 {
        for l in 0..1usize << n {
            for mark in 0..n {
                let mut b = Block {
                    n: n as u32,
                    counts: [0; 256],
                    strips: vec![],
                    img_idx: vec![],
                };
                let mut seen = [0, n as u32 - l.count_ones()];
                for i in 0..n {
                    let byte = (l >> i) & 1;
                    if i != mark {
                        b.img_idx.push(b.strips.len());
                        b.strips.push(Strip {
                            from: i as u32,
                            to: seen[byte],
                            width: 1,
                            byte: byte as u8,
                        });
                    }
                    seen[byte] += 1;
                }
                b.img_idx.sort_by_key(|&i| b.strips[i].to);
                check(&b, &mut Default::default());
            }
        }
    }
}

#[test]
#[ignore = "requires the two SHA-checked input panels"]
fn real() {
    let data = std::env::var("SCHUR_INPUTS").unwrap();
    let paths = (0..12).map(|w| format!("{data}/windows/wikidata-20261019/w{w:02}.bin"));
    let cost = std::env::var("SCHUR_COSTS").unwrap();
    let raw = vec![
        "80".into(),
        format!("{data}/prefix/wikidata-20261214/c06.bin"),
    ];
    for (name, mode, args, count) in [
        ("held", "raw-win", raw, 80),
        (
            "main",
            "wikidata-win",
            std::iter::once(cost).chain(paths).collect(),
            233,
        ),
    ] {
        let blocks = load_blocks(mode, &args);
        assert_eq!(blocks.len(), count);
        let mut arenas: [Arena; 3] = Default::default();
        for (i, b) in blocks.iter().enumerate() {
            let [s, p, g0, g1, q0, q1] = check(b, &mut arenas);
            let m: u32 = arenas[0].out.iter().map(|r| r[1]).sum();
            println!(
                "rows {name} {i} {} {} {} {} {s} {p} {g0} {g1} {q0} {q1} {} {}",
                b.n,
                m,
                b.strips.len(),
                arenas[0].nodes.len() - 1,
                arenas[0].out.len(),
                arenas[0].tape.len() - 4 - 256 * 5 - 4 * p
            );
        }
        println!("capacity {name} {:?}", arenas.each_ref().map(Arena::bytes));
        if std::env::var_os("SCHUR_TIME").is_none() {
            continue;
        }
        for r in 0..10 {
            for j in 0..3 {
                let k = (r + j) % 3;
                let a = &mut arenas[k];
                let start = Instant::now();
                for b in &blocks {
                    match k {
                        0 => a.run::<FULL, false>(b),
                        1 => a.run::<B, false>(b),
                        _ => a.run::<AB, false>(b),
                    }
                    .unwrap();
                    black_box((&a.out, &a.tape));
                }
                println!("time {name} {r} {k} {}", start.elapsed().as_nanos());
            }
        }
    }
}
