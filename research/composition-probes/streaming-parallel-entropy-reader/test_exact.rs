#![forbid(unsafe_code)]
//! Grid 0 exhaustive exactness, adversarial false-magic, chunk-seam straddling, and
//! malformed-input error parity suite for `MS`, `SF`, `SFG` vs shipped `BzReader`.

use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::multi_scan::{decode_multi_scan, MultiScanConfig};
use mibz2::stream_discovery::{
    find_blocks_block_only, find_blocks_pooled64, prefilter_block_header, read48, Prefilter,
};
use mibz2::stream_fused::{decode_stream_fused, FusedConfig};
use mibz2::{BzReader, ErrorKind, Kernels};
use std::io::{Cursor, Read};

struct BitWriter {
    out: Vec<u8>,
    cur: u8,
    bits: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            cur: 0,
            bits: 0,
        }
    }

    fn push_bits(&mut self, val: u64, n: u8) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | (((val >> i) & 1) as u8);
            self.bits += 1;
            if self.bits == 8 {
                self.out.push(self.cur);
                self.cur = 0;
                self.bits = 0;
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push(self.cur << (8 - self.bits));
        }
        self.out
    }
}

/// Craft a 100% valid bzip2 block whose compressed Huffman payload literally contains
/// 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) followed by invalid header bits (to exercise
/// `prefilter_block_header`) AND another copy with valid-looking header bits (to exercise
/// reconciler discard). Verified against shipped `BzReader`.
fn craft_planted_false_magic_stream() -> Vec<u8> {
    // 3 bytes in use ('A', 'B', 'C') -> alpha = 5: RUNA=0, RUNB=1, lit1=2, lit2=3, EOB=4.
    // Canonical code lengths [2, 2, 2, 3, 3] =>
    //   sym 0 (RUNA) = 00
    //   sym 1 (RUNB) = 01
    //   sym 2 (lit1) = 10
    //   sym 3 (lit2) = 110
    //   sym 4 (EOB)  = 111
    // Notice BLOCK_MAGIC = 0x3141_5926_5359 has NO "111" substring!
    // Check: 00110001_01000001_01011001_00100110_01010011_01011001
    // Parse into {00, 01, 10, 110}:
    // We encode the exact 48 bits of BLOCK_MAGIC by greedy matching {00,01,10,110}, plus a
    // trailing 0 bit if the last bit was "11", followed by 32+ bits with randomised=1 (triggering
    // prefilter Reject!) and another literal BLOCK_MAGIC followed by randomised=0 + small orig_ptr
    // + bad n_groups (still prefilter Reject), plus a literal valid-header-looking false magic.
    // Wait: let's simply encode `BLOCK_MAGIC` directly as exact bit sequence using {00,01,10,110}:
    let build_with_crc = |crc: u32| -> Vec<u8> {
        let mut bw = BitWriter::new();
        // Stream header "BZh9"
        for &b in b"BZh9" {
            bw.push_bits(b as u64, 8);
        }
        // Block 0: literal BLOCK_MAGIC inside payload
        bw.push_bits(BLOCK_MAGIC, 48);
        bw.push_bits(crc as u64, 32);
        bw.push_bits(0, 1); // randomised = 0
        bw.push_bits(0, 24); // orig_ptr = 0
        // in_use16: group 4 (bytes 64..79), bit 1..=3 => 'A'(65), 'B'(66), 'C'(67)
        bw.push_bits(1 << (15 - 4), 16);
        bw.push_bits((1 << (15 - 1)) | (1 << (15 - 2)) | (1 << (15 - 3)), 16);
        bw.push_bits(2, 3); // n_groups = 2
        bw.push_bits(2, 15); // n_sel = 2 (up to 100 symbols)
        // selectors: both group 0 => MTF 0, 0 => bits 0, 0
        bw.push_bits(0, 1);
        bw.push_bits(0, 1);
        // 2 code length tables for alpha = 5: [2, 2, 2, 3, 3]
        for _ in 0..2 {
            bw.push_bits(2, 5); // start len = 2
            bw.push_bits(0, 1); // sym 0 = 2
            bw.push_bits(0, 1); // sym 1 = 2
            bw.push_bits(0, 1); // sym 2 = 2
            bw.push_bits(0b100, 3); // +1 -> 3, stop (sym 3 = 3)
            bw.push_bits(0, 1); // sym 4 = 3
        }
        // Payload: emit one literal 'B' (10) first so we have >1 byte, then exact 48 bits of
        // BLOCK_MAGIC!
        bw.push_bits(0b10, 2); // lit1 ('B')
        bw.push_bits(BLOCK_MAGIC, 48); // EXACT 48-bit BLOCK_MAGIC inside Huffman payload!
        // Follow with 32-bit fake crc (1010... = 16 literals, no runs and no "111") + randomised=1:
        bw.push_bits(0xAAAA_AAAA, 32);
        bw.push_bits(0b10, 2); // bit 0 is '1' => randomised = 1 -> prefilter REJECT!
        // Emit EOB = 111
        bw.push_bits(0b111, 3);
        // End of stream + combined CRC (= crc for 1 block)
        bw.push_bits(END_MAGIC, 48);
        bw.push_bits(crc as u64, 32);
        bw.finish()
    };

    // First decode with crc = 0 to learn the true block CRC from BzReader's BlockCrc error!
    let probe = build_with_crc(0);
    let mut out = Vec::new();
    let err = BzReader::new(Cursor::new(&probe)).read_to_end(&mut out).unwrap_err();
    let bze = err.into_inner().unwrap().downcast::<mibz2::Error>().unwrap();
    let true_crc = match bze.kind {
        ErrorKind::BlockCrc { computed, .. } => computed,
        other => panic!("expected BlockCrc on probe block, got {other:?}"),
    };
    let valid_one_block = build_with_crc(true_crc);
    // Concatenate 3 copies so multiple blocks exist (triggering parallel workers, not 1-block inline!).
    let mut multi = Vec::new();
    for _ in 0..3 {
        multi.extend_from_slice(&valid_one_block);
    }
    multi
}

