//! A reference derived path for one bzip2 block: the derived column at a context `w`, the
//! primary index transported to it as `(π_W, δ_W)`, and the block's bytes rebuilt from the
//! derived column alone (Theorem 4 of
//! docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md).
//!
//! It is written for clarity, not speed: it is what a fast derived path in `src/` must agree
//! with, and the property tests in `tests/` check it against libbzip2. Every internal claim
//! of the theorem that a fast path might rely on is checked here and reported as a
//! [`Violation`] rather than assumed.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

/// A column's stable LF, its inverse (bzip2's forward step) and its first column.
pub struct Column<'a> {
    pub l: &'a [u8],
    pub lf: Vec<u32>,
    pub psi: Vec<u32>,
    pub f: Vec<u8>,
}

impl<'a> Column<'a> {
    pub fn new(l: &'a [u8]) -> Self {
        let n = l.len();
        let mut cum = [0usize; 256];
        for &c in l {
            cum[c as usize] += 1;
        }
        let mut s = 0;
        for c in cum.iter_mut() {
            let k = *c;
            *c = s;
            s += k;
        }
        let mut lf = vec![0u32; n];
        let mut psi = vec![0u32; n];
        let mut f = vec![0u8; n];
        for (i, &c) in l.iter().enumerate() {
            let j = cum[c as usize];
            cum[c as usize] += 1;
            lf[i] = j as u32;
            psi[j] = i as u32;
            f[j] = c;
        }
        Column { l, lf, psi, f }
    }

    pub fn len(&self) -> usize {
        self.l.len()
    }

    pub fn is_empty(&self) -> bool {
        self.l.is_empty()
    }

    /// bzip2's forward walk of `n` steps from row `r0`: the RLE1-coded block (libbzip2's
    /// `tt` walk: the byte emitted at a row is its first-column byte)
    pub fn walk(&self, r0: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len());
        let mut r = r0;
        for _ in 0..self.len() {
            out.push(self.f[r]);
            r = self.psi[r] as usize;
        }
        out
    }

    /// Whether row `r`'s infinite forward word begins with `w`
    pub fn begins(&self, r: usize, w: &[u8]) -> bool {
        let mut r = r;
        for &c in w {
            if self.f[r] != c {
                return false;
            }
            r = self.psi[r] as usize;
        }
        true
    }

    /// The forward cycles, each as its rows from its smallest row
    pub fn cycles(&self) -> Vec<Vec<u32>> {
        let mut seen = vec![false; self.len()];
        let mut out = Vec::new();
        for s in 0..self.len() {
            if seen[s] {
                continue;
            }
            let mut c = Vec::new();
            let mut r = s;
            while !seen[r] {
                seen[r] = true;
                c.push(r as u32);
                r = self.psi[r] as usize;
            }
            out.push(c);
        }
        out
    }

    /// Whether the column is the BWT of some block: every cycle spells a copy of one necklace
    pub fn is_valid_bwt(&self) -> bool {
        let mut canon: Option<Vec<u8>> = None;
        for c in self.cycles() {
            let word: Vec<u8> = c.iter().map(|&r| self.f[r as usize]).collect();
            let m = min_rotation(&word);
            match &canon {
                None => canon = Some(m),
                Some(k) if *k == m => {}
                Some(_) => return false,
            }
        }
        true
    }
}

/// The least rotation of a word (Booth's algorithm, linear time)
pub fn min_rotation(w: &[u8]) -> Vec<u8> {
    let n = w.len();
    if n == 0 {
        return Vec::new();
    }
    let s: Vec<u8> = w.iter().chain(w).copied().collect();
    let mut f = vec![-1isize; 2 * n];
    let mut k = 0usize;
    for j in 1..2 * n {
        let sj = s[j];
        let mut i = f[j - k - 1];
        while i != -1 && sj != s[k + i as usize + 1] {
            if sj < s[k + i as usize + 1] {
                k = j - i as usize - 1;
            }
            i = f[i as usize];
        }
        if i == -1 && sj != s[k] {
            if sj < s[k] {
                k = j;
            }
            f[j - k] = -1;
        } else {
            f[j - k] = i + 1;
        }
    }
    s[k..k + n].to_vec()
}

/// Whether a sequence is primitive (not a proper power)
pub fn is_primitive<T: PartialEq>(s: &[T]) -> bool {
    let n = s.len();
    (1..n).all(|p| !n.is_multiple_of(p) || (0..n).any(|i| s[i] != s[(i + p) % n]))
}

