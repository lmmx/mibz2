#![forbid(unsafe_code)]

use crate::corpus::fold;
use mibz2::{block::Symbols, Kernels};
use std::collections::HashMap;
use std::time::Instant;

/// Reference dense BWT lap matching `island-loans-i9/lap.rs` exactly.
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
        let mut i = 0;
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

    /// Emit `(preceding literal island, reusable wide excursion)` pairs for threshold `(h, min)`.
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

/// Tape representation matching `island-loans-i9/tape.rs` plus structural metrics.
#[derive(Clone, Default)]
pub struct Tape {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
    pub literal_bytes: usize,
    pub distinct_wide_bytes: usize,
    pub pairs: usize,
}

#[derive(Clone, Copy, Debug)]
pub enum TapeKind {
    Raw,
    Returns { h: u32 },
    Islands { h: u32, min: usize },
}

impl Tape {
    pub fn build(l: &Lap, kind: TapeKind, crc: u32, end: Option<u32>) -> Self {
        let mut t = Self {
            n: l.bytes.len(),
            crc,
            end,
            ..Self::default()
        };
        if let TapeKind::Raw = kind {
            t.pool.extend_from_slice(&l.bytes);
            t.literal_bytes = l.bytes.len();
            return t;
        }
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut put = |w: &[u8], literal: bool| {
            if w.is_empty() {
                return;
            }
            let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
                p
            } else {
                let p = t.pool.len();
                t.pool.extend_from_slice(w);
                if literal {
                    t.literal_bytes += w.len();
                } else {
                    t.distinct_wide_bytes += w.len();
                    dict.insert(w.to_vec(), p);
                }
                p
            };
            for chunk in w.chunks(32) {
                t.ops.push(((pos << 6) | chunk.len()) as u32);
                pos += chunk.len();
            }
        };
        match kind {
            TapeKind::Raw => unreachable!(),
            TapeKind::Returns { h } => {
                let mut from = 0;
                for (i, &width) in l.widths.iter().enumerate() {
                    if width <= h {
                        t.pairs += 1;
                        put(&l.bytes[from..=i], false);
                        from = i + 1;
                    }
                }
                if from < l.bytes.len() {
                    t.pairs += 1;
                    put(&l.bytes[from..], false);
                }
            }
            TapeKind::Islands { h, min } => {
                l.pairs(h, min, |x, y| {
                    t.pairs += 1;
                    put(x, true);
                    put(y, false);
                });
            }
        }
        t.pool.extend_from_slice(&[0; 32]);
        t
    }

    pub fn supply(&self, buf: &mut Vec<u8>) {
        let n = self.n;
        buf.resize(n + 32, 0);
        if self.ops.is_empty() {
            buf[..n].copy_from_slice(&self.pool[..n]);
        } else {
            let mut x = 0;
            for &op in &self.ops {
                let p = (op >> 6) as usize;
                buf[x..x + 32].copy_from_slice(&self.pool[p..p + 32]);
                x += (op & 63) as usize;
            }
            debug_assert_eq!(x, n);
        }
        buf.truncate(n);
    }
}

/// Sparse RLE1 count cursor matching `island-loans-i9/cursor.rs` plus raw-pool sparse support.
#[derive(Clone, Default)]
pub struct Cursor {
    /// For command-based tapes: `(stop_before_op_idx, pool_offset_of_count_byte)`.
    /// For raw tapes (`ops.is_empty()`): `(raw_count_index, raw_count_index)`.
    pub stops: Vec<(u32, u32)>,
}

impl Cursor {
    pub fn classify(x: &[u8]) -> Vec<usize> {
        let mut i = 0;
        let mut result = Vec::new();
        while i + 3 < x.len() {
            let a = x[i];
            if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
                i += 4;
                assert!(i < x.len(), "unfinished RLE1 run at end of block");
                result.push(i);
            }
            i += 1;
        }
        result
    }

    pub fn attach(t: &mut Tape, cuts: &[usize]) -> Self {
        if t.ops.is_empty() {
            // Raw pre-RLE1 pool sparse cursor: direct slice copies between count indices.
            let stops = cuts.iter().map(|&c| (c as u32, c as u32)).collect();
            return Self { stops };
        }
        let mut stops = Vec::with_capacity(cuts.len());
        if !cuts.is_empty() {
            let mut new = Vec::with_capacity(t.ops.len() + cuts.len());
            let mut i = 0;
            for &op in &t.ops {
                let mut p = op >> 6;
                let end = i + (op & 63) as usize;
                while stops.len() < cuts.len() && cuts[stops.len()] < end {
                    let len = (cuts[stops.len()] - i) as u32;
                    if len > 0 {
                        new.push((p << 6) | len);
                    }
                    p += len;
                    stops.push((new.len() as u32, p));
                    i += len as usize + 1;
                    p += 1;
                }
                if i < end {
                    new.push((p << 6) | ((end - i) as u32));
                }
                i = end;
            }
            assert_eq!(i, t.n);
            assert_eq!(stops.len(), cuts.len());
            t.ops = new;
        }
        Self { stops }
    }

    pub fn direct(&self, t: &Tape, out: &mut Vec<u8>) {
        if t.ops.is_empty() {
            // Raw pre-RLE1 pool with sparse count interruptions (B_sparse).
            out.clear();
            out.reserve(t.n + 256);
            let mut prev = 0usize;
            for &(cut, _) in &self.stops {
                let cut = cut as usize;
                out.extend_from_slice(&t.pool[prev..cut]);
                let byte = t.pool[cut - 1];
                let count = t.pool[cut] as usize;
                out.resize(out.len() + count, byte);
                prev = cut + 1;
            }
            out.extend_from_slice(&t.pool[prev..t.n]);
            return;
        }
        out.resize(t.n + 32, 0);
        let mut i = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst(&t.ops[start..stop], &t.pool, out, i);
            let byte = out[i - 1];
            let n = t.pool[offset as usize] as usize;
            growth += n as isize - 1;
            let need = (t.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + n].fill(byte);
            i += n;
            start = stop;
        }
        i = burst(&t.ops[start..], &t.pool, out, i);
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

