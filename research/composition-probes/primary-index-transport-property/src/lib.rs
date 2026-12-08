//! Primary-index transport as a production property (derived-BWT campaign lead 8).
//!
//! A derived path decodes a bzip2 block from a derived column at a context `w` alone: word
//! codes in `W`-row order, the word dictionary, the transported primary `(π_W, δ_W)` and, when
//! `origPtr`'s cycle misses `W`, one self-return exception. [`DerivedWalk`] is the interface a
//! derived decoder implements; [`check_block`] holds any implementation to libbzip2's result
//! for a crafted stream. [`Reference`] is the plain implementation the gate was first run on.
//!
//! The producer ([`derive`]) works from the column `L` alone and is not under test, but it
//! asserts Theorem 1 (derived stable LF equals first return of LF) on every block it builds.
#![forbid(unsafe_code)]

/// What a derived decoder is given: nothing else from the column
#[derive(Clone, Debug)]
pub struct DerivedBlock {
    /// the derived column: the code of each `W`-row's incoming return word, in row order
    pub codes: Vec<u32>,
    /// code -> return word, codes ordered by complete return word `r·w`
    pub dict: Vec<Vec<u8>>,
    /// the transported primary: the first `W`-row met walking LF back from `origPtr`
    pub pi: usize,
    /// bytes from that row's occurrence forward to `origPtr`
    pub delta: usize,
    /// `origPtr`'s cycle misses `W`: that cycle's bytes from `origPtr`
    pub exception: Option<Vec<u8>>,
    /// block length
    pub n: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkError {
    /// a field out of range or inconsistent (a derived decoder must refuse, never guess)
    Malformed,
}

/// A derived decoder: the `n` pre-RLE1 walk bytes bzip2's forward walk from `origPtr` emits
pub trait DerivedWalk {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError>;
}

/// The plain derived decoder: stable LF of the codes, forward from `pi`, spell, drop `delta`
pub struct Reference;

impl DerivedWalk for Reference {
    fn walk(&self, b: &DerivedBlock) -> Result<Vec<u8>, WalkError> {
        if let Some(x) = &b.exception {
            if x.is_empty() {
                return Err(WalkError::Malformed);
            }
            return Ok(x.iter().copied().cycle().take(b.n).collect());
        }
        let m = b.codes.len();
        let sigma = b.dict.len();
        if m == 0 || b.pi >= m || b.dict.iter().any(|w| w.is_empty()) {
            return Err(WalkError::Malformed);
        }
        let mut cnt = vec![0usize; sigma + 1];
        for &c in &b.codes {
            if c as usize >= sigma {
                return Err(WalkError::Malformed);
            }
            cnt[c as usize + 1] += 1;
        }
        for i in 0..sigma {
            cnt[i + 1] += cnt[i];
        }
        // forward derived step: fl[lf[k]] = k, lf[k] = C[codes[k]] + rank
        let mut next = cnt.clone();
        let mut fl = vec![0usize; m];
        for (k, &c) in b.codes.iter().enumerate() {
            fl[next[c as usize]] = k;
            next[c as usize] += 1;
        }
        // the derived F letter of row k: the code whose bucket holds k
        let mut first = vec![0u32; m];
        for c in 0..sigma {
            for r in cnt[c]..cnt[c + 1] {
                first[r] = c as u32;
            }
        }
        let need = b.delta + b.n;
        let mut out = Vec::with_capacity(need + 64);
        let mut k = b.pi;
        if b.delta >= b.dict[first[k] as usize].len() {
            return Err(WalkError::Malformed);
        }
        while out.len() < need {
            out.extend_from_slice(&b.dict[first[k] as usize]);
            k = fl[k];
        }
        Ok(out[b.delta..need].to_vec())
    }
}

/// The transport case, as the routing registration names them
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Case {
    Inside,
    OutsideMeeting,
    OutsideDisjoint,
}

/// A column's stable LF and the bytes each row begins with
pub struct Column<'a> {
    pub l: &'a [u8],
    pub lf: Vec<usize>,
    pub fl: Vec<usize>,
    pub first: Vec<u8>,
    pub c: [usize; 257],
}