/// The derived column at one context: what a derived decoder holds
pub struct Derived {
    pub w: Vec<u8>,
    /// the section's rows, ascending
    pub rows: Vec<u32>,
    /// the derived letters' words (return words), in letter order (by `r·w`)
    pub dict: Vec<Vec<u8>>,
    /// the derived last column: the letter of the word entering each section row
    pub l_d: Vec<u32>,
    /// first-return successor of each section row (section indices), from the original walk
    pub succ: Vec<u32>,
    /// the letter of the word leaving each section row
    pub out_letter: Vec<u32>,
}

/// A breach of the theorem's internal statements (E3)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    NotInterval,
    FirstColumnNotSorted { at: usize },
    DerivedLfMismatch { at: usize },
    DeltaTooLong { delta: usize, word: usize },
    NotPrimitive { cycle: usize },
    DictNotPrefixCode,
}

impl Derived {
    /// Builds the derived column at `w` from the original column (None: `w` never occurs)
    pub fn build(col: &Column, w: &[u8]) -> Result<Option<Derived>, Violation> {
        let n = col.len();
        let rows: Vec<u32> = (0..n)
            .filter(|&r| col.begins(r, w))
            .map(|r| r as u32)
            .collect();
        if rows.is_empty() {
            return Ok(None);
        }
        if rows.last().unwrap() - rows[0] + 1 != rows.len() as u32 {
            return Err(Violation::NotInterval);
        }
        let mut idx = vec![u32::MAX; n];
        for (k, &r) in rows.iter().enumerate() {
            idx[r as usize] = k as u32;
        }
        // each section row's outgoing return word and successor
        let mut words = Vec::with_capacity(rows.len());
        let mut succ = Vec::with_capacity(rows.len());
        for &r in &rows {
            let mut word = vec![col.f[r as usize]];
            let mut x = col.psi[r as usize] as usize;
            while idx[x] == u32::MAX {
                word.push(col.f[x]);
                x = col.psi[x] as usize;
            }
            words.push(word);
            succ.push(idx[x]);
        }
        // letters: distinct complete return words r·w, ranked as strings
        let mut keys: BTreeMap<Vec<u8>, u32> = BTreeMap::new();
        for word in &words {
            let mut k = word.clone();
            k.extend_from_slice(w);
            keys.insert(k, 0);
        }
        let mut dict = Vec::with_capacity(keys.len());
        for (i, (k, v)) in keys.iter_mut().enumerate() {
            *v = i as u32;
            dict.push(k[..k.len() - w.len()].to_vec());
        }
        // complete return words must form a prefix code
        let ks: Vec<&Vec<u8>> = keys.keys().collect();
        for p in ks.windows(2) {
            if p[1].starts_with(p[0]) {
                return Err(Violation::DictNotPrefixCode);
            }
        }
        let letter = |word: &Vec<u8>| {
            let mut k = word.clone();
            k.extend_from_slice(w);
            keys[&k]
        };
        let out_letter: Vec<u32> = words.iter().map(letter).collect();
        let mut l_d = vec![0u32; rows.len()];
        for (k, &s) in succ.iter().enumerate() {
            l_d[s as usize] = out_letter[k];
        }
        Ok(Some(Derived {
            w: w.to_vec(),
            rows,
            dict,
            l_d,
            succ,
            out_letter,
        }))
    }
}

/// The derived decoder's view: built from `l_d` and the dictionary alone
pub struct DerivedDecoder<'a> {
    pub dict: &'a [Vec<u8>],
    pub psi_d: Vec<u32>,
    pub f_d: Vec<u32>,
}

impl<'a> DerivedDecoder<'a> {
    pub fn new(l_d: &[u32], dict: &'a [Vec<u8>]) -> Self {
        let m = l_d.len();
        let mut cum = vec![0usize; dict.len() + 1];
        for &c in l_d {
            cum[c as usize] += 1;
        }
        let mut s = 0;
        for c in cum.iter_mut() {
            let k = *c;
            *c = s;
            s += k;
        }
        let mut psi_d = vec![0u32; m];
        let mut f_d = vec![0u32; m];
        for (i, &c) in l_d.iter().enumerate() {
            let j = cum[c as usize];
            cum[c as usize] += 1;
            psi_d[j] = i as u32;
            f_d[j] = c;
        }
        DerivedDecoder { dict, psi_d, f_d }
    }

    /// `n` bytes of the spelled forward derived walk from `pi`, after dropping `delta`
    pub fn spell(&self, pi: usize, delta: usize, n: usize) -> Vec<u8> {
        let mut buf = Vec::with_capacity(delta + n + 64);
        let mut j = pi;
        while buf.len() < delta + n {
            buf.extend_from_slice(&self.dict[self.f_d[j] as usize]);
            j = self.psi_d[j] as usize;
        }
        buf[delta..delta + n].to_vec()
    }
}

