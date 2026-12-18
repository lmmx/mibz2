// Compiled only in an independent test checkout of the frozen fused overlay.
use super::{emit, GAP};
use crate::block::{CompactSymbols, SymBuf};
use crate::bwt::pages::{paged_walk, Pages, ANCHOR, PAGES, TILE};
use crate::bwt::{build_lf, walk_back, SegScratch, Segmented, TVector};
use crate::mtf::mtf_scalar_compact_with_syms;
use crate::{decode_block_compact, decode_owned, ErrorKind, Kernels, Scratch};

fn supported() -> bool {
    is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2")
}

fn block(n: usize, seed: u64) -> CompactSymbols {
    let mut x = seed;
    let mut syms = SymBuf::default();
    for i in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let k = x % 255 + 1;
        if k == 255 {
            syms.pos256.push(i as u32);
        }
        syms.bytes.push((k + 1).min(255) as u8);
    }
    CompactSymbols {
        crc: 0,
        orig_ptr: (n / 3) as u32,
        seq_to_unseq: std::array::from_fn(|i| (197 * i + 47) as u8),
        syms,
        eob: 257,
        max_len: n,
    }
}

fn run(bytes: &mut Vec<u8>, mut n: usize) {
    while n != 0 {
        n -= 1;
        bytes.push((n & 1) as u8);
        n >>= 1;
    }
}

fn oracle(b: &CompactSymbols) -> Result<TVector, ErrorKind> {
    let mut ll = Vec::new();
    let mut counts = [0; 256];
    mtf_scalar_compact_with_syms(b, &b.syms.bytes, &b.syms.pos256, &mut ll, &mut counts)?;
    let mut table = TVector::new();
    assert!(build_lf(&ll, &counts, &mut table));
    Ok(table)
}

#[test]
fn small() {
    if !supported() {
        assert!(!cfg!(miri), "enable AVX2 and BMI2 in Miri");
        return;
    }
    // The raw carry result uses ordinals instead of bytes. With the identity
    // alphabet, stable occurrence numbers come straight from the scalar column.
    let mut b = block(1795, 17);
    b.seq_to_unseq = std::array::from_fn(|i| i as u8);
    b.syms.pos256 = vec![0, 63, 64, 127, 128, 131, 1791];
    for &i in &b.syms.pos256 {
        b.syms.bytes[i as usize] = 255;
    }
    b.syms.bytes[28] = 0;
    b.syms.bytes[29] = 1;
    run(&mut b.syms.bytes, 259);
    b.max_len = 1795 + 3 + 259;
    let (mut words, mut dir) = (vec![0; b.max_len], vec![0; PAGES]);
    // SAFETY: supported checks both target features. There is one full directory.
    let (n, final_counts) = unsafe { emit(&b, &mut words, &mut dir) }.unwrap();
    let (mut ll, mut counts) = (Vec::new(), [0; 256]);
    let n_ref =
        mtf_scalar_compact_with_syms(&b, &b.syms.bytes, &b.syms.pos256, &mut ll, &mut counts)
            .unwrap();
    assert_eq!(n, n_ref);
    let mut occurrence = [0u32; 256];
    for (&code, &c) in words[..n].iter().zip(&ll) {
        let slot = &mut occurrence[c as usize];
        assert_eq!(
            dir[(code >> 7) as usize] + code as u32,
            ((c as u32) << 24) + GAP + *slot
        );
        *slot += 1;
    }
    for (i, &e) in final_counts.iter().enumerate() {
        assert_eq!(e, ((i as u32) << 24) + GAP + counts[i]);
    }
}

#[derive(Default)]
struct Check {
    pages: Pages,
    scratch: SegScratch,
    cases: usize,
    links: usize,
    bytes: usize,
    failures: usize,
}

impl Check {
    fn compare(&mut self, b: &CompactSymbols) {
        self.cases += 1;
        let reference = oracle(b);
        let got = self.pages.direct(b);
        assert_eq!(
            got,
            reference.as_ref().map(|t| t.0.len()).map_err(Clone::clone)
        );
        let Ok(table) = reference else {
            self.failures += 1;
            assert_eq!(self.pages.n, 0);
            return;
        };
        let n = table.0.len();
        self.links += n;
        assert!(self.pages.words[..n].iter().all(|&v| v < ANCHOR));
        assert!(self.pages.matches(&table.0));
        if n >= 131072 {
            for p in [0, n / 3, n - 1] {
                let (mut control, mut output) = (vec![4; 37], vec![3; 37]);
                walk_back(&table, p as u32, &mut control);
                paged_walk(&mut self.pages, p as u32, &mut output, &mut self.scratch);
                assert_eq!(output.len(), control.len());
                assert!(output == control, "raw walk at {p} on length {n}");
                self.bytes += n;
                assert!(self.pages.matches(&table.0), "table mutated by walk");
            }
        }
    }
}