impl<'a> Column<'a> {
    pub fn new(l: &'a [u8]) -> Self {
        let n = l.len();
        let mut c = [0usize; 257];
        for &x in l {
            c[x as usize + 1] += 1;
        }
        for i in 0..256 {
            c[i + 1] += c[i];
        }
        let mut next = c;
        let mut lf = vec![0usize; n];
        let mut fl = vec![0usize; n];
        for (i, &x) in l.iter().enumerate() {
            lf[i] = next[x as usize];
            fl[next[x as usize]] = i;
            next[x as usize] += 1;
        }
        let mut first = vec![0u8; n];
        for x in 0..256 {
            for r in c[x]..c[x + 1] {
                first[r] = x as u8;
            }
        }
        Column { l, lf, fl, first, c }
    }

    /// rows whose infinite word begins with `w`, by backward search (empty: none)
    pub fn interval(&self, w: &[u8]) -> (usize, usize) {
        let Some(&last) = w.last() else {
            return (0, self.l.len());
        };
        let (mut lo, mut hi) = (self.c[last as usize], self.c[last as usize + 1]);
        for &x in w[..w.len() - 1].iter().rev() {
            if lo >= hi {
                return (0, 0);
            }
            let rank = |p: usize| self.l[..p].iter().filter(|&&y| y == x).count();
            lo = self.c[x as usize] + rank(lo);
            hi = self.c[x as usize] + rank(hi);
        }
        (lo, hi)
    }

    /// the first `k` bytes of row `r`'s infinite word
    pub fn spell(&self, mut r: usize, k: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(k);
        for _ in 0..k {
            v.push(self.first[r]);
            r = self.fl[r];
        }
        v
    }
}