pub struct SuppliedArm {
    pub name: String,
    pub tapes: Vec<Tape>,
    pub cursors: Vec<Cursor>,
    pub sparse: bool,
}

pub struct ArmStats {
    pub pairs: usize,
    pub ops: usize,
    pub pool_bytes: usize,
    pub literal_bytes: usize,
    pub distinct_wide_bytes: usize,
    pub stops: usize,
    pub logical_prog_bytes: usize,
}

impl SuppliedArm {
    pub fn build(
        name: &str,
        laps: &[(Lap, u32, Option<u32>, Vec<usize>)],
        kind: TapeKind,
        sparse: bool,
    ) -> Self {
        let mut tapes = Vec::with_capacity(laps.len());
        let mut cursors = Vec::with_capacity(laps.len());
        for (lap, crc, end, cuts) in laps {
            let mut t = Tape::build(lap, kind, *crc, *end);
            let c = if sparse {
                Cursor::attach(&mut t, cuts)
            } else {
                Cursor::default()
            };
            tapes.push(t);
            cursors.push(c);
        }
        Self {
            name: name.to_string(),
            tapes,
            cursors,
            sparse,
        }
    }

    pub fn stats(&self) -> ArmStats {
        let pairs = self.tapes.iter().map(|t| t.pairs).sum();
        let ops: usize = self.tapes.iter().map(|t| t.ops.len()).sum();
        let pool_bytes: usize = self.tapes.iter().map(|t| t.pool.len()).sum();
        let literal_bytes: usize = self.tapes.iter().map(|t| t.literal_bytes).sum();
        let distinct_wide_bytes: usize = self.tapes.iter().map(|t| t.distinct_wide_bytes).sum();
        let stops: usize = self.cursors.iter().map(|c| c.stops.len()).sum();
        let logical_prog_bytes = pool_bytes + 4 * ops + 8 * stops + 96 * self.tapes.len();
        ArmStats {
            pairs,
            ops,
            pool_bytes,
            literal_bytes,
            distinct_wide_bytes,
            stops,
            logical_prog_bytes,
        }
    }

    /// Evaluate all blocks sequentially (or across `copies` copies) with exact CRC + combined CRC + fold.
    pub fn eval(
        &self,
        copies: usize,
        k: Kernels,
        reference: Option<&[u8]>,
    ) -> (usize, u64, f64, f64, f64) {
        let mut out = Vec::with_capacity(1_000_000);
        let mut temp = Vec::with_capacity(1_000_000);
        let mut total_bytes = 0usize;
        let mut sum = 0u64;
        let mut combined = 0u32;
        let mut eval_ns = 0u128;
        let mut crc_ns = 0u128;
        let t0 = Instant::now();
        for _ in 0..copies {
            for (t, c) in self.tapes.iter().zip(&self.cursors) {
                let s0 = Instant::now();
                if self.sparse {
                    c.direct(t, &mut out);
                } else {
                    t.supply(&mut temp);
                    out.clear();
                    mibz2::rle::unrle(&temp, &mut out, k).unwrap();
                }
                eval_ns += s0.elapsed().as_nanos();

                let s1 = Instant::now();
                assert_eq!(mibz2::crc::crc32(&out, k), t.crc);
                combined = combined.rotate_left(1) ^ t.crc;
                if let Some(end_crc) = t.end {
                    assert_eq!(combined, end_crc);
                    combined = 0;
                }
                if let Some(raw) = reference {
                    let p = total_bytes % raw.len();
                    assert_eq!(&out[..], &raw[p..p + out.len()], "parity mismatch at {total_bytes}");
                }
                total_bytes += out.len();
                sum = fold(sum, std::hint::black_box(&out));
                crc_ns += s1.elapsed().as_nanos();
            }
        }
        assert_eq!(combined, 0);
        let total_ms = t0.elapsed().as_secs_f64() * 1e3;
        (total_bytes, sum, total_ms, eval_ns as f64 / 1e6, crc_ns as f64 / 1e6)
    }
}
