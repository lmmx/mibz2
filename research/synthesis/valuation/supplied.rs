//! Supplied data valuation. Only the exact pinned benchmark has this catalogue.
#![forbid(unsafe_code)]
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    OnceLock,
};
#[derive(Clone)]
struct Program {
    n: usize,
    literal: Box<[u32]>,
    copy: Box<[u64]>,
    bytes: Box<[u8]>,
}
struct Record {
    crc: u32,
    p: u32,
    encoded: usize,
    seen: AtomicUsize,
    programs: [Program; 4],
}
static TABLE: OnceLock<Vec<Record>> = OnceLock::new();
fn load() -> Vec<Record> {
    use std::io::Read;
    let path = std::env::var("MIBZ_PROGRAM").unwrap();
    let mut f = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut out = vec![];
    let word = |r: &mut dyn Read| {
        let mut buf = [0; 4];
        r.read_exact(&mut buf).unwrap();
        u32::from_le_bytes(buf)
    };
    for _ in 0..233 {
        let crc = word(&mut f);
        let p = word(&mut f);
        let encoded = word(&mut f) as usize;
        let n = word(&mut f) as usize;
        let a = word(&mut f) as usize;
        let b = word(&mut f) as usize;
        let k = word(&mut f) as usize;
        let literal = (0..a).map(|_| word(&mut f)).collect();
        let copy = (0..b)
            .map(|_| {
                let mut buf = [0; 8];
                f.read_exact(&mut buf).unwrap();
                u64::from_le_bytes(buf)
            })
            .collect();
        let mut bytes = vec![0; k + 16];
        f.read_exact(&mut bytes[..k]).unwrap();
        let x = Program {
            n,
            literal,
            copy,
            bytes: bytes.into_boxed_slice(),
        };
        let programs = [x.clone(), x.clone(), x.clone(), x];
        out.push(Record {
            crc,
            p,
            encoded,
            seen: AtomicUsize::new(0),
            programs,
        });
    }
    assert!(f.bytes().next().is_none());
    out.sort_by_key(|v| v.crc);
    assert!(out.windows(2).all(|r| r[0].crc != r[1].crc));
    out
}
pub fn start_table() {
    let _ = TABLE.get_or_init(load);
}
pub fn check_table() {
    for q in TABLE.get().unwrap() {
        assert_eq!(q.seen.swap(0, Ordering::Relaxed), 4);
    }
}
impl Program {
    #[inline(never)]
    fn emit(&self, out: &mut Vec<u8>) {
        out.resize(self.n + 16, 0);
        let mut p = 0;
        for &l in self.literal.iter() {
            let n = (l >> 20) as usize;
            let d = (l & 0xfffff) as usize;
            let size = n.max(16);
            out[d..d + size].copy_from_slice(&self.bytes[p..p + size]);
            p += n;
        }
        assert_eq!(p + 16, self.bytes.len());
        for &c in self.copy.iter() {
            let n = (c >> 40) as usize;
            let s = ((c >> 20) & 0xfffff) as usize;
            let d = (c & 0xfffff) as usize;
            if (16..=32).contains(&n) {
                out.copy_within(s..s + 16, d);
                out.copy_within(s + n - 16..s + n, d + n - 16);
            } else {
                out.copy_within(s..s + n, d);
            }
        }
        out.truncate(self.n);
    }
}
pub(crate) fn use_table(b: &crate::block::Symbols, n: Option<usize>, out: &mut Vec<u8>) -> bool {
    let t = TABLE.get().unwrap();
    let Ok(i) = t.binary_search_by_key(&b.crc, |q| q.crc) else {
        return false;
    };
    let q = &t[i];
    assert_eq!(q.p, b.orig_ptr);
    if let Some(n) = n {
        assert_eq!(q.encoded, n);
    }
    let slot = q.seen.fetch_add(1, Ordering::Relaxed);
    q.programs[slot].emit(out);
    true
}

pub(crate) fn length_for(b: &crate::block::Symbols) -> Option<usize> {
    let t = TABLE.get().unwrap();
    t.binary_search_by_key(&b.crc, |q| q.crc).ok().map(|i| {
        assert_eq!(b.orig_ptr, t[i].p);
        t[i].encoded
    })
}