/// The producer's report on one (column, origPtr, context)
pub struct Derived {
    pub block: DerivedBlock,
    pub case: Case,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeriveError {
    /// `origPtr` names no row
    OrigPtrRange,
    /// the context does not occur
    EmptyContext,
}

/// Build the derived block at `w` from the column alone, asserting Theorem 1 on the way.
/// Panics (a scoped theorem failure) if the derived stable LF is not first return of LF.
pub fn derive(col: &Column, orig_ptr: usize, w: &[u8]) -> Result<Derived, DeriveError> {
    let n = col.l.len();
    if orig_ptr >= n {
        return Err(DeriveError::OrigPtrRange);
    }
    let (lo, hi) = col.interval(w);
    if lo >= hi {
        return Err(DeriveError::EmptyContext);
    }
    // brute-force check of the interval
    for r in 0..n {
        let inside = (lo..hi).contains(&r);
        assert_eq!(col.spell(r, w.len()) == w, inside, "interval of {w:?} wrong at row {r}");
    }
    let m = hi - lo;
    // incoming return word of each W-row, and its previous W-row (first return of LF)
    let mut incoming: Vec<Vec<u8>> = Vec::with_capacity(m);
    let mut prev = Vec::with_capacity(m);
    for j in lo..hi {
        let mut word = Vec::new();
        let mut r = j;
        loop {
            word.push(col.l[r]);
            r = col.lf[r];
            if (lo..hi).contains(&r) {
                break;
            }
        }
        word.reverse();
        incoming.push(word);
        prev.push(r - lo);
    }
    // dictionary ordered by complete return word r·w (a prefix code)
    let mut dict: Vec<Vec<u8>> = incoming.clone();
    dict.sort_by(|a, b| {
        let mut x = a.clone();
        x.extend_from_slice(w);
        let mut y = b.clone();
        y.extend_from_slice(w);
        x.cmp(&y)
    });
    dict.dedup();
    let codes: Vec<u32> = incoming
        .iter()
        .map(|x| dict.binary_search_by(|d| {
            let mut p = d.clone();
            p.extend_from_slice(w);
            let mut q = x.clone();
            q.extend_from_slice(w);
            p.cmp(&q)
        })
        .unwrap() as u32)
        .collect();
    // Theorem 1: the stable LF of the codes is first return of LF
    let sigma = dict.len();
    let mut cnt = vec![0usize; sigma + 1];
    for &c in &codes {
        cnt[c as usize + 1] += 1;
    }
    for i in 0..sigma {
        cnt[i + 1] += cnt[i];
    }
    let mut next = cnt.clone();
    for (k, &c) in codes.iter().enumerate() {
        let lf_d = next[c as usize];
        next[c as usize] += 1;
        assert_eq!(
            lf_d, prev[k],
            "Theorem 1 fails: column {:?} context {w:?} derived row {k}",
            col.l
        );
    }
    // transport origPtr
    let r0 = orig_ptr;
    let mut r = r0;
    let mut delta = 0usize;
    let mut disjoint = false;
    while !(lo..hi).contains(&r) {
        r = col.lf[r];
        delta += 1;
        if r == r0 {
            disjoint = true;
            break;
        }
    }
    let (case, pi, delta, exception) = if disjoint {
        // r0's own cycle, forward from r0
        let mut x = Vec::new();
        let mut s = r0;
        loop {
            x.push(col.first[s]);
            s = col.fl[s];
            if s == r0 {
                break;
            }
        }
        (Case::OutsideDisjoint, 0, 0, Some(x))
    } else if delta == 0 {
        (Case::Inside, r - lo, 0, None)
    } else {
        (Case::OutsideMeeting, r - lo, delta, None)
    };
    Ok(Derived {
        block: DerivedBlock { codes, dict, pi, delta, exception, n },
        case,
    })
}

/// bzip2's forward walk written plainly: the `n` pre-RLE1 bytes (None: origPtr out of range)
pub fn plain_walk(l: &[u8], orig_ptr: usize) -> Option<Vec<u8>> {
    if orig_ptr >= l.len() {
        return None;
    }
    let col = Column::new(l);
    Some(col.spell(orig_ptr, l.len()))
}

/// libbzip2's inverse RLE1 (None: the block ends inside a run, which libbzip2 refuses)
pub fn unrle1(walked: &[u8]) -> Option<Vec<u8>> {
    let n = walked.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = walked[i];
        if i + 3 < n && walked[i + 1] == c && walked[i + 2] == c && walked[i + 3] == c {
            let extra = *walked.get(i + 4)? as usize;
            out.extend(std::iter::repeat(c).take(4 + extra));
            i += 5;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Some(out)
}

/// bzip2's RLE1 (the encoder's first stage)
pub fn rle1(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let c = data[i];
        let mut j = i;
        while j < data.len() && data[j] == c && j - i < 255 {
            j += 1;
        }
        let run = j - i;
        if run >= 4 {
            out.extend_from_slice(&[c; 4]);
            out.push((run - 4) as u8);
        } else {
            out.extend(std::iter::repeat(c).take(run));
        }
        i = j;
    }
    out
}

/// bzip2's CRC-32 (MSB-first, polynomial 0x04c11db7), written independently of the crate
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 { crc << 1 ^ 0x04c1_1db7 } else { crc << 1 };
        }
    }
    !crc
}

/// The derived side of a block: walk, inverse RLE1, CRC (Err: refused)
pub fn derived_block_output<D: DerivedWalk>(
    d: &D,
    b: &DerivedBlock,
    crc: u32,
) -> Result<Vec<u8>, &'static str> {
    let walked = d.walk(b).map_err(|_| "malformed")?;
    if walked.len() != b.n {
        return Err("length");
    }
    let out = unrle1(&walked).ok_or("ends inside run")?;
    if crc32(&out) != crc {
        return Err("crc");
    }
    Ok(out)
}

// ---- stream writing (copied from tests/common/mod.rs, not edited there) ----

