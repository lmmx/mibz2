//! Read both files from III. Nothing from the representation being tested
//! decides what a visit has to spell or where its edge has to go.
#![forbid(unsafe_code)]
use std::fs::File;
use std::io::{BufReader, Read};

pub const MASK: u32 = (1 << 19) - 1;
pub const PLAIN: u32 = (1 << 30) - 1;
pub const COUNT: usize = 431;
#[derive(Debug)]
pub struct FileTable {
    pub n: usize,
    pub count: usize,
    pub start: [u32; 2],
    pub storage: Vec<u32>,
    pub crc: u32,
}

fn load(r: &mut impl Read) -> u32 {
    let mut word = [0; 4];
    r.read_exact(&mut word).unwrap();
    u32::from_le_bytes(word)
}

fn read_one(f: &mut impl Read, block: u32) -> FileTable {
    assert_eq!(load(f), block);
    let n = load(f) as usize;
    let count = load(f) as usize;
    assert!(count > 0 && count <= n && n <= 3 * count && n <= 900000);
    assert!(count <= (1 << 19));
    let start = [load(f), load(f)];
    let lines = load(f) as usize;
    let crc = load(f);
    assert!(lines > 0 && lines <= count);
    let mut buf = vec![0u8; lines * 64];
    f.read_exact(&mut buf).unwrap();
    let storage = buf
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
        .collect();
    FileTable {
        n,
        count,
        start,
        storage,
        crc,
    }
}

impl FileTable {
    pub fn word(&self, id: u32) -> u32 {
        let p = id & PLAIN;
        let at = (p & !15) | (id >> 30);
        assert!(at < p);
        self.storage[at as usize]
    }
    pub fn body(&self, id: u32) -> u32 {
        self.storage[(id & PLAIN) as usize]
    }
}

pub struct Grant {
    pub spelling: Vec<u32>,
    pub edge: [Vec<u32>; 2],
    pub root: [u32; 2],
    pub names: Vec<u32>,
    pub raw: Vec<u8>,
    pub exact: [FileTable; 2],
}

fn unpack(t: [FileTable; 2]) -> Grant {
    let a = &t[0];
    let b = &t[1];
    assert_eq!(
        (a.n, a.count, a.crc, a.start, a.storage.len()),
        (b.n, b.count, b.crc, b.start, b.storage.len())
    );
    let mut raw = Vec::with_capacity(a.n);
    let mut cur = a.start[0];
    let mut seen = vec![u32::MAX; a.storage.len()];
    for _ in 0..a.count {
        let slot = (cur & PLAIN) as usize;
        assert_eq!(seen[slot], u32::MAX);
        seen[slot] = cur;
        let word = a.word(cur);
        let size = (word >> 24) as usize;
        assert!((1..=3).contains(&size));
        raw.extend_from_slice(&word.to_le_bytes()[..size]);
        assert_eq!(b.word(cur), word);
        assert_eq!(b.body(cur), a.body(a.body(cur)));
        cur = a.body(cur);
    }
    assert_eq!((raw.len(), cur), (a.n, a.start[0]));
    assert_eq!(a.body(a.start[0]), a.start[1]);
    // Each line is filled from the back in increasing F order.
    let mut names = Vec::with_capacity(a.count);
    let mut spelling = Vec::with_capacity(a.count);
    let mut inverse = vec![u32::MAX; seen.len()];
    for line in seen.chunks_exact(16) {
        let mut front = false;
        for &id in line.iter().rev() {
            if id == u32::MAX {
                front = true;
                continue;
            }
            assert!(!front);
            inverse[(id & PLAIN) as usize] = names.len() as u32;
            names.push(id);
            spelling.push(a.word(id));
        }
    }
    assert_eq!(names.len(), a.count);
    let rank = |z: u32| {
        let r = inverse[(z & PLAIN) as usize];
        assert_eq!(names[r as usize], z);
        r
    };
    let edge =
        std::array::from_fn(|power| names.iter().map(|&id| rank(t[power].body(id))).collect());
    let root = a.start.map(rank);
    Grant {
        spelling,
        edge,
        root,
        names,
        raw,
        exact: t,
    }
}

pub fn each(dir: &str, mut on: impl FnMut(usize, Grant)) {
    let file = |power| BufReader::new(File::open(format!("{dir}/rootline{power}.bin")).unwrap());
    let (mut a, mut b) = (file(1), file(2));
    let mut visits = 0;
    for i in 0..COUNT {
        let pair = [read_one(&mut a, i as u32), read_one(&mut b, i as u32)];
        visits += pair[0].count;
        on(i, unpack(pair));
    }
    assert_eq!(a.read(&mut [0]).unwrap(), 0);
    assert_eq!(b.read(&mut [0]).unwrap(), 0);
    assert_eq!(visits, 71_819_967);
}
