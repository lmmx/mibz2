//! End-to-end streams whose Open blocks overflow a 512 KiB Flat arena: each crafted block
//! (an arbitrary last column and primary index, written with fixed-length codes as
//! tests/common/mod.rs `craft` writes them) is decoded by the sequential route, the
//! parallel `BzReader` and `decode_pooled`, and compared with the plain inverse BWT and
//! RLE1. Usage: `overflow_e2e LABEL`; prints one `E2E` line, panics on any mismatch.
#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{Cursor, Read};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

/// src/open/b5.rs `runs_column`
fn runs_column(g: &mut Lcg, n: usize, alphabet: u32, mean: u32) -> Vec<u8> {
    let mut l = Vec::with_capacity(n);
    while l.len() < n {
        let c = g.below(alphabet) as u8;
        let w = 1 + g.below(2 * mean) as usize;
        l.extend(std::iter::repeat_n(c, w.min(n - l.len())));
    }
    l
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}
impl BitWriter {
    fn put(&mut self, v: u64, bits: u32) {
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
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
        self.out
    }
}

/// tests/common/mod.rs `mtf_symbols`
fn mtf_symbols(ll: &[u8], used: &[u8]) -> Vec<u16> {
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

/// tests/common/mod.rs `reference`: None for a block ending inside a run
fn reference(ll: &[u8], orig_ptr: u32) -> Option<Vec<u8>> {
    let n = ll.len();
    if orig_ptr as usize >= n {
        return None;
    }
    let mut counts = [0usize; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut cum = [0usize; 256];
    let mut s = 0;
    for i in 0..256 {
        cum[i] = s;
        s += counts[i];
    }
    let mut tt = vec![0u32; n];
    for (i, &c) in ll.iter().enumerate() {
        tt[cum[c as usize]] |= (i as u32) << 8;
        cum[c as usize] += 1;
    }
    for (k, x) in tt.iter_mut().enumerate() {
        *x |= ll[k] as u32;
    }
    let mut p = tt[orig_ptr as usize] >> 8;
    let mut walked = Vec::with_capacity(n);
    for _ in 0..n {
        let e = tt[p as usize];
        walked.push(e as u8);
        p = e >> 8;
    }
    let mut out = Vec::new();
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

fn crc32(data: &[u8]) -> u32 {
    !mibz2::crc::update_bytewise(!0, data)
}

/// tests/common/mod.rs `write_block` (fixed-length codes, two tables, one selector each)
fn write_block(w: &mut BitWriter, ll: &[u8], orig_ptr: u32, crc: u32) {
    let mut seen = [false; 256];
    for &c in ll {
        seen[c as usize] = true;
    }
    let used: Vec<u8> = (0..=255u8).filter(|&c| seen[c as usize]).collect();
    let syms = mtf_symbols(ll, &used);
    let alpha = used.len() + 2;
    let len = (usize::BITS - (alpha - 1).leading_zeros()).max(1);
    w.put(0x3141_5926_5359, 48);
    w.put(crc as u64, 32);
    w.put(0, 1);
    w.put(orig_ptr as u64, 24);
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
    assert!(n_sel <= 18_002, "too many selectors");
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

/// One level-9 stream of these blocks, and the bytes it decodes to
fn craft(blocks: &[(Vec<u8>, u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = BitWriter::default();
    for &b in b"BZh9" {
        w.put(b as u64, 8);
    }
    let mut combined = 0u32;
    for (ll, p, raw) in blocks {
        let crc = crc32(raw);
        combined = combined.rotate_left(1) ^ crc;
        write_block(&mut w, ll, *p, crc);
    }
    w.put(0x1772_4538_5090, 48);
    w.put(combined as u64, 32);
    w.finish()
}

fn decode_seq(bz2: &[u8]) -> Vec<u8> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz2));
    let mut worker = Scratch::<OpenCells>::default();
    let (mut syms, mut out, mut all) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        let ev = scan.next(syms).expect("seq scan");
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out).expect("seq block");
        all.extend_from_slice(&out);
        syms = symbols.syms;
    }
    all
}

fn decode_bz(bz2: &[u8], workers: usize) -> Vec<u8> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(
        Cursor::new(bz2.to_vec()),
        workers,
        workers * mibz2::parallel::SLOTS_PER_THREAD,
        k,
        true,
    );
    let mut out = Vec::new();
    rdr.read_to_end(&mut out).expect("BzReader");
    out
}

fn decode_pool(bz2: &[u8], workers: usize) -> Vec<u8> {
    let mut out = Vec::new();
    decode_pooled_with_reuse(bz2, workers + 1, workers, false, |blk| {
        out.extend_from_slice(blk)
    })
    .expect("decode_pooled");
    out
}

/// The full-block columns of src/open/b5.rs `wide_links_on_full_blocks` and a sweep of
/// `runs_column` shapes, at three primary indices, keeping only blocks that do not end
/// inside a run (libbzip2 refuses those)
fn blocks() -> Vec<(Vec<u8>, u32, Vec<u8>)> {
    let n = 900_000usize;
    let mut g = Lcg(0x7769_6465);
    let seventeen: Vec<u8> = (0..n).map(|i| (i / 17 % 3) as u8).collect();
    let mut mixed = Vec::with_capacity(n);
    let mut c = 0u8;
    while mixed.len() < n {
        let w = if g.below(2) == 0 {
            1 + g.below(8)
        } else {
            17 + g.below(8)
        };
        c = (c + 1 + g.below(2) as u8) % 3;
        mixed.extend(std::iter::repeat_n(c, w as usize));
    }
    mixed.truncate(n);
    let mut cols = vec![runs_column(&mut g, n, 60, 12), seventeen, mixed];
    for &(alphabet, mean) in &[(2u32, 3u32), (4, 8), (17, 16), (64, 40), (200, 5), (256, 2)] {
        cols.push(runs_column(&mut g, n, alphabet, mean));
    }
    let mut out = Vec::new();
    for l in cols {
        for p in [0, n as u32 / 3, n as u32 - 1] {
            if let Some(raw) = reference(&l, p) {
                out.push((l.clone(), p, raw));
            }
        }
    }
    out
}

fn main() {
    let label = std::env::args().nth(1).unwrap_or_default();
    let blocks = blocks();
    let mut decoded = 0usize;
    for chunk in blocks.chunks(3) {
        let bz = craft(chunk);
        let want: Vec<u8> = chunk.iter().flat_map(|b| b.2.iter().copied()).collect();
        assert!(decode_seq(&bz) == want, "{label}: seq mismatch");
        assert!(decode_bz(&bz, 2) == want, "{label}: bz_w2 mismatch");
        assert!(decode_pool(&bz, 2) == want, "{label}: pool_w2 mismatch");
        decoded += want.len();
    }
    #[cfg(any(arm_qt_flatcomp, arm_qt_selfdesc15))]
    let extra = {
        let st = mibz2::qt_stats();
        format!("\topen={}\tflat_ovf={}\tlanes_fb={}", st[0], st[3], st[4])
    };
    #[cfg(not(any(arm_qt_flatcomp, arm_qt_selfdesc15)))]
    let extra = String::new();
    println!(
        "E2E\t{label}\tblocks={}\tbytes={decoded}\troutes=seq,bz_w2,pool_w2{extra}",
        blocks.len()
    );
}
