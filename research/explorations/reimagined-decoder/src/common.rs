//! Shared census state: Open retained rows, first-return links, return words, wiring keys.
use std::path::Path;

const LIMIT: u32 = 16;

pub struct Block {
    pub id: usize,
    pub l: Vec<u8>,
    pub counts: [u32; 256],
    pub p: u32,
}

pub fn open_ids(tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(tsv).expect("block-costs.tsv");
    let mut v = vec![false; 431];
    let mut c = 0;
    for (i, line) in text.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" {
            v[cols[0].parse::<usize>().unwrap()] = true;
            c += 1;
        }
    }
    assert_eq!(c, 233);
    v
}

#[allow(dead_code)]
pub struct State {
    pub psi_m: Vec<u32>,
    pub key: Vec<u32>,
    pub word_off: Vec<u32>,
    pub word_bytes: Vec<u8>,
    pub s: u32,
}

pub fn build(b: &Block) -> State {
    let n = b.l.len();
    let mut base = [0u32; 256];
    let mut acc = 0;
    for c in 0..256 {
        base[c] = acc;
        acc += b.counts[c];
    }
    // psi[F row] = L position; lf[L position] = F row
    let mut psi = vec![0u32; n];
    let mut lf = vec![0u32; n];
    let mut cur = base;
    for (pos, &c) in b.l.iter().enumerate() {
        let f = cur[c as usize];
        cur[c as usize] += 1;
        psi[f as usize] = pos as u32;
        lf[pos] = f;
    }
    let mut kept = vec![false; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && b.l[j] == b.l[i] {
            j += 1;
        }
        if (j - i) as u32 <= LIMIT {
            kept[i..j].iter_mut().for_each(|x| *x = true);
        }
        i = j;
    }
    kept[b.p as usize] = true;
    let mut row_to_k = vec![u32::MAX; n];
    let mut full = Vec::new();
    for r in 0..n {
        if kept[r] {
            row_to_k[r] = full.len() as u32;
            full.push(r as u32);
        }
    }
    let m = full.len();
    let mut psi_m = vec![0u32; m];
    let mut key = vec![0u32; m];
    let mut word_off = vec![0u32; m + 1];
    let mut word_bytes = Vec::with_capacity(n);
    for k in 0..m {
        word_off[k] = word_bytes.len() as u32;
        let mut prev = full[k];
        let mut r = psi[prev as usize];
        word_bytes.push(b.l[r as usize]);
        while row_to_k[r as usize] == u32::MAX {
            prev = r;
            r = psi[r as usize];
            word_bytes.push(b.l[r as usize]);
        }
        psi_m[k] = row_to_k[r as usize];
        debug_assert_eq!(lf[r as usize], prev);
        key[k] = lf[r as usize];
    }
    word_off[m] = word_bytes.len() as u32;
    State {
        psi_m,
        key,
        word_off,
        word_bytes,
        s: row_to_k[b.p as usize],
    }
}

pub fn word<'a>(st: &'a State, k: usize) -> &'a [u8] {
    &st.word_bytes[st.word_off[k] as usize..st.word_off[k + 1] as usize]
}

pub fn load_open_blocks(corpus: &str) -> Vec<Block> {
    use mibz2::stream::{Event, Scanner, SliceSource};
    use mibz2::{mtf, Kernels};
    let is_open = open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let data = std::fs::read(corpus).expect("corpus");
    let kern = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let mut blocks = Vec::new();
    let mut id = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, kern).unwrap();
        if is_open[id] {
            blocks.push(Block {
                id,
                l: ll.clone(),
                counts,
                p: b.orig_ptr,
            });
        }
        id += 1;
        syms = b.syms;
    }
    assert_eq!(blocks.len(), 233);
    blocks
}

/// Every block of a (possibly truncated) stream with at least `n_min` rows, up to `max`
/// blocks: a distinct-block sample. A truncated tail ends the scan without error.
pub fn load_large_blocks(path: &str, n_min: usize, max: usize) -> Vec<Block> {
    use mibz2::stream::{Event, Scanner, SliceSource};
    use mibz2::{mtf, Kernels};
    let data = std::fs::read(path).expect("sample");
    let kern = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let mut blocks = Vec::new();
    let mut id = 0;
    while let Ok(Event::Block { symbols: b, .. }) = sc.next(std::mem::take(&mut syms)) {
        if mtf::mtf(&b, &mut ll, &mut counts, kern).is_ok() && ll.len() >= n_min {
            blocks.push(Block { id, l: ll.clone(), counts, p: b.orig_ptr });
        }
        id += 1;
        syms = b.syms;
        if blocks.len() >= max {
            break;
        }
    }
    blocks
}

/// The tour from s: retained rows in text order (one visit each on a single cycle).
pub fn tour(st: &State) -> Vec<u32> {
    let m = st.psi_m.len();
    let mut v = Vec::with_capacity(m);
    let mut k = st.s;
    for _ in 0..m {
        v.push(k);
        k = st.psi_m[k as usize];
    }
    assert_eq!(k, st.s, "single cycle over the retained rows");
    v
}