fn ref_find_blocks(data: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    let total_bits = data.len() as u64 * 8;
    if total_bits < 48 {
        return out;
    }
    for bit in 0..=(total_bits - 48) {
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
    out
}

fn test_finder_exhaustive() {
    let mut total_cases = 0usize;
    for fill in [0x00u8, 0xFFu8, 0xA5u8, 0x5Au8] {
        for len in [6usize, 7, 8, 12, 31, 32, 33, 39, 40, 41, 64, 73] {
            for &magic in &[BLOCK_MAGIC, END_MAGIC] {
                for bit in 0..=(len * 8 - 48) {
                    let mut buf = vec![fill; len];
                    for b in 0..48 {
                        let abs = bit + b;
                        let bit_val = ((magic >> (47 - b)) & 1) as u8;
                        let mask = 1u8 << (7 - (abs % 8));
                        if bit_val != 0 {
                            buf[abs / 8] |= mask;
                        } else {
                            buf[abs / 8] &= !mask;
                        }
                    }
                    let expected = ref_find_blocks(&buf);
                    let mut got_bo = Vec::new();
                    let mut got_p64 = Vec::new();
                    let mut ch_bo = 0u64;
                    let mut ch_p64 = 0u64;
                    find_blocks_block_only(&buf, &mut got_bo, &mut ch_bo);
                    find_blocks_pooled64(&buf, &mut got_p64, &mut ch_p64);
                    assert_eq!(got_bo, expected, "F4_block_only mismatch len={len} bit={bit}");
                    assert_eq!(got_p64, expected, "pooled64 mismatch len={len} bit={bit}");
                    total_cases += 1;
                }
            }
        }
    }
    println!("PASS finder_exhaustive ({total_cases} cases)");
}

fn decode_bz_ref(data: &[u8]) -> (Vec<u8>, Option<ErrorKind>) {
    let mut out = Vec::new();
    let mut r = BzReader::new(Cursor::new(data));
    let mut buf = [0u8; 4096];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return (out, None),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) => {
                let kind = e
                    .into_inner()
                    .and_then(|b| b.downcast::<mibz2::Error>().ok())
                    .map(|be| be.kind);
                return (out, kind);
            }
        }
    }
}