#[test]
fn seams() {
    if !supported() {
        return;
    }
    let mut check = Check::default();
    for &n in &[
        0,
        1,
        2,
        63,
        64,
        65,
        127,
        128,
        129,
        255,
        256,
        257,
        1791,
        1792,
        1793,
        3584,
        TILE - 1,
        TILE,
        TILE + 1,
        131071,
        131072,
        131073,
        131072 + TILE - 1,
        131072 + TILE,
        131072 + TILE + 1,
        899999,
        900000,
    ] {
        let mut b = block(n, 0x121a + n as u64);
        check.compare(&b);
        // Repeated patches and a non-injective map force both fallback sizes.
        b.syms.pos256 = (0..n as u32).collect();
        b.syms.bytes.fill(255);
        check.compare(&b);
        b.seq_to_unseq[1..].fill(255);
        check.compare(&b);
        b.seq_to_unseq.fill(0);
        b.syms = SymBuf::default();
        run(&mut b.syms.bytes, n);
        check.compare(&b); // 256 spills in a full tile, single used name
        if n > 0 {
            b.max_len = n - 1;
            check.compare(&b);
        }
    }
    for i in 0..128usize {
        let mut b = block(3600 + i, 0x41b6f7 + i as u64);
        b.syms.pos256.clear();
        for x in (i..b.syms.bytes.len()).step_by(131) {
            b.syms.bytes[x] = (x & 1) as u8;
        }
        run(&mut b.syms.bytes, TILE * 4 + i);
        b.syms.pos256.push(b.syms.bytes.len() as u32);
        b.syms.bytes.push(255);
        b.max_len = 900000;
        check.compare(&b);
        b.max_len = check.pages.n - 1;
        check.compare(&b);
    }
    // Error precedence at exact capacity, including digit runs longer
    // than either the block maximum or the run-weight limit.
    for n in [0, 64, 1792, TILE, 131072] {
        for d in [1, 20, 21, 22, 25] {
            let mut b = block(n, 37);
            b.syms.bytes.extend(std::iter::repeat_n(1, d));
            check.compare(&b);
            b.max_len = 900000;
            check.compare(&b);
        }
    }
    let mut b = block(131072, 37);
    for bad in [vec![0, 0], vec![19, 2], vec![131072]] {
        b.syms.pos256 = bad;
        assert!(matches!(
            check.pages.direct(&b),
            Err(ErrorKind::Internal(_))
        ));
    }
    eprintln!(
        "{} cases, {} rejected, {} links, {} raw walk bytes",
        check.cases, check.failures, check.links, check.bytes
    );
}

#[test]
fn ownership() {
    if !supported() {
        return;
    }
    let k = Kernels::detect();
    let mut fast = Scratch::<Segmented>::default();
    let mut slow = Scratch::<Segmented>::default();
    for n in [131071, 131072, 131073, 180001, 900000] {
        let mut b = block(n, 19);
        let valid = b.orig_ptr;
        assert_eq!(crate::bwt::eligible(&b, k), n >= 131072);
        assert!(!crate::bwt::eligible(&b, Kernels::scalar()));
        let mut bytes = Vec::new();
        walk_back(&oracle(&b).unwrap(), valid, &mut bytes);
        let mut output = Vec::new();
        crate::rle::unrle(&bytes, &mut output, Kernels::scalar()).unwrap();
        let checksum = crate::crc::crc32(&output, Kernels::scalar());
        for (cap, p, crc, taken) in [
            (n - 1, valid, checksum, false),
            (n, n as u32, checksum, false),
            (n, valid, checksum ^ 1, true),
            (n, valid, checksum, true),
        ] {
            b.max_len = cap;
            b.orig_ptr = p;
            b.crc = crc;
            let mut reference = vec![42; 31];
            let mut found = reference.clone();
            let r = decode_block_compact(&b, Kernels::scalar(), &mut slow, &mut reference);
            assert_eq!(decode_block_compact(&b, k, &mut fast, &mut found), r);
            assert!(found == reference);
            if r.is_err() {
                assert_eq!(reference, vec![42; 31]);
            } else {
                assert!(reference[31..] == output);
            }
            let before = b.syms.clone();
            let mut calls = 0;
            let result = decode_owned(&mut b, k, &mut fast, |size, buf| {
                calls += 1;
                assert_eq!(size, n);
                assert!(buf == before);
                vec![77; 37]
            });
            assert_eq!(calls, usize::from(taken));
            if taken {
                assert_eq!(b.syms, SymBuf::default());
            } else {
                assert!(b.syms == before);
            }
            match r {
                Ok(_) => assert!(result.unwrap() == output),
                Err(kind) => assert_eq!(result.unwrap_err(), kind),
            }
            b.syms = before;
        }
        if n >= 131072 {
            assert_eq!(fast.inverse.late.n, n);
        }
        assert_eq!(slow.inverse.late.n, 0);
    }
}
