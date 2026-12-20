//! The TSV selects the original price-map population and checks reconstructed
//! counts. No links, words, segment order, lengths or summaries are inputs.
use mibz2::{
    mtf,
    stream::{Event, Scanner, SliceSource},
    Kernels,
};
use std::collections::HashMap;

pub struct Column<'a> {
    pub id: usize,
    pub bytes: &'a [u8],
    pub lf: Vec<usize>,
    pub psi: Vec<usize>,
    pub primary: usize,
    pub expected: u32,
    pub census: HashMap<&'static str, usize>,
}

#[derive(Clone, Copy)]
pub struct Strip {
    pub start: usize,
    pub image: usize,
    pub width: usize,
}

impl Column<'_> {
    pub fn strips(&self, survey: bool) -> Vec<Strip> {
        let mut strips = Vec::new();
        let mut add = |start, width| {
            if width > 0 {
                strips.push(Strip {
                    start,
                    image: self.lf[start],
                    width,
                });
            }
        };
        let p = self.primary;
        let mut i = 0;
        while i < self.bytes.len() {
            let mut j = i + 1;
            while j < self.bytes.len() && self.bytes[i] == self.bytes[j] {
                j += 1;
            }
            if j - i > 16 {
                if (i..j).contains(&p) {
                    // A1 keeps the parent's classification, even for a short fragment.
                    if !survey || p - i > 16 {
                        add(i, p - i);
                    }
                    if !survey || j - p - 1 > 16 {
                        add(p + 1, j - p - 1);
                    }
                } else {
                    add(i, j - i);
                }
            }
            i = j;
        }
        strips
    }

    pub fn reference(&self, k: Kernels) -> Vec<u8> {
        let mut row = self.primary;
        let mut pre = Vec::with_capacity(self.bytes.len());
        for _ in 0..self.bytes.len() {
            row = self.psi[row];
            pre.push(self.bytes[row]);
        }
        assert_eq!(row, self.primary);
        let mut bytes = Vec::new();
        mibz2::rle::unrle(&pre, &mut bytes, k).unwrap();
        assert_eq!(mibz2::crc::crc32(&bytes, k), self.expected);
        assert_eq!(self.census["out_bytes"], bytes.len());
        bytes
    }
}

pub fn visit(mut f: impl FnMut(Column<'_>, Kernels)) {
    let input = std::fs::read(std::env::args().nth(1).expect("give wikidata.bz2")).unwrap();
    let mut tsv = include_str!("../../cost-map/results/block-costs.tsv").lines();
    let header = tsv.next().unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&input));
    let mut syms = Vec::new();
    let mut bytes = Vec::new();
    let mut counts = [0; 256];
    let mut open = 0;
    while let Event::Block {
        symbols: b, index, ..
    } = sc.next(std::mem::take(&mut syms)).unwrap()
    {
        let census: HashMap<_, usize> = header
            .split('\t')
            .zip(tsv.next().unwrap().split('\t'))
            .filter_map(|(x, y)| Some((x, y.parse().ok()?)))
            .collect();
        let id = index as usize;
        assert_eq!(census["block"], id);
        if census["is_open"] == 1 {
            open += 1;
            let n = mtf::mtf(&b, &mut bytes, &mut counts, k).unwrap();
            assert_eq!(n, census["n"]);
            let mut buckets = [0; 256];
            for i in 1..256 {
                buckets[i] = buckets[i - 1] + counts[i - 1] as usize;
            }
            let mut lf = vec![0; n];
            let mut psi = vec![0; n];
            for (row, &c) in bytes.iter().enumerate() {
                let pos = &mut buckets[c as usize];
                lf[row] = *pos;
                psi[*pos] = row;
                *pos += 1;
            }
            f(
                Column {
                    id,
                    bytes: &bytes,
                    lf,
                    psi,
                    primary: b.orig_ptr as usize,
                    expected: b.crc,
                    census,
                },
                k,
            );
        }
        syms = b.syms;
    }
    assert!(tsv.next().is_none());
    assert_eq!(open, 233);
}
