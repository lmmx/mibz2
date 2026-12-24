//! Run inputs from the shipped front end. Validation data is a separate oracle.
use mibz2::{
    bwt::{InverseBwt, Plain},
    crc, mtf, rle, runs,
    stream::{Event, Scanner, SliceSource},
    Kernels,
};
use std::io::{BufReader, Read};
pub struct Block {
    pub id: usize,
    pub n: usize,
    pub p: u32,
    pub m: usize,
    pub crc: u32,
    pub rec: Vec<u16>,
    pub pre: Vec<u8>,
    pub out: Vec<u8>,
}
pub fn blocks(mut f: impl FnMut(&Block)) {
    let a: Vec<_> = std::env::args().collect();
    let tail = a[1] == "tail";
    let split = if tail { "distinct" } else { a[1].as_str() };
    let raw = std::fs::read(&a[2]).unwrap();
    let mut expected = BufReader::new(std::fs::File::open(&a[3]).unwrap());
    let mut scan = Scanner::new(SliceSource(&raw));
    let mut r = runs::Runs::default();
    let mut plain = Plain::default();
    let k = Kernels::detect();
    let tsv = include_str!("../../cost-map/results/block-costs.tsv");
    let price: Vec<(usize, usize, usize)> = tsv
        .lines()
        .skip(1)
        .map(|s| {
            let xs: Vec<_> = s.split('\t').collect();
            (
                xs[2].parse().unwrap(),
                xs[3].parse().unwrap(),
                xs[6].parse().unwrap(),
            )
        })
        .collect();
    let mut open = 0;
    let mut selected = 0;
    let mut pos = 0;
    let mut id = if tail { 3276 } else { 0 };
    let mut ll = vec![];
    let mut counts = [0; 256];
    let mut syms = vec![];
    while let Event::Block { symbols: b, .. } = scan.next(std::mem::take(&mut syms)).unwrap() {
        let use_this = match split {
            "distinct" => id >= 3276,
            "train" | "held" => {
                let (_, _, m) = price[id];
                if m != 0 {
                    open += 1;
                }
                m != 0 && (open <= 117) == (split == "train")
            }
            _ => panic!("split"),
        };
        if split == "distinct" || use_this {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let mut pre = Vec::new();
            plain.invert(&ll, &counts, b.orig_ptr, &mut pre);
            let mut out = Vec::new();
            rle::unrle(&pre, &mut out, k).unwrap();
            if use_this {
                let mut check = vec![0; out.len()];
                use std::io::Seek;
                expected.seek(std::io::SeekFrom::Start(pos as u64)).unwrap();
                expected.read_exact(&mut check).unwrap();
                assert_eq!(check.as_slice(), out.as_slice());
                assert_eq!(crc::crc32(&out, k), b.crc);
                let n = runs::front(&b, &mut r, k).unwrap();
                assert_eq!(n, pre.len());
                let mut m = 0;
                let mut off = 0;
                let mut i = 0;
                let rec = r.records().to_vec();
                while i < rec.len() {
                    let c = rec[i] >> 8;
                    let start = off;
                    while i < rec.len() && rec[i] >> 8 == c {
                        off += (rec[i] & 255) as usize;
                        i += 1;
                    }
                    m += if off - start <= 16 {
                        off - start
                    } else {
                        usize::from((start..off).contains(&(b.orig_ptr as usize)))
                    };
                }
                assert_eq!(off, n);
                if split != "distinct" {
                    assert_eq!((n, out.len(), m), price[id]);
                }
                f(&Block {
                    id,
                    n,
                    p: b.orig_ptr,
                    m,
                    rec,
                    pre,
                    out: out.clone(),
                    crc: b.crc,
                });
                selected += 1;
            }
            pos += out.len();
        } else {
            pos += price[id].1;
        }
        id += 1;
        syms = b.syms;
        if split == "train" && open == 117 {
            break;
        }
    }
    assert_eq!(
        selected,
        match split {
            "train" => 117,
            "held" => 116,
            _ => 256,
        }
    );
    if split != "train" {
        assert_eq!(pos as u64, expected.get_ref().metadata().unwrap().len());
    }
}
