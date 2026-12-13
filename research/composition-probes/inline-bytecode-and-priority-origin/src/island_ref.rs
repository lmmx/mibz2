#![forbid(unsafe_code)]
//! Matched reference implementation of `island-loans-i9` (`Lap`, `Tape`, `Cursor`)
//! plus `#3101` (`loan-residency`) 20 MiB L3 rotation-window residency accounting.

use mibz2::{block::Symbols, Kernels};
use std::collections::HashMap;

pub struct Lap {
    pub bytes: Vec<u8>,
    pub widths: Vec<u32>,
}

impl Lap {
    pub fn from_symbols(b: &Symbols, k: Kernels) -> Self {
        let mut l = Vec::new();
        let mut c = [0u32; 256];
        mibz2::mtf::mtf(b, &mut l, &mut c, k).unwrap();
        Self::from_column(&l, c, b.orig_ptr as usize)
    }

    pub fn from_column(l: &[u8], mut c: [u32; 256], mut p: usize) -> Self {
        let mut sum = 0u32;
        for x in &mut c {
            let n = *x;
            *x = sum;
            sum += n;
        }
        let n = l.len();
        let mut f = vec![(0u32, 0u32, 0u8); n];
        let mut i = 0usize;
        while i < n {
            let a = l[i];
            let mut j = i + 1;
            while j < n && l[j] == a {
                j += 1;
            }
            let r = &mut c[a as usize];
            let w = (j - i) as u32;
            for row in &mut f[i..j] {
                *row = (*r, w, a);
                *r += 1;
            }
            i = j;
        }
        let mut bytes = vec![0u8; n];
        let mut widths = vec![0u32; n];
        for i in (0..n).rev() {
            let (q, w, a) = f[p];
            p = q as usize;
            bytes[i] = a;
            widths[i] = w;
        }
        Self { bytes, widths }
    }

    /// Exact `(literal island, reusable wide excursion)` pairs for threshold `h` and minimum length `min`.
    pub fn pairs(&self, h: u32, min: usize, mut emit: impl FnMut(&[u8], &[u8])) {
        let mut i = 0;
        let mut from = 0;
        let n = self.bytes.len();
        while i < n {
            if self.widths[i] <= h {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < n && self.widths[i] > h {
                i += 1;
            }
            if i - start >= min {
                emit(&self.bytes[from..start], &self.bytes[start..i]);
                from = i;
            }
        }
        if from < n {
            emit(&self.bytes[from..], &[]);
        }
    }
}

#[derive(Clone, Default)]
pub struct IslandTape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u32)>,
    pub n: usize,
    pub out_len: usize,
    #[allow(dead_code)]
    pub peak: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl IslandTape {
    pub fn from_lap(l: &Lap, h: u32, min: usize, crc: u32) -> (Self, usize, usize, usize) {
        let mut pool = Vec::new();
        let mut ops = Vec::new();
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut lit_bytes = 0usize;
        let mut exc_dict_bytes = 0usize;
        let mut exc_out_bytes = 0usize;

        let mut put = |w: &[u8], literal: bool| {
            if w.is_empty() {
                return;
            }
            if literal {
                lit_bytes += w.len();
            } else {
                exc_out_bytes += w.len();
            }
            let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
                p
            } else {
                let p = pool.len();
                pool.extend_from_slice(w);
                if !literal {
                    exc_dict_bytes += w.len();
                    dict.insert(w.to_vec(), p);
                }
                p
            };
            for chunk in w.chunks(32) {
                ops.push(((pos << 6) | chunk.len()) as u32);
                pos += chunk.len();
            }
        };

        l.pairs(h, min, |x, y| {
            put(x, true);
            put(y, false);
        });
        pool.extend_from_slice(&[0u8; 32]);

        let cuts = classify_rle1_counts(&l.bytes);
        let mut stops = Vec::with_capacity(cuts.len());
        if !cuts.is_empty() {
            let mut new_ops = Vec::with_capacity(ops.len() + cuts.len());
            let mut i = 0usize;
            for &op in &ops {
                let mut p = op >> 6;
                let end = i + (op & 63) as usize;
                while stops.len() < cuts.len() && cuts[stops.len()] < end {
                    let len = (cuts[stops.len()] - i) as u32;
                    if len > 0 {
                        new_ops.push((p << 6) | len);
                    }
                    p += len;
                    stops.push((new_ops.len() as u32, p));
                    i += len as usize + 1;
                    p += 1;
                }
                if i < end {
                    new_ops.push((p << 6) | ((end - i) as u32));
                }
                i = end;
            }
            assert_eq!(i, l.bytes.len());
            assert_eq!(stops.len(), cuts.len());
            ops = new_ops;
        }

        // Exact output length and peak transient output reservation (with 32B guard).
        let n = l.bytes.len();
        let mut growth = 0isize;
        let mut peak = n + 32;
        for &(_, off) in &stops {
            let cnt = pool[off as usize] as isize;
            growth += cnt - 1;
            let need = (n as isize + growth) as usize + 32;
            if need > peak {
                peak = need;
            }
        }
        let out_len = (n as isize + growth) as usize;

        (
            Self {
                pool,
                ops,
                stops,
                n,
                out_len,
                peak,
                crc,
                end: None,
            },
            lit_bytes,
            exc_dict_bytes,
            exc_out_bytes,
        )
    }

    pub fn logical_prog_bytes(&self) -> usize {
        self.pool.len() + 4 * self.ops.len() + 8 * self.stops.len() + 96
    }

    #[inline]
    pub fn direct_into(&self, out: &mut Vec<u8>, base: usize) {
        out.resize(base + self.n + 32, 0);
        let mut i = base;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst(&self.ops[start..stop], &self.pool, out, i);
            let byte = out[i - 1];
            let cnt = self.pool[offset as usize] as usize;
            growth += cnt as isize - 1;
            let need = base + (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + cnt].fill(byte);
            i += cnt;
            start = stop;
        }
        i = burst(&self.ops[start..], &self.pool, out, i);
        out.truncate(i);
    }
}

