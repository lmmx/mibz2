//! Address diagnostic only. All permutations, names and start sites supplied off clock.
//! Safe in-bounds indexing even for arbitrary packed values. There is no decoder here.
#![forbid(unsafe_code)]
use std::{
    env, fs,
    hint::black_box,
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};

const CAP: usize = 1 << 20;
const NAMES: usize = 1 << 13;
const LANES: usize = 8;
const ORDERS: [[u8; 4]; 4] = [*b"FRMA", *b"RAFM", *b"AMRF", *b"MFAR"];
type Table = [u32; CAP];
type Directory = [u32; NAMES];
type State = [u32; LANES];

#[inline(never)]
fn sweep<const ORDINAL: bool>(
    tab: &Table,
    base: &Directory,
    mut state: State,
    tape: &mut [u16],
) -> State {
    for batch in tape.chunks_exact_mut(LANES) {
        for i in 0..LANES {
            let x = state[i];
            let name = x >> if ORDINAL { 19 } else { 20 };
            batch[i] = name as u16;
            let address = if ORDINAL {
                (x & 0x7ffff) + base[name as usize]
            } else {
                x
            };
            state[i] = tab[(address & 0xfffff) as usize];
        }
    }
    state
}

#[derive(Clone, Copy)]
struct Record {
    b: u32,
    next: u32,
    name: u32,
    absolute: u32,
    ordinal: u32,
    previous: u32,
}
impl Record {
    fn slot(self, arm: u8) -> u32 {
        let direct = (self.name & 4095) << 20;
        match arm {
            b'F' => direct | self.previous,
            b'R' => direct | self.next,
            b'A' => direct | self.absolute,
            b'M' => (self.name << 19) | self.ordinal,
            _ => unreachable!(),
        }
    }
}

struct Reference {
    first: [usize; LANES],
    last: [usize; LANES],
    tags: Vec<u16>,
}
fn expected(r: &[Record], primary: usize, forward: bool) -> Reference {
    let m = r.len();
    let len = m / LANES;
    assert!(len > 0);
    let mut order = Vec::with_capacity(m);
    let mut p = primary;
    for j in 0..m {
        order.push(p);
        p = if forward { r[p].previous } else { r[p].next } as usize;
        assert_eq!(p == primary, j + 1 == m);
    }
    let first = std::array::from_fn(|i| order[i * len]);
    let last = std::array::from_fn(|i| order[((i + 1) * len) % m]);
    let mut tags = Vec::with_capacity(LANES * len);
    for j in 0..len {
        for i in 0..LANES {
            tags.push(r[order[i * len + j]].name as u16);
        }
    }
    Reference { first, last, tags }
}

struct Problem {
    id: usize,
    rows: Vec<Record>,
    base: Box<Directory>,
    f: Reference,
    r: Reference,
    low: Vec<u16>,
}

fn load(path: &Path) -> Problem {
    let bytes = fs::read(path).unwrap();
    assert_eq!(bytes.len() % 4, 0);
    let mut input = bytes
        .chunks_exact(4)
        .map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let mut next = || input.next().unwrap();
    let [id, m, primary, names] = std::array::from_fn(|_| next() as usize);
    assert!(names < NAMES && m < CAP && primary < m);
    let mut base = Box::new([0; NAMES]);
    for x in &mut base[..names] {
        *x = next();
        assert!((*x as usize) < CAP)
    }
    let mut rows = Vec::with_capacity(m);
    let mut seen = vec![false; CAP];
    for _ in 0..m {
        let a = Record {
            b: next(),
            next: next(),
            name: next(),
            absolute: next(),
            ordinal: next(),
            previous: u32::MAX,
        };
        assert!(a.name < names as u32 && a.ordinal < 1 << 19 && a.next < m as u32);
        assert!(!std::mem::replace(&mut seen[a.b as usize], true));
        assert_eq!(a.absolute, base[a.name as usize] + a.ordinal);
        rows.push(a);
    }
    assert_eq!(input.next(), None);
    for i in 0..m {
        let j = rows[i].next as usize;
        assert_eq!(rows[j].b, rows[i].absolute);
        assert_eq!(rows[j].previous, u32::MAX);
        rows[j].previous = i as u32;
    }
    let mut f = expected(&rows, primary, true);
    for x in &mut f.tags {
        *x &= 4095
    }
    let r = expected(&rows, primary, false);
    let low = r.tags.iter().map(|x| x & 4095).collect();
    Problem {
        id,
        rows,
        base,
        f,
        r,
        low,
    }
}

impl Problem {
    fn one(&self, arm: u8, tab: &mut Table, out: &mut [u16]) -> (u128, u64) {
        let sparse = matches!(arm, b'M' | b'A');
        let rows = &self.rows;
        let addr = |i: usize| if sparse { rows[i].b as usize } else { i };
        let path = if arm == b'F' { &self.f } else { &self.r };
        let tape = &mut out[..path.tags.len()];
        let expected = match arm {
            b'F' => &self.f.tags,
            b'M' => &self.r.tags,
            _ => &self.low,
        };
        for (i, x) in rows.iter().enumerate() {
            tab[addr(i)] = x.slot(arm)
        }
        let mut warm = 0u64;
        for i in 0..rows.len() {
            warm += u64::from(tab[addr(i)])
        }
        black_box(warm);
        tape.fill(u16::MAX);
        let first = path.first.map(|i| tab[addr(i)]);
        let base = black_box(&*self.base);
        let tab = black_box(&*tab);
        let first = black_box(first);
        let tape = black_box(tape);
        let start = Instant::now();
        let result = if arm == b'M' {
            sweep::<true>(tab, base, first, tape)
        } else {
            sweep::<false>(tab, base, first, tape)
        };
        let result = black_box(result);
        let time = start.elapsed().as_nanos();
        assert_eq!(result, path.last.map(|i| rows[i].slot(arm)));
        assert!(tape == expected.as_slice());
        (time, warm)
    }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    assert_eq!(args.len(), 4);
    let mut paths: Vec<_> = fs::read_dir(&args[1])
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect();
    paths.sort();
    let tasks: Vec<_> = paths.iter().map(|x| load(x)).collect();
    assert!(!tasks.is_empty());
    let mut tab: Box<Table> = vec![0; CAP].into_boxed_slice().try_into().unwrap();
    tab.fill(1);
    let mut out = vec![0; tasks.iter().map(|q| q.rows.len()).max().unwrap()];
    out.fill(1);
    let mut log = BufWriter::new(std::io::stdout().lock());
    writeln!(
        log,
        "corpus\tlayout\tround\tblock_index\tplace\tposition\tarm\tvisits\tns\tstamp"
    )
    .unwrap();
    for round in 0..=16 {
        for position in 0..tasks.len() {
            let k = if round % 2 == 1 {
                position
            } else {
                tasks.len() - 1 - position
            };
            let q = &tasks[k];
            for (j, arm) in ORDERS[(k + round) % 4].into_iter().enumerate() {
                let (ns, sum) = q.one(arm, &mut tab, &mut out);
                writeln!(
                    log,
                    "{}\t{}\t{round}\t{k}\t{}\t{j}\t{}\t{}\t{ns}\t{sum}",
                    args[2],
                    args[3],
                    q.id,
                    arm as char,
                    q.r.tags.len()
                )
                .unwrap();
            }
        }
        log.flush().unwrap();
        eprintln!("{} {} {round} {}", args[2], args[3], tasks.len());
    }
}