#[derive(Default)]
pub struct BitWriter {
    pub out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitWriter {
    pub fn put(&mut self, v: u64, bits: u32) {
        for i in (0..bits).rev() {
            self.acc = self.acc << 1 | (v >> i & 1);
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    pub fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
        self.out
    }
}

/// A block to write: column, primary index and the CRC to claim
#[derive(Clone, Debug)]
pub struct Spec {
    pub ll: Vec<u8>,
    pub orig_ptr: u32,
    pub crc: u32,
}

impl Spec {
    /// the block with its true CRC (that of the empty output when libbzip2 would refuse)
    pub fn of(ll: Vec<u8>, orig_ptr: u32) -> Spec {
        let crc = plain_walk(&ll, orig_ptr as usize)
            .and_then(|w| unrle1(&w))
            .map(|o| crc32(&o))
            .unwrap_or(0);
        Spec { ll, orig_ptr, crc }
    }
}

pub fn mtf_symbols(ll: &[u8], used: &[u8]) -> Vec<u16> {
    let mut list: Vec<u8> = used.to_vec();
    let mut syms = Vec::new();
    let mut run = 0u32;
    let flush = |run: &mut u32, syms: &mut Vec<u16>| {
        if *run > 0 {
            let mut z = *run - 1;
            loop {
                syms.push((z & 1) as u16);
                if z < 2 {
                    break;
                }
                z = (z - 2) / 2;
            }
            *run = 0;
        }
    };
    for &c in ll {
        let j = list.iter().position(|&x| x == c).unwrap();
        if j == 0 {
            run += 1;
            continue;
        }
        flush(&mut run, &mut syms);
        list.remove(j);
        list.insert(0, c);
        syms.push(j as u16 + 1);
    }
    flush(&mut run, &mut syms);
    syms.push(used.len() as u16 + 1);
    syms
}

/// A level-9 stream holding these blocks, its combined CRC from the blocks' claimed CRCs
pub fn craft(blocks: &[Spec]) -> Vec<u8> {
    let mut w = BitWriter::default();
    for &b in b"BZh9" {
        w.put(b as u64, 8);
    }
    let mut combined = 0u32;
    for b in blocks {
        combined = combined.rotate_left(1) ^ b.crc;
        write_block(&mut w, b);
    }
    w.put(0x1772_4538_5090, 48);
    w.put(combined as u64, 32);
    w.finish()
}

fn write_block(w: &mut BitWriter, b: &Spec) {
    let mut seen = [false; 256];
    for &c in &b.ll {
        seen[c as usize] = true;
    }
    let used: Vec<u8> = (0..=255u8).filter(|&c| seen[c as usize]).collect();
    let syms = mtf_symbols(&b.ll, &used);
    let alpha = used.len() + 2;
    let len = (usize::BITS - (alpha - 1).leading_zeros()).max(1);
    w.put(0x3141_5926_5359, 48);
    w.put(b.crc as u64, 32);
    w.put(0, 1);
    w.put(b.orig_ptr as u64, 24);
    let mut in16 = 0u64;
    for &c in &used {
        in16 |= 0x8000 >> (c / 16);
    }
    w.put(in16, 16);
    for i in 0..16 {
        if in16 & (0x8000 >> i) != 0 {
            let mut word = 0u64;
            for &c in &used {
                if (c / 16) as u64 == i {
                    word |= 0x8000 >> (c % 16);
                }
            }
            w.put(word, 16);
        }
    }
    let n_sel = syms.len().div_ceil(50).max(1);
    w.put(2, 3);
    w.put(n_sel as u64, 15);
    for _ in 0..n_sel {
        w.put(0, 1);
    }
    for _ in 0..2 {
        w.put(len as u64, 5);
        for _ in 0..alpha {
            w.put(0, 1);
        }
    }
    for &s in &syms {
        w.put(s as u64, len);
    }
}

/// libbzip2 1.0.8 on one stream
pub fn oracle(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(data.len() * 8 + 1024);
    let mut d = bzip2::Decompress::new(false);
    loop {
        if out.capacity() - out.len() < 1 << 16 {
            out.reserve(1 << 20);
        }
        let before = (d.total_in(), d.total_out());
        match d.decompress_vec(&data[d.total_in() as usize..], &mut out) {
            Ok(bzip2::Status::StreamEnd) => return Ok(out),
            Ok(_) => {
                if (d.total_in(), d.total_out()) == before {
                    return Err("truncated".into());
                }
            }
            Err(e) => return Err(format!("{e}")),
        }
    }
}

/// The real encoder's stream for one-block input
pub fn compress(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(9));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// The first block's origPtr in a level-n stream (bits 113..137)
pub fn first_orig_ptr(stream: &[u8]) -> u32 {
    let bit = |i: usize| (stream[i / 8] >> (7 - i % 8)) & 1;
    (113..137).fold(0u32, |a, i| a << 1 | bit(i) as u32)
}

/// The column of sorted cyclic rotations (prefix doubling), and each row's rotation start
pub fn sorted_rotations(block: &[u8]) -> (Vec<u8>, Vec<usize>) {
    let n = block.len();
    let mut rank: Vec<u64> = block.iter().map(|&b| b as u64).collect();
    let mut sa: Vec<usize> = (0..n).collect();
    let mut k = 1usize;
    loop {
        let key = |i: usize| (rank[i], rank[(i + k) % n]);
        sa.sort_by_key(|&i| key(i));
        let mut nr = vec![0u64; n];
        for j in 1..n {
            nr[sa[j]] = nr[sa[j - 1]] + (key(sa[j]) != key(sa[j - 1])) as u64;
        }
        let distinct = nr[sa[n - 1]] + 1;
        rank = nr;
        if distinct as usize == n || k >= n {
            break;
        }
        k *= 2;
    }
    let col = sa.iter().map(|&i| block[(i + n - 1) % n]).collect();
    (col, sa)
}

/// Compare one block: libbzip2 on the crafted stream against `d` at every given context.
/// Returns the derived cases met, or the first disagreement.
pub fn check_block<D: DerivedWalk>(
    d: &D,
    spec: &Spec,
    contexts: &[Vec<u8>],
) -> Result<(Result<Vec<u8>, String>, Vec<Case>), String> {
    let stream = craft(std::slice::from_ref(spec));
    let want = oracle(&stream);
    let col = Column::new(&spec.ll);
    let mut cases = Vec::new();
    for w in contexts {
        let got: Result<Vec<u8>, &str> = match derive(&col, spec.orig_ptr as usize, w) {
            Err(DeriveError::OrigPtrRange) => Err("origPtr"),
            Err(DeriveError::EmptyContext) => continue,
            Ok(dv) => {
                cases.push(dv.case);
                derived_block_output(d, &dv.block, spec.crc)
            }
        };
        match (&want, &got) {
            (Ok(a), Ok(b)) if a == b => {}
            (Err(_), Err(_)) => {}
            _ => {
                return Err(format!(
                    "MISMATCH column {:?} origPtr {} crc {:08x} context {:?}: libbzip2 {:?} derived {:?}",
                    String::from_utf8_lossy(&spec.ll),
                    spec.orig_ptr,
                    spec.crc,
                    String::from_utf8_lossy(w),
                    want.as_ref().map(|v| v.len()),
                    got.as_ref().map(|v| v.len())
                ))
            }
        }
    }
    Ok((want, cases))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_columns_all_primaries_and_contexts() {
        for n in 1..=6usize {
            for x in 0..2usize.pow(n as u32) {
                let l: Vec<u8> = (0..n).map(|i| b'a' + ((x >> i) & 1) as u8).collect();
                let ctx: Vec<Vec<u8>> = vec![b"a".to_vec(), b"b".to_vec(), b"ab".to_vec(), b"ba".to_vec(), b"aba".to_vec()];
                for p in 0..=n {
                    check_block(&Reference, &Spec::of(l.clone(), p as u32), &ctx).unwrap();
                }
            }
        }
    }

    #[test]
    fn known_witnesses() {
        // periodic block (abab) and a two-cycle column (ab|cd style)
        for (block, w) in [(&b"abab"[..], &b"b"[..]), (b"abcd", b"c"), (b"aabbcc", b"b")] {
            let (l, sa) = sorted_rotations(block);
            let p = sa.iter().position(|&i| i == 0).unwrap();
            check_block(&Reference, &Spec::of(l, p as u32), &[w.to_vec()]).unwrap();
        }
    }
}
