// Research driver for trusted, valid streams. Dense construction is a reference.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    Kernels,
};

pub fn scan(data: &[u8], mut accept: impl FnMut(&Symbols), mut end: impl FnMut(u32)) {
    let mut pos = 0;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            match read_item(&mut br, level, syms).unwrap() {
                Item::Block(b) => {
                    accept(&b);
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(crc) => {
                    end(crc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
}
pub struct Lap {
    pub bytes: Vec<u8>,
    pub widths: Vec<u32>,
}
impl Lap {
    pub fn new(b: &Symbols) -> Self {
        let mut l = vec![];
        let mut c = [0; 256];
        mibz2::mtf::mtf(b, &mut l, &mut c, Kernels::detect()).unwrap();
        Self::column(&l, c, b.orig_ptr as usize)
    }
    pub fn column(l: &[u8], mut c: [u32; 256], mut p: usize) -> Self {
        let mut sum = 0;
        for x in &mut c {
            let n = *x;
            *x = sum;
            sum += n;
        }
        let n = l.len();
        let mut f = vec![(0, 0, 0u8); n];
        let mut i = 0;
        while i < n {
            let a = l[i];
            let mut j = i + 1;
            while j < n && l[j] == a {
                j += 1;
            }
            let r = &mut c[a as usize];
            for row in &mut f[i..j] {
                *row = (*r, (j - i) as u32, a);
                *r += 1;
            }
            i = j;
        }
        let mut bytes = vec![0; n];
        let mut widths = vec![0; n];
        for i in (0..n).rev() {
            let (q, w, a) = f[p];
            p = q as usize;
            bytes[i] = a;
            widths[i] = w;
        }
        Self { bytes, widths }
    }
    // A sequence of (preceding literal island, reusable excursion) pairs.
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
