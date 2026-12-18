#![forbid(unsafe_code)]
// Compile the actual M2 assembler unchanged, not a reimplementation.
#[path = "../../adaptive-limit-slab-stitch-open/src/rle_crc_stream.rs"]
mod assembler;
use assembler::SliceRleCrcAssembler;
use mibz2::{crc, rle, Kernels};
use std::io::{self, Read};

fn check(raw: &[u8], pieces: &[&[u8]], expected: Option<u32>) {
    for k in [Kernels::scalar(), Kernels::detect()] {
        let mut want = Vec::new();
        let wr = rle::unrle(raw, &mut want, k).map(|()| crc::crc32(&want, k));
        let mut got = Vec::new();
        let mut asm = SliceRleCrcAssembler::new(k, 0);
        let mut er = None;
        for p in pieces {
            if let Err(e) = asm.push_slice(p, &mut got) {
                er = Some(e);
                break;
            }
        }
        let gr = match er {
            Some(e) => Err(e),
            None => asm.finish(&mut got),
        };
        assert_eq!(gr, wr);
        if wr.is_ok() {
            assert_eq!(got, want);
        }
        if let Some(c) = expected {
            assert_eq!(gr, Ok(c));
        }
    }
}
fn synthetic() {
    let mut cases = 0;
    for slab in [1, 3, 4, 7, 4096] {
        for cut in 0..8 {
            // Donor is stored in segment 1, assembled after its recipient segment 0.
            // The copied middle can split the four literals or their count byte.
            let mut raw: Vec<u8> = (0..4093).map(|i| (i % 251) as u8).collect();
            raw.extend_from_slice(&[90, 90, 90, 90, 17, 120, 121, 122]);
            raw.extend((0..40000).map(|i| (i % 251) as u8));
            let begin = 4093 + cut;
            let end = (begin + 4099).min(raw.len());
            let donor = raw[begin..end].to_vec();
            let mut pieces: Vec<&[u8]> = raw[..begin].chunks(slab).collect();
            pieces.extend(donor.chunks(slab));
            pieces.extend(raw[end..].chunks(slab));
            check(&raw, &pieces, None);
            // Donor may be off-cycle: it need not be assembled itself to be readable.
            cases += 1;
        }
    }
    for cut in 0..=4 {
        let donor = *b"qqqq";
        check(b"qqqq", &[&donor[..cut], &donor[cut..]], None);
        cases += 1;
    }
    println!("synthetic_cases={cases}; scalar_and_detected_kernels; bytes_crc_errors=PASS");
}
fn u32le(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn corpus() {
    let mut r = io::BufReader::new(io::stdin().lock());
    let mut cases = 0;
    loop {
        let n = match u32le(&mut r) {
            Ok(n) => n as usize,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => panic!("{e}"),
        };
        let crc = u32le(&mut r).unwrap();
        let mut raw = vec![0; n];
        r.read_exact(&mut raw).unwrap();
        let count = u32le(&mut r).unwrap();
        let mut segments = Vec::new();
        for _ in 0..count {
            let len = u32le(&mut r).unwrap() as usize;
            let mut s = vec![0; len];
            r.read_exact(&mut s).unwrap();
            segments.push(s);
        }
        let count = u32le(&mut r).unwrap();
        let mut pieces = Vec::new();
        for _ in 0..count {
            let seg = u32le(&mut r).unwrap() as usize;
            let off = u32le(&mut r).unwrap() as usize;
            let len = u32le(&mut r).unwrap() as usize;
            // These are physical slab-bounded ranges, including donor ranges.
            pieces.push(&segments[seg][off..off + len]);
        }
        let joined: Vec<u8> = pieces.iter().flat_map(|s| s.iter().copied()).collect();
        assert_eq!(joined, raw); // audit only; never fed to the candidate assembler
        check(&raw, &pieces, Some(crc));
        cases += 1;
    }
    assert!(cases > 0);
    println!("corpus_arm_blocks={cases}; scalar_and_detected_kernels; bytes_crc=PASS");
}
fn main() {
    if std::env::args().any(|x| x == "--corpus") {
        corpus()
    } else {
        synthetic()
    }
}
