//! Exact original-coordinate navigation over explicit permutations.
use std::mem::size_of;

const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family {
    Array,
    Packed,
    Blocks,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    TooLong,
    InvalidPermutation,
    UnsupportedStructure,
}

/// A certificate borrowing immutable input. Validation is common to all builders.
pub struct Validated<'a>(&'a [u32]);
impl<'a> Validated<'a> {
    pub fn new(rows: &'a [u32]) -> Result<Self, Error> {
        u32::try_from(rows.len()).map_err(|_| Error::TooLong)?;
        let mut seen = vec![0u64; rows.len().div_ceil(64)];
        for &y in rows {
            let i = y as usize;
            if i >= rows.len() {
                return Err(Error::InvalidPermutation);
            }
            let mask = 1 << (i % 64);
            if seen[i / 64] & mask != 0 {
                return Err(Error::InvalidPermutation);
            }
            seen[i / 64] |= mask;
        }
        Ok(Self(rows))
    }
    pub fn validation_scratch_bytes(&self) -> usize {
        self.0.len().div_ceil(64) * 8
    }

    fn block_shape(rows: &[u32]) -> bool {
        rows.len() == BLOCK
            && rows[0].is_multiple_of(BLOCK as u32)
            && rows
                .iter()
                .enumerate()
                .all(|(j, &v)| v == rows[0] + j as u32)
    }

    /// Exact second-stage certificate follows the bounded prefix probe in build().
    pub fn select(&self) -> Family {
        let n = self.0.len();
        if n.is_multiple_of(BLOCK)
            && Family::Blocks.payload_bytes(n)
                < Family::Array
                    .payload_bytes(n)
                    .min(Family::Packed.payload_bytes(n))
            && self.0.chunks(BLOCK).take(8).all(Self::block_shape)
        {
            Family::Blocks
        } else {
            Family::Array
        }
    }

    pub fn adaptive(&self) -> Map {
        self.build(self.select())
            .unwrap_or_else(|_| self.build(Family::Array).unwrap())
    }

    pub fn build(&self, family: Family) -> Result<Map, Error> {
        let rows = self.0;
        let n = rows.len();
        let store = match family {
            Family::Array => {
                let mut inverse = vec![0; n];
                for (x, &y) in rows.iter().enumerate() {
                    inverse[y as usize] = x as u32;
                }
                Store::Array(rows.to_vec(), inverse)
            }
            Family::Packed => {
                let bits = width(n);
                let words = words(n);
                let mut fwd = vec![0; words];
                let mut inv = vec![0; words];
                for (x, &y) in rows.iter().enumerate() {
                    packed_put(&mut fwd, x, bits, y);
                    packed_put(&mut inv, y as usize, bits, x as u32);
                }
                Store::Packed(fwd, inv, bits)
            }
            Family::Blocks => {
                if !n.is_multiple_of(BLOCK) || !rows.chunks(BLOCK).all(Self::block_shape) {
                    return Err(Error::UnsupportedStructure);
                }
                let mut fwd = vec![0; n / BLOCK];
                let mut inv = vec![0; n / BLOCK];
                for (b, rows) in rows.chunks(BLOCK).enumerate() {
                    let dest = rows[0] / BLOCK as u32;
                    fwd[b] = dest;
                    inv[dest as usize] = b as u32;
                }
                Store::Blocks(fwd, inv)
            }
        };
        Ok(Map { n, store })
    }
}

fn width(n: usize) -> usize {
    (usize::BITS - n.saturating_sub(1).leading_zeros()).max(1) as usize
}
fn words(n: usize) -> usize {
    (n as u64 * width(n) as u64).div_ceil(64) as usize
}

impl Family {
    pub fn payload_bytes(self, n: usize) -> u64 {
        match self {
            Self::Array => 8 * n as u64,
            Self::Packed => 16 * words(n) as u64,
            Self::Blocks => 8 * (n / BLOCK) as u64,
        }
    }
}

// Writes are disjoint and buffers zero-filled, so either half can be ORed.
fn packed_put(data: &mut [u64], i: usize, width: usize, value: u32) {
    let bit = i as u64 * width as u64;
    let (word, shift) = ((bit / 64) as usize, (bit % 64) as usize);
    data[word] |= (value as u64) << shift;
    if shift + width > 64 {
        data[word + 1] |= (value as u64) >> (64 - shift);
    }
}
fn packed_get(data: &[u64], i: usize, width: usize) -> u32 {
    let bit = i as u64 * width as u64;
    let (word, shift) = ((bit / 64) as usize, (bit % 64) as usize);
    let mut value = data[word] >> shift;
    if shift + width > 64 {
        value |= data[word + 1] << (64 - shift);
    }
    (value & ((1u64 << width) - 1)) as u32
}

enum Store {
    Array(Vec<u32>, Vec<u32>),
    Packed(Vec<u64>, Vec<u64>, usize),
    Blocks(Vec<u32>, Vec<u32>),
}

pub struct Map {
    n: usize,
    store: Store,
}
impl Map {
    pub fn family(&self) -> Family {
        match &self.store {
            Store::Array(..) => Family::Array,
            Store::Packed(..) => Family::Packed,
            Store::Blocks(..) => Family::Blocks,
        }
    }
    pub fn persistent_bytes(&self) -> usize {
        size_of::<Self>()
            + match &self.store {
                Store::Array(f, i) | Store::Blocks(f, i) => (f.capacity() + i.capacity()) * 4,
                Store::Packed(f, i, _) => (f.capacity() + i.capacity()) * 8,
            }
    }
    pub fn query(&self, row: usize, inverse: bool) -> Option<u32> {
        if row >= self.n {
            return None;
        }
        Some(match &self.store {
            Store::Array(f, i) => (if inverse { i } else { f })[row],
            Store::Packed(f, i, w) => packed_get(if inverse { i } else { f }, row, *w),
            Store::Blocks(f, i) => {
                (if inverse { i } else { f })[row / BLOCK] * BLOCK as u32 + (row % BLOCK) as u32
            }
        })
    }
}