/// The three primary-row cases of the derived-column routing registration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Case {
    /// `origPtr` is a section row (`δ = 0`)
    Inside,
    /// `origPtr`'s cycle meets the section; one excursion split at `δ`
    OutsideMeeting,
    /// `origPtr`'s cycle misses the section (impossible in a valid block)
    OutsideDisjoint,
    /// the context occurs nowhere in the column
    Absent,
}

/// The transported primary: `(π_W, δ_W)` or the fallback
pub fn transport(col: &Column, d: Option<&Derived>, r0: usize) -> (Case, usize, usize) {
    let Some(d) = d else {
        return (Case::Absent, 0, 0);
    };
    let (lo, hi) = (d.rows[0] as usize, *d.rows.last().unwrap() as usize);
    let mut r = r0;
    let mut steps = 0usize;
    loop {
        if (lo..=hi).contains(&r) {
            let case = if steps == 0 {
                Case::Inside
            } else {
                Case::OutsideMeeting
            };
            return (case, r - lo, steps);
        }
        r = col.lf[r] as usize;
        steps += 1;
        if r == r0 {
            return (Case::OutsideDisjoint, 0, 0);
        }
    }
}

/// The whole derived path for one block at one context: the RLE1-coded bytes, from the
/// derived column (or the fallback cycle), with every internal statement checked
pub struct Rebuilt {
    pub case: Case,
    pub walked: Vec<u8>,
}

pub fn rebuild(col: &Column, w: &[u8], orig_ptr: usize) -> Result<Option<Rebuilt>, Violation> {
    let n = col.len();
    if orig_ptr >= n {
        return Ok(None);
    }
    let d = Derived::build(col, w)?;
    let (case, pi, delta) = transport(col, d.as_ref(), orig_ptr);
    let walked = match (&d, case) {
        (Some(d), Case::Inside | Case::OutsideMeeting) => {
            let dec = DerivedDecoder::new(&d.l_d, &d.dict);
            check(d, &dec)?;
            let word = d.dict[d.out_letter[pi] as usize].len();
            if delta >= word {
                return Err(Violation::DeltaTooLong { delta, word });
            }
            dec.spell(pi, delta, n)
        }
        _ => {
            // the fallback: r0's own necklace, repeated from r0
            col.walk(orig_ptr)
        }
    };
    Ok(Some(Rebuilt { case, walked }))
}

/// Theorem 1's statements as the derived decoder sees them
fn check(d: &Derived, dec: &DerivedDecoder) -> Result<(), Violation> {
    for k in 0..d.rows.len() {
        if dec.f_d[k] != d.out_letter[k] || (k > 0 && dec.f_d[k] < dec.f_d[k - 1]) {
            return Err(Violation::FirstColumnNotSorted { at: k });
        }
        if dec.psi_d[k] != d.succ[k] {
            return Err(Violation::DerivedLfMismatch { at: k });
        }
    }
    let mut seen = vec![false; d.rows.len()];
    let mut ci = 0;
    for s in 0..d.rows.len() {
        if seen[s] {
            continue;
        }
        let mut letters = Vec::new();
        let mut j = s;
        while !seen[j] {
            seen[j] = true;
            letters.push(dec.f_d[j]);
            j = dec.psi_d[j] as usize;
        }
        if !is_primitive(&letters) {
            return Err(Violation::NotPrimitive { cycle: ci });
        }
        ci += 1;
    }
    Ok(())
}

/// RLE1 as libbzip2 undoes it (None: a block ending inside a run, which libbzip2 refuses)
pub fn unrle1(walked: &[u8]) -> Option<Vec<u8>> {
    let n = walked.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = walked[i];
        if i + 3 < n && walked[i + 1] == c && walked[i + 2] == c && walked[i + 3] == c {
            let extra = *walked.get(i + 4)? as usize;
            out.extend(std::iter::repeat_n(c, 4 + extra));
            i += 5;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn booth_matches_plain() {
        let mut x = 0x1234_5678u64;
        for len in 0..40 {
            for _ in 0..50 {
                let w: Vec<u8> = (0..len)
                    .map(|_| {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        (x % 3) as u8
                    })
                    .collect();
                let plain = (0..len)
                    .map(|s| w[s..].iter().chain(&w[..s]).copied().collect::<Vec<u8>>())
                    .min()
                    .unwrap_or_default();
                assert_eq!(min_rotation(&w), plain, "{w:?}");
            }
        }
    }
}
