#![forbid(unsafe_code)]

use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    Kernels,
};

/// Wrapping little-endian u64 fold matching `island-loans-i9/main.rs` exactly.
#[inline(never)]
pub fn fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

/// Incremental wrapping little-endian u64 fold across arbitrary slice boundaries.
/// Produces the exact same value as `fold(0, &concat(slices))` for any partition of slices.
#[derive(Default, Clone, Copy)]
pub struct StreamingFold {
    acc: u64,
    rem: [u8; 8],
    rem_len: usize,
}

impl StreamingFold {
    #[inline]
    pub fn update(&mut self, mut bytes: &[u8]) {
        if self.rem_len > 0 {
            let need = 8 - self.rem_len;
            if bytes.len() < need {
                self.rem[self.rem_len..self.rem_len + bytes.len()].copy_from_slice(bytes);
                self.rem_len += bytes.len();
                return;
            }
            self.rem[self.rem_len..8].copy_from_slice(&bytes[..need]);
            self.acc = self.acc.wrapping_add(u64::from_le_bytes(self.rem));
            self.rem_len = 0;
            bytes = &bytes[need..];
        }
        let mut chunks = bytes.chunks_exact(8);
        for w in &mut chunks {
            self.acc = self
                .acc
                .wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let tail = chunks.remainder();
        if !tail.is_empty() {
            self.rem[..tail.len()].copy_from_slice(tail);
            self.rem_len = tail.len();
        }
    }

    #[inline]
    pub fn finish(self) -> u64 {
        let mut a = self.acc;
        for &b in &self.rem[..self.rem_len] {
            a = a.wrapping_add(u64::from(b));
        }
        a
    }
}

/// A scanned block's Symbols plus stream-end metadata.
pub struct ScannedBlock {
    pub syms: Symbols,
    pub stream_end_crc: Option<u32>,
}

/// Scan a concatenated `.bz2` byte stream into its blocks and stream-end CRCs.
pub fn scan_stream(data: &[u8]) -> Vec<ScannedBlock> {
    let mut blocks = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            match read_item(&mut br, level, syms).unwrap() {
                Item::Block(b) => {
                    blocks.push(ScannedBlock {
                        syms: b,
                        stream_end_crc: None,
                    });
                    syms = Vec::new();
                }
                Item::End(crc) => {
                    if let Some(last) = blocks.last_mut() {
                        last.stream_end_crc = Some(crc);
                    }
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    blocks
}

/// Exact reference decode of a single block from `ll`, `counts`, `orig_ptr` using dense LF + unrle.
pub fn reference_decode_block(ll: &[u8], counts: &[u32; 256], orig_ptr: u32) -> (Vec<u8>, Vec<u8>) {
    let n = ll.len();
    let mut c = *counts;
    let mut sum = 0u32;
    for x in &mut c {
        let v = *x;
        *x = sum;
        sum += v;
    }
    let mut lf = vec![0u32; n];
    for (i, &b) in ll.iter().enumerate() {
        let dst = c[b as usize];
        lf[i] = dst;
        c[b as usize] = dst + 1;
    }
    let mut pre_rle = vec![0u8; n];
    let mut p = orig_ptr as usize;
    for i in (0..n).rev() {
        pre_rle[i] = ll[p];
        p = lf[p] as usize;
    }
    let mut out = Vec::with_capacity(n);
    mibz2::rle::unrle(&pre_rle, &mut out, Kernels::detect()).unwrap();
    (pre_rle, out)
}

/// Construct a genuine forward cyclic BWT `(ll, counts, orig_ptr)` from an arbitrary pre-RLE1 byte slice.
pub fn forward_bwt(text: &[u8]) -> (Vec<u8>, [u32; 256], u32) {
    let n = text.len();
    assert!(n > 0);
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = text[(a + k) % n];
            let cb = text[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut ll = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    let mut orig_ptr = 0u32;
    for (row, &start) in rots.iter().enumerate() {
        if start == 0 {
            orig_ptr = row as u32;
        }
        let b = text[(start + n - 1) % n];
        ll.push(b);
        counts[b as usize] += 1;
    }
    (ll, counts, orig_ptr)
}