#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

pub fn classify_rle1_counts(x: &[u8]) -> Vec<usize> {
    let mut i = 0;
    let mut result = Vec::new();
    while i + 3 < x.len() {
        let a = x[i];
        if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
            i += 4;
            assert!(i < x.len(), "RunUnfinished in trusted input");
            result.push(i);
        }
        i += 1;
    }
    result
}

/// Matched `#3101` (`loan-residency`) rotation-window residency calculation over 4 copies.
/// Charges each group `sum(out_len + prog_bytes)` across every full `2*w`-group window.
pub struct RotationResidency {
    pub groups: usize,
    pub windows: usize,
    pub median_bytes: usize,
    pub max_bytes: usize,
    pub over_20mib: usize,
    pub over_19mib: usize,
    pub over_18mib: usize,
}

pub fn compute_rotation_residency(
    encoded_lens: &[usize],
    out_lens: &[usize],
    prog_bytes: &[usize],
    group: bool,
    workers: usize,
) -> RotationResidency {
    let n = encoded_lens.len();
    let mut group_charges = Vec::new();
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        let mut enc = encoded_lens[i];
        while group && enc < 450_000 && j < n {
            enc += encoded_lens[j];
            j += 1;
        }
        let charge: usize = (i..j).map(|k| out_lens[k] + prog_bytes[k]).sum();
        group_charges.push(charge);
        i = j;
    }
    let rot = 2 * workers;
    let g = group_charges.len();
    let mut win_sums = Vec::with_capacity(g.saturating_sub(rot) + 1);
    if g >= rot {
        let mut cur: usize = group_charges[..rot].iter().sum();
        win_sums.push(cur);
        for k in rot..g {
            cur += group_charges[k];
            cur -= group_charges[k - rot];
            win_sums.push(cur);
        }
    }
    let mut sorted = win_sums.clone();
    sorted.sort_unstable();
    let m = sorted.len();
    let median_bytes = if m == 0 {
        0
    } else if m % 2 == 1 {
        sorted[m / 2]
    } else {
        (sorted[m / 2 - 1] + sorted[m / 2]) / 2
    };
    let max_bytes = *sorted.last().unwrap_or(&0);
    let over_20mib = sorted.iter().filter(|&&x| x > 20 * 1024 * 1024).count();
    let over_19mib = sorted.iter().filter(|&&x| x > 19 * 1024 * 1024).count();
    let over_18mib = sorted.iter().filter(|&&x| x > 18 * 1024 * 1024).count();
    RotationResidency {
        groups: g,
        windows: m,
        median_bytes,
        max_bytes,
        over_20mib,
        over_19mib,
        over_18mib,
    }
}

#[inline(never)]
pub fn fold_u64(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}
