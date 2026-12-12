// Dense independent model. Only the arithmetic grammar.rs uses to find
// and substitute counts is shared with the pool. No LF, sections or dense
// output are passed to locate, accept or compile_seams.
const INLINE: usize = 16;
const LONG: u8 = 255;
const BITS: u32 = 20;
const MASK: u32 = (1 << BITS) - 1;
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut a = [0; INLINE];
    a[..4].copy_from_slice(&start.to_le_bytes());
    a[4..8].copy_from_slice(&end.to_le_bytes());
    a
}
fn long_word<'a>(a: &[u8; INLINE], v: &'a [u8]) -> &'a [u8] {
    &v[u32::from_le_bytes(a[..4].try_into().unwrap()) as usize
        ..u32::from_le_bytes(a[4..8].try_into().unwrap()) as usize]
}
#[derive(Clone, Copy)]
struct Band {
    end: u32,
    dst: u32,
    code: u32,
}
impl Band {
    fn end(self) -> u32 {
        self.end
    }
    fn dst(self) -> u32 {
        self.dst
    }
    fn code(self) -> u32 {
        self.code
    }
}
#[derive(Default, Clone)]
struct Kernel {
    edges: Vec<u32>,
    bands: Vec<Band>,
    boundaries: Vec<usize>,
    spelling: Vec<u8>,
    lens: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    predecessor: Option<u32>,
    extra: Vec<u32>,
}
#[derive(Clone, Copy)]
struct Counts {
    thick_area: usize,
    retained: usize,
}
mod lanes {
    // Tiny cases use a scalar reader without a tag or minimum size.
    pub fn fits(_: bool, words: usize, _: u32, bits: u32) -> bool {
        words <= 1 << (32 - bits)
    }
}
include!("grammar.rs");
#[derive(Default, Debug)]
struct Ledger {
    sections: u64,
    multi: u64,
    full_lap_marks: u64,
    unfinished: u64,
    eligible: u64,
    with_count: u64,
    zero_words: u64,
    hits: u64,
    across: u64,
    long: u64,
}
fn scalar(f: &[u8], p: &[usize], mut i: usize) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    let (mut last, mut same) = (0, 0);
    for _ in 0..p.len() {
        let a = f[i];
        if same == 4 {
            v.resize(v.len() + a as usize, last);
            same = 0;
        } else {
            same = if a == last { same + 1 } else { 1 };
            last = a;
            v.push(a);
        }
        i = p[i];
    }
    if same == 4 {
        None
    } else {
        Some(v)
    }
}
fn check(l: &[u8], chosen: &[bool], log: &mut Ledger) {
    let n = l.len();
    let mut p: Vec<_> = (0..n).collect();
    p.sort_by_key(|&i| l[i]);
    let f: Vec<_> = p.iter().map(|&i| l[i]).collect();
    let section: Vec<_> = (0..n).filter(|&i| chosen[i]).collect();
    let m = section.len();
    let mut k = Kernel::default();
    for a in 0..256 {
        put_entry(&mut k, a, &[a as u8]);
    }
    let mut expected = Vec::new();
    let mut area = 0;
    let mut words = Vec::new();
    let mut edges = Vec::new();
    for (j, &start) in section.iter().enumerate() {
        let mut word = Vec::new();
        let mut i = start;
        loop {
            let mut x = i;
            if (0..4).all(|_| {
                let z = f[x] == f[i];
                x = p[x];
                z
            }) {
                expected.push(Pos {
                    row: j as u32,
                    offset: word.len() as u32,
                });
            }
            word.push(f[i]);
            i = p[i];
            area += 1;
            if chosen[i] {
                break;
            }
        }
        let id = (0..k.lens.len())
            .find(|&j| entry(&k, j) == word)
            .unwrap_or(k.lens.len());
        if id == k.lens.len() {
            put_entry(&mut k, id, &word)
        }
        let dst = section.binary_search(&i).unwrap();
        edges.push((*word.last().unwrap(), dst, j, id));
        k.edges.push(((id as u32) << BITS) | dst as u32);
        words.push(word);
    }
    edges.sort_unstable();
    let mut i = 0;
    for a in 0..256 {
        k.boundaries.push(k.bands.len());
        while i < m && edges[i].0 as usize == a {
            let (_, _, src, id) = edges[i];
            let begin = i;
            i += 1;
            while i < m && edges[i].3 == id && edges[i].2 == src + i - begin {
                i += 1
            }
            k.bands.push(Band {
                end: i as u32,
                dst: src as u32,
                code: id as u32,
            });
        }
    }
    assert_eq!(i, m);
    let mut r = Receipt {
        probes: 0,
        reads: 0,
        tails: 0,
        interior: 0,
        checked: 0,
        scanned: 0,
    };
    let mut hits = locate(&k, BITS, &mut r).unwrap();
    hits.sort_unstable();
    assert_eq!(hits, expected, "column {l:?} section {section:?}");
    log.sections += 1;
    log.hits += hits.len() as u64;
    log.across += r.tails as u64;
    log.long += k.lens.iter().filter(|&&x| x == LONG).count() as u64;
    let mut y = p[section[0]];
    let mut lap = 1;
    while y != section[0] {
        lap += 1;
        y = p[y];
    }
    if lap != n {
        log.multi += 1;
        return;
    }
    for (j, &row) in section.iter().enumerate() {
        log.full_lap_marks += 1;
        let mut u = k.clone();
        let opt = compile_seams(
            &mut u,
            Counts {
                thick_area: area - m,
                retained: m,
            },
            j as u32,
            BITS,
            n,
        );
        if let Some(gold) = scalar(&f, &p, row) {
            let (size, _) = opt.expect("false rejection");
            let mut z = Vec::new();
            let mut x = j;
            for _ in 0..m {
                let e = u.edges[x];
                let v = entry(&u, (e >> BITS) as usize);
                if v.is_empty() {
                    log.zero_words += 1
                }
                z.extend_from_slice(v);
                x = (e & MASK) as usize;
            }
            assert!(
                x == j && size == z.len() && z == gold,
                "column {l:?} mark {row} section {section:?}"
            );
            log.eligible += 1;
            log.with_count += u64::from(k.lens.len() != u.lens.len());
        } else {
            assert!(opt.is_none());
            log.unfinished += 1
        }
    }
}
fn main() {
    let mut log = Ledger::default();
    for (a, lim) in [(2usize, 8), (3, 6)] {
        for n in 1..=lim {
            for z in 0..a.pow(n as u32) {
                let l: Vec<_> = (0..n)
                    .map(|j| ((z / a.pow(j as u32) % a) * 255 / (a - 1)) as u8)
                    .collect();
                for bits in 1..(1usize << n) {
                    let chosen: Vec<_> = (0..n).map(|i| bits >> i & 1 == 1).collect();
                    check(&l, &chosen, &mut log);
                }
            }
        }
    }
    println!("exhaustive {log:?}");
    let mut seed = 13u64;
    for a in [0, 65, 255] {
        for count in [0, 1, 65, 255] {
            for k in 4..=30 {
                let mut t = vec![a; k];
                t.extend([count; 5]);
                t.extend([7, 255, 8, 9, 7, 7, 7, 7, 0]);
                let n = t.len();
                let mut sa: Vec<_> = (0..n).collect();
                sa.sort_by_cached_key(|&i| [&t[i..], &t[..i]].concat());
                let l: Vec<_> = sa.iter().map(|&i| t[(i + n - 1) % n]).collect();
                for div in [1u64, 2, 3, 5, 10, 20, 10000] {
                    let mut chosen: Vec<_> = (0..n)
                        .map(|_| {
                            seed = seed
                                .wrapping_mul(2862933555777941757)
                                .wrapping_add(3037000493);
                            (seed >> 16) % div == 0
                        })
                        .collect();
                    chosen[0] = true;
                    check(&l, &chosen, &mut log);
                }
            }
        }
    }
    println!("including long chains {log:?}");
}