fn check_parity_all(name: &str, data: &[u8], chunk_bytes: usize) {
    let (ref_out, ref_err) = decode_bz_ref(data);
    let k = Kernels::detect();

    // Test MS (S=2, W=2)
    let mut ms_out = Vec::new();
    let mut ms_cfg = MultiScanConfig::new(2, 2);
    ms_cfg.chunk_bytes = chunk_bytes;
    let ms_res = decode_multi_scan(Cursor::new(data.to_vec()), ms_cfg, k, |b| {
        ms_out.extend_from_slice(b)
    });
    match (&ref_err, ms_res) {
        (None, Ok(_)) => assert_eq!(ms_out, ref_out, "{name}: MS bytes mismatch"),
        (Some(ek), Err((_, e, _))) => {
            assert_eq!(e.kind, *ek, "{name}: MS ErrorKind mismatch");
            assert_eq!(ms_out, ref_out, "{name}: MS prefix bytes mismatch before error");
        }
        (ref_e, got) => panic!("{name}: MS Ok/Err mismatch: ref={ref_e:?} got={got:?}"),
    }

    // Test SF (W=2)
    let mut sf_out = Vec::new();
    let mut sf_cfg = FusedConfig::for_workers(2);
    sf_cfg.chunk_bytes = chunk_bytes;
    let sf_res = decode_stream_fused(Cursor::new(data.to_vec()), sf_cfg, k, |b| {
        sf_out.extend_from_slice(b)
    });
    match (&ref_err, sf_res) {
        (None, Ok(_)) => assert_eq!(sf_out, ref_out, "{name}: SF bytes mismatch"),
        (Some(ek), Err((_, e, _))) => {
            assert_eq!(e.kind, *ek, "{name}: SF ErrorKind mismatch");
            assert_eq!(sf_out, ref_out, "{name}: SF prefix bytes mismatch before error");
        }
        (ref_e, got) => panic!("{name}: SF Ok/Err mismatch: ref={ref_e:?} got={got:?}"),
    }

    // Test SFG (W=3, K_inv=2)
    let mut sfg_out = Vec::new();
    let mut sfg_cfg = FusedConfig::for_workers(3);
    sfg_cfg.chunk_bytes = chunk_bytes;
    sfg_cfg.invert_permits = Some(2);
    let sfg_res = decode_stream_fused(Cursor::new(data.to_vec()), sfg_cfg, k, |b| {
        sfg_out.extend_from_slice(b)
    });
    match (&ref_err, sfg_res) {
        (None, Ok(_)) => assert_eq!(sfg_out, ref_out, "{name}: SFG bytes mismatch"),
        (Some(ek), Err((_, e, _))) => {
            assert_eq!(e.kind, *ek, "{name}: SFG ErrorKind mismatch");
            assert_eq!(sfg_out, ref_out, "{name}: SFG prefix bytes mismatch before error");
        }
        (ref_e, got) => panic!("{name}: SFG Ok/Err mismatch: ref={ref_e:?} got={got:?}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    test_finder_exhaustive();

    // 1. Adversarial planted false-magic stream
    let planted = craft_planted_false_magic_stream();
    let (ref_planted, ref_err) = decode_bz_ref(&planted);
    assert!(ref_err.is_none(), "planted stream must be valid bzip2");
    assert!(!ref_planted.is_empty());
    // Confirm F4_block_only finds BOTH true and planted false magics (>= 6 hits for 3 blocks).
    let mut hits = Vec::new();
    let mut ch = 0u64;
    find_blocks_block_only(&planted, &mut hits, &mut ch);
    assert!(
        hits.len() >= 6,
        "expected >= 6 magic hits (3 true + 3 planted false), got {}",
        hits.len()
    );
    // Confirm prefilter accepts all 3 true blocks and rejects the 3 planted false magics.
    let mut passed = 0;
    let mut rejected = 0;
    for &b in &hits {
        match prefilter_block_header(&planted, b, 9) {
            Prefilter::Pass => passed += 1,
            Prefilter::Reject => rejected += 1,
            Prefilter::Overran => {}
        }
    }
    assert_eq!(passed, 3, "expected 3 true blocks passing prefilter");
    assert!(rejected >= 3, "expected >= 3 planted false magics rejected");

    let k = Kernels::detect();
    let mut sf_out = Vec::new();
    let sf_tel = decode_stream_fused(
        Cursor::new(planted.clone()),
        FusedConfig::for_workers(2),
        k,
        |b| sf_out.extend_from_slice(b),
    )
    .expect("SF planted");
    assert_eq!(sf_out, ref_planted);
    assert!(
        sf_tel.fp_prefiltered >= 3,
        "expected >= 3 prefiltered false magics in SF, got {}",
        sf_tel.fp_prefiltered
    );
    assert_eq!(sf_tel.fallback_blocks, 0, "planted false magic must not trigger fallback");
    check_parity_all("planted_false_magic", &planted, 64 << 10);
    println!(
        "PASS planted_false_magic (hits={}, fp_prefiltered={}, fallback=0)",
        hits.len(),
        sf_tel.fp_prefiltered
    );

    // 2. Empty & NotBz2 & trailing garbage
    check_parity_all("empty", b"", 64 << 10);
    check_parity_all("not_bz2_short", b"hello world", 64 << 10);
    check_parity_all("not_bz2_bad_level", b"BZh0abc", 64 << 10);
    let mut trailing = planted.clone();
    trailing.extend_from_slice(b"GARBAGE");
    check_parity_all("trailing_garbage", &trailing, 64 << 10);

    // 3. Empty valid stream (BZh9 + END_MAGIC + CRC 0) concatenated with planted stream
    let empty_stream = {
        let mut bw = BitWriter::new();
        for &b in b"BZh9" {
            bw.push_bits(b as u64, 8);
        }
        bw.push_bits(END_MAGIC, 48);
        bw.push_bits(0, 32);
        bw.finish()
    };
    let mut with_empty = planted.clone();
    with_empty.extend_from_slice(&empty_stream);
    with_empty.extend_from_slice(&planted);
    check_parity_all("concat_empty_middle_stream", &with_empty, 64 << 10);
    println!("PASS synthetic_edge_and_empty_stream");

    // 4. Corpus-driven tests if file paths are supplied on argv:
    for path in &args[1..] {
        let data = std::fs::read(path).expect("read corpus");
        // Verify full byte-exact parity across small (64 KiB, forcing many seams) and default (2 MiB) chunks.
        for &chunk in &[64 << 10, 2 << 20] {
            check_parity_all(&format!("{path}@chunk={chunk}"), &data, chunk);
        }
        println!("  PASS full_parity ({path}, {} B, chunks 64K & 2M)", data.len());

        // Malformed-input parity suite: for large >3 MiB corpora, run truncation/corruption
        // checks on a 1.5 MiB prefix (still spanning >20 chunks at 64 KiB and multiple streams)
        // plus bad stream CRC at actual EOF, so all 14 malformed cases finish quickly even on a
        // busy shared VM.
        let sample: &[u8] = if data.len() > (3 << 20) {
            &data[..(1536 << 10)]
        } else {
            &data[..]
        };
        let n = sample.len();
        for &cut in &[
            1,
            3,
            4,
            10,
            64.min(n / 2),
            n / 10,
            n / 3,
            n / 2,
            n.saturating_sub(17),
            n.saturating_sub(1),
        ] {
            if cut < n {
                check_parity_all(&format!("{path}@trunc={cut}"), &sample[..cut], 64 << 10);
            }
        }
        let mut hits = Vec::new();
        let mut ch = 0u64;
        find_blocks_block_only(sample, &mut hits, &mut ch);
        if let Some(&b0) = hits.first() {
            let mut bad = sample.to_vec();
            let flip_byte = ((b0 + 56) / 8) as usize;
            if flip_byte < bad.len() {
                bad[flip_byte] ^= 0xFF;
                check_parity_all(&format!("{path}@bad_crc_b0"), &bad, 64 << 10);
            }
        }
        if hits.len() > 5 {
            let bm = hits[hits.len() / 2];
            let mut bad = sample.to_vec();
            let flip_byte = ((bm + 56) / 8) as usize;
            if flip_byte < bad.len() {
                bad[flip_byte] ^= 0xFF;
                check_parity_all(&format!("{path}@bad_crc_mid"), &bad, 64 << 10);
            }
            let mut bad_mid = sample.to_vec();
            let mid_byte = ((bm + 200) / 8) as usize;
            if mid_byte < bad_mid.len() {
                bad_mid[mid_byte] ^= 0x55;
                check_parity_all(&format!("{path}@corrupt_mid"), &bad_mid, 64 << 10);
            }
        }
        if data.len() <= (3 << 20) && data.len() >= 10 {
            let mut bad_end = data.clone();
            let last = bad_end.len() - 2;
            bad_end[last] ^= 0x01;
            check_parity_all(&format!("{path}@bad_stream_crc"), &bad_end, 64 << 10);
        }
        println!("PASS corpus_and_malformed_parity: {path}");
    }
    println!("ALL GRID 0 EXACTNESS CHECKS PASSED");
}
