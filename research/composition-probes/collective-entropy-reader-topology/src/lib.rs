#![forbid(unsafe_code)]
//! Probe crate for `decoder-composition--collective-entropy-reader-topology`:
//! - Part A (`entropy`): collective canonical Huffman entropy actions (`E0..E6`) + corpus census.
//! - Part B (`reader`): alternative streaming `impl Read + BufRead` topologies (`R1` Zero-Feeder `W+2`,
//!   `R2` Caller-Is-Scanner `W+1`, composed `R3`/`R4` with `E5`) with zero-`unsafe` Linux `/proc` telemetry.

pub mod bits_local;
pub mod entropy;
pub mod reader;

use std::io::{BufRead, Cursor, Read};

/// Deterministic FNV-1a-style 64-bit byte fold matching `tour-release`'s `u64` sum-fold check.
#[inline]
pub fn fold_sum_u64(mut acc: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        acc = acc.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
    }
    for &b in chunks.remainder() {
        acc = acc.wrapping_add(u64::from(b));
    }
    acc
}

/// Process-level `/proc/self/stat` + `/proc/self/status` snapshot (100% safe Rust).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcSnap {
    pub minflt: u64,
    pub majflt: u64,
    pub utime_ticks: u64,
    pub stime_ticks: u64,
    pub vm_hwm_kib: u64,
    pub vol_ctx: u64,
    pub nonvol_ctx: u64,
}

pub fn read_proc_snap() -> ProcSnap {
    let mut snap = ProcSnap::default();
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            // After comm ')': index 0 is state (field 3), so field 10 (minflt) is index 7,
            // field 12 (majflt) is index 9, field 14 (utime) is index 11, field 15 (stime) is index 12.
            snap.minflt = fields.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
            snap.majflt = fields.get(9).and_then(|x| x.parse().ok()).unwrap_or(0);
            snap.utime_ticks = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
            snap.stime_ticks = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
        }
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("VmHWM:") {
                snap.vm_hwm_kib = v
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("voluntary_ctxt_switches:") {
                snap.vol_ctx = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
                snap.nonvol_ctx = v.trim().parse().unwrap_or(0);
            }
        }
    }
    snap
}

/// Drain any `BufRead` via zero-copy `fill_buf` lending, returning `(byte_count, u64_fold)`.
pub fn drain_bufread_fold<B: BufRead>(r: &mut B) -> std::io::Result<(u64, u64)> {
    let mut n = 0u64;
    let mut fold = 0u64;
    loop {
        let slice = r.fill_buf()?;
        if slice.is_empty() {
            break;
        }
        let k = slice.len();
        fold = fold_sum_u64(fold, slice);
        n += k as u64;
        r.consume(k);
    }
    Ok((n, fold))
}

/// Drain any `Read` into a `Vec<u8>` using a fixed chunk size (tests arbitrary chunk boundaries).
pub fn drain_read_chunks<R: Read>(r: &mut R, chunk: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = vec![0u8; chunk.max(1)];
    loop {
        let k = r.read(&mut buf)?;
        if k == 0 {
            break;
        }
        out.extend_from_slice(&buf[..k]);
    }
    Ok(out)
}

/// Verify exact symbol & bit-pos parity of all `EntropyArm`s (`E0..E6`) against shipped `mibz2`
/// on an arbitrary multi-stream `.bz2` buffer.
pub fn verify_entropy_parity(data: &[u8]) -> Result<u64, String> {
    let arms = [
        entropy::EntropyArm::E0Shipped,
        entropy::EntropyArm::E1ZStreak,
        entropy::EntropyArm::E2BuildGate,
        entropy::EntropyArm::E3TailOv4Sub,
        entropy::EntropyArm::E4U8Direct,
        entropy::EntropyArm::E5FullU16,
        entropy::EntropyArm::E6FullU8,
    ];
    let mut bit = 0u64;
    let mut blocks = 0u64;
    let mut ref_sc = mibz2::block::ScanScratch::default();
    let mut loc_sc = entropy::LocalScanScratch::default();
    let mut ref_syms = Vec::new();
    let mut loc_syms = Vec::new();
    let mut loc_u8 = entropy::SymBuf::default();

    loop {
        let at = (bit / 8) as usize;
        if at >= data.len() {
            break;
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(format!("bad stream header at byte {at}")),
        };
        bit += 32;
        loop {
            let mut br = mibz2::bits::Bits::at(data, bit);
            let ref_item = mibz2::block::read_item_with_scratch(
                &mut br,
                level,
                std::mem::take(&mut ref_syms),
                &mut ref_sc,
            );
            let ref_end = br.bit_pos();
            let ref_over = br.overran();
            match ref_item {
                Ok(mibz2::block::Item::End(ref_crc)) => {
                    for &arm in &arms {
                        if arm.uses_u8_direct() {
                            let (it, r) = entropy::read_item_u8_direct(
                                data,
                                bit,
                                level,
                                std::mem::take(&mut loc_u8),
                                &mut loc_sc,
                                arm,
                            );
                            if r.bit_pos() != ref_end || r.overran(data) != ref_over {
                                return Err(format!("{arm:?} End bit_pos mismatch at {bit}"));
                            }
                            match it {
                                Ok(entropy::CompactItem::End(c)) if c == ref_crc => {}
                                _ => return Err(format!("{arm:?} End CRC mismatch at {bit}")),
                            }
                        } else {
                            let (it, r) = entropy::read_item_u16(
                                data,
                                bit,
                                level,
                                Vec::new(),
                                &mut loc_sc,
                                arm,
                            );
                            if r.bit_pos() != ref_end || r.overran(data) != ref_over {
                                return Err(format!("{arm:?} End bit_pos mismatch at {bit}"));
                            }
                            match it {
                                Ok(mibz2::block::Item::End(c)) if c == ref_crc => {}
                                _ => return Err(format!("{arm:?} End CRC mismatch at {bit}")),
                            }
                        }
                    }
                    bit = ref_end.div_ceil(8) * 8;
                    break;
                }
                Ok(mibz2::block::Item::Block(ref_b)) => {
                    for &arm in &arms {
                        if arm.uses_u8_direct() {
                            let (it, r) = entropy::read_item_u8_direct(
                                data,
                                bit,
                                level,
                                std::mem::take(&mut loc_u8),
                                &mut loc_sc,
                                arm,
                            );
                            if r.bit_pos() != ref_end || r.overran(data) != ref_over {
                                return Err(format!(
                                    "{arm:?} block {blocks} bit_pos {} != {ref_end}",
                                    r.bit_pos()
                                ));
                            }
                            let Ok(entropy::CompactItem::Block(cb)) = it else {
                                return Err(format!("{arm:?} block {blocks} failed"));
                            };
                            let reconstructed = cb.syms.to_u16_with_eob(cb.eob);
                            if cb.crc != ref_b.crc
                                || cb.orig_ptr != ref_b.orig_ptr
                                || cb.eob != ref_b.eob
                                || cb.seq_to_unseq != ref_b.seq_to_unseq
                                || reconstructed != ref_b.syms
                            {
                                return Err(format!("{arm:?} block {blocks} symbol mismatch"));
                            }
                            loc_u8 = cb.syms;
                        } else {
                            let (it, r) = entropy::read_item_u16(
                                data,
                                bit,
                                level,
                                std::mem::take(&mut loc_syms),
                                &mut loc_sc,
                                arm,
                            );
                            if r.bit_pos() != ref_end || r.overran(data) != ref_over {
                                return Err(format!(
                                    "{arm:?} block {blocks} bit_pos {} != {ref_end}",
                                    r.bit_pos()
                                ));
                            }
                            let Ok(mibz2::block::Item::Block(lb)) = it else {
                                return Err(format!("{arm:?} block {blocks} failed"));
                            };
                            if lb.crc != ref_b.crc
                                || lb.orig_ptr != ref_b.orig_ptr
                                || lb.eob != ref_b.eob
                                || lb.seq_to_unseq != ref_b.seq_to_unseq
                                || lb.syms != ref_b.syms
                            {
                                return Err(format!("{arm:?} block {blocks} symbol mismatch"));
                            }
                            loc_syms = lb.syms;
                        }
                    }
                    ref_syms = ref_b.syms;
                    bit = ref_end;
                    blocks += 1;
                }
                Err((e, _)) => return Err(format!("ref err {e:?} at bit {bit}")),
            }
        }
    }
    Ok(blocks)
}

/// Verify exact streaming error + prefix-bytes parity of `ZeroFeederReader` (`R1`/`R3`) and
/// `CallerScannerReader` (`R2`/`R4`) against shipped `BzReader::parallel` on a corpus or malformed input.
pub fn verify_reader_parity(data: &[u8], workers: usize) -> Result<(), String> {
    let ref_res = read_all_with_err(mibz2::BzReader::parallel(Cursor::new(data.to_vec()), workers));
    let backends = [
        reader::ScannerBackend::Mibz2Shipped,
        reader::ScannerBackend::LocalE0,
        reader::ScannerBackend::LocalE5Collective,
    ];
    for &b in &backends {
        let zf_res = read_all_with_err(reader::ZeroFeederReader::new(
            Cursor::new(data.to_vec()),
            workers,
            2 * workers,
            b,
        ));
        compare_io_results("ZeroFeeder", b, &ref_res, &zf_res)?;

        let cs_res = read_all_with_err(reader::CallerScannerReader::new(
            Cursor::new(data.to_vec()),
            workers,
            2 * workers,
            b,
        ));
        compare_io_results("CallerScanner", b, &ref_res, &cs_res)?;
    }
    Ok(())
}

fn read_all_with_err<R: Read>(mut r: R) -> (Vec<u8>, Option<mibz2::Error>) {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return (out, None),
            Ok(k) => out.extend_from_slice(&buf[..k]),
            Err(e) => {
                let inner = e
                    .into_inner()
                    .and_then(|b| b.downcast::<mibz2::Error>().ok())
                    .map(|b| *b);
                return (out, inner);
            }
        }
    }
}

fn compare_io_results(
    name: &str,
    backend: reader::ScannerBackend,
    ref_res: &(Vec<u8>, Option<mibz2::Error>),
    got_res: &(Vec<u8>, Option<mibz2::Error>),
) -> Result<(), String> {
    if ref_res.0 != got_res.0 {
        return Err(format!(
            "{name}({backend:?}) prefix bytes mismatch: got {} vs ref {}",
            got_res.0.len(),
            ref_res.0.len()
        ));
    }
    if ref_res.1 != got_res.1 {
        return Err(format!(
            "{name}({backend:?}) error mismatch: got {:?} vs ref {:?}",
            got_res.1, ref_res.1
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // Minimal valid bzip2 streams (verified against libbzip2 / mibz2::decode)
    // Empty BZh9 stream (14 bytes)
    const EMPTY_STREAM: &[u8] = &[
        0x42, 0x5a, 0x68, 0x39, 0x17, 0x72, 0x45, 0x38, 0x50, 0x90, 0x00, 0x00, 0x00, 0x00,
    ];
    // "hello\n" compressed with bzip2 -9
    const HELLO_BZ2: &[u8] = &[
        66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 193, 192, 128, 226, 0, 0, 1, 65, 0, 0, 16, 2, 68,
        160, 0, 48, 205, 0, 195, 70, 41, 151, 23, 114, 69, 56, 80, 144, 193, 192, 128, 226,
    ];
    // 1000 copies of 'A' (long RUNA/RUNB zero-streak in Huffman)
    const A1000_BZ2: &[u8] = &[
        66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 65, 38, 186, 149, 0, 0, 1, 132, 1, 160, 0, 0, 128,
        0, 8, 32, 0, 32, 170, 109, 65, 152, 186, 131, 197, 220, 145, 78, 20, 36, 16, 73, 174, 165,
        64,
    ];
    // All 256 byte values x4 (alpha == 258, exercises sym == 256 / SYM256 / pos256)
    const ALL256_BZ2: &[u8] = &[
        66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 229, 163, 193, 236, 0, 0, 1, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 192, 2, 28, 0, 1, 38, 0, 9,
        128, 0, 152, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 147, 0, 4, 192, 0, 76, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 73, 128, 2, 96, 0, 38, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 85, 84, 4, 192, 76, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 254, 144, 18, 4, 64, 200, 33, 5,
        63, 226, 12, 65, 200, 65, 9, 33, 68, 44, 134, 31, 249, 13, 33, 196, 60, 136, 17, 18, 36,
        68, 200, 161, 21, 34, 196, 92, 140, 17, 146, 52, 70, 200, 225, 29, 35, 196, 124, 144, 18,
        18, 68, 72, 201, 33, 37, 36, 196, 156, 148, 18, 146, 84, 74, 201, 97, 45, 37, 196, 188,
        152, 19, 18, 100, 76, 201, 161, 53, 38, 196, 220, 156, 19, 146, 116, 78, 201, 225, 61, 39,
        196, 252, 160, 20, 18, 132, 80, 202, 33, 69, 40, 197, 28, 164, 20, 146, 148, 82, 202, 97,
        77, 41, 197, 60, 168, 21, 18, 164, 84, 202, 161, 85, 42, 197, 92, 172, 21, 146, 180, 86,
        202, 225, 93, 43, 197, 124, 176, 22, 18, 196, 88, 203, 33, 101, 44, 197, 156, 180, 22, 146,
        212, 90, 203, 97, 109, 45, 197, 188, 184, 23, 18, 228, 92, 203, 161, 117, 46, 197, 220,
        188, 23, 146, 244, 94, 203, 225, 125, 47, 197, 252, 192, 24, 19, 4, 96, 204, 33, 133, 48,
        198, 28, 196, 24, 147, 20, 98, 204, 97, 141, 49, 198, 60, 200, 25, 19, 36, 100, 204, 161,
        149, 50, 198, 92, 204, 25, 147, 52, 102, 204, 225, 157, 51, 198, 124, 208, 26, 19, 68, 104,
        205, 33, 165, 52, 198, 156, 212, 26, 147, 84, 106, 205, 97, 173, 53, 198, 188, 216, 27, 19,
        100, 108, 205, 161, 181, 54, 198, 220, 220, 27, 147, 116, 110, 205, 225, 189, 55, 198, 252,
        224, 28, 19, 132, 112, 206, 33, 197, 56, 199, 28, 228, 28, 147, 148, 114, 206, 97, 205, 57,
        199, 60, 232, 29, 19, 164, 116, 206, 161, 213, 58, 199, 92, 236, 29, 147, 180, 118, 206,
        225, 221, 59, 199, 124, 240, 30, 19, 196, 120, 207, 33, 229, 60, 199, 156, 244, 30, 147,
        212, 122, 207, 97, 237, 61, 199, 188, 248, 31, 19, 228, 124, 207, 161, 245, 62, 199, 220,
        252, 31, 147, 244, 126, 207, 225, 253, 63, 194, 238, 72, 167, 10, 18, 28, 180, 120, 61,
        128,
    ];

    #[test]
    fn valid_streams_entropy_and_readers_exact() {
        for sample in [EMPTY_STREAM, HELLO_BZ2, A1000_BZ2, ALL256_BZ2] {
            let expected = mibz2::decode(sample).expect("sample valid");
            verify_entropy_parity(sample).expect("entropy parity");
            for w in [1usize, 2, 4] {
                verify_reader_parity(sample, w).expect("reader parity");
                for chunk in [1usize, 7, 64, 4096] {
                    let got_zf = drain_read_chunks(
                        &mut reader::ZeroFeederReader::new(
                            Cursor::new(sample.to_vec()),
                            w,
                            2 * w,
                            reader::ScannerBackend::LocalE5Collective,
                        ),
                        chunk,
                    )
                    .unwrap();
                    assert_eq!(got_zf, expected);

                    let got_cs = drain_read_chunks(
                        &mut reader::CallerScannerReader::new(
                            Cursor::new(sample.to_vec()),
                            w,
                            2 * w,
                            reader::ScannerBackend::LocalE5Collective,
                        ),
                        chunk,
                    )
                    .unwrap();
                    assert_eq!(got_cs, expected);
                }
            }
        }
        // Concatenated multi-stream (empty + hello + A1000 + hello)
        let mut concat = Vec::new();
        concat.extend_from_slice(EMPTY_STREAM);
        concat.extend_from_slice(HELLO_BZ2);
        concat.extend_from_slice(A1000_BZ2);
        concat.extend_from_slice(HELLO_BZ2);
        verify_entropy_parity(&concat).expect("concat entropy");
        for w in [1usize, 2, 4] {
            verify_reader_parity(&concat, w).expect("concat reader");
        }
    }

    #[test]
    fn malformed_inputs_exact_error_and_prefix_parity() {
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bz2", b"not a bz2 file".to_vec()),
            ("bad_level_0", b"BZh0hello".to_vec()),
            ("bad_level_colon", b"BZh:hello".to_vec()),
            ("short_header", b"BZh".to_vec()),
            ("bad_block_magic", b"BZh9\x00\x00\x00\x00\x00\x00".to_vec()),
        ];

        // Every truncation prefix of HELLO_BZ2 and A1000_BZ2
        for cut in [4, 5, 9, 10, 14, 15, 18, 22, 26, 30, 35, HELLO_BZ2.len() - 1] {
            cases.push(("trunc_hello", HELLO_BZ2[..cut].to_vec()));
        }
        for cut in [4, 10, 14, 20, 28, A1000_BZ2.len() - 1] {
            cases.push(("trunc_a1000", A1000_BZ2[..cut].to_vec()));
        }

        // Randomised flag bit (bit 80 = byte 14 bit 7)
        let mut rand_blk = HELLO_BZ2.to_vec();
        rand_blk[14] |= 0x80;
        cases.push(("randomised", rand_blk));

        // Bad orig_ptr (set huge 24-bit orig_ptr > 10 + 900_000)
        let mut bad_op = HELLO_BZ2.to_vec();
        bad_op[14] = 0x7f;
        bad_op[15] = 0xff;
        bad_op[16] = 0xff;
        cases.push(("bad_orig_ptr", bad_op));

        // Bad block CRC (flip bit in block CRC at byte 10)
        let mut bad_bcrc = HELLO_BZ2.to_vec();
        bad_bcrc[10] ^= 0x01;
        cases.push(("bad_block_crc", bad_bcrc));

        // Bad stream combined CRC (flip bit in last bytes of EMPTY_STREAM & HELLO_BZ2)
        let mut bad_scrc_empty = EMPTY_STREAM.to_vec();
        bad_scrc_empty[13] ^= 0x01;
        cases.push(("bad_stream_crc_empty", bad_scrc_empty));

        let mut bad_scrc = HELLO_BZ2.to_vec();
        let n = bad_scrc.len();
        bad_scrc[n - 2] ^= 0x01;
        cases.push(("bad_stream_crc_hello", bad_scrc));

        // Trailing garbage after valid stream
        let mut trail = HELLO_BZ2.to_vec();
        trail.extend_from_slice(b"GARBAGE");
        cases.push(("trailing_garbage", trail));

        // Valid stream followed by corrupted second stream (must deliver first stream bytes before error!)
        let mut two_bad = HELLO_BZ2.to_vec();
        let mut bad2 = A1000_BZ2.to_vec();
        bad2[10] ^= 0x80;
        two_bad.extend_from_slice(&bad2);
        cases.push(("valid_then_bad_crc", two_bad));

        // Corrupted payload bits (tests BadHuffmanCode / BadSelector / BadCodeLength / SelectorOverrun)
        for byte_idx in [17, 19, 21, 23, 25, 27, 29, 31] {
            if byte_idx < HELLO_BZ2.len() {
                let mut m = HELLO_BZ2.to_vec();
                m[byte_idx] ^= 0xff;
                cases.push(("corrupt_payload", m));
            }
        }

        for (label, bytes) in &cases {
            for w in [1usize, 2] {
                verify_reader_parity(bytes, w)
                    .unwrap_or_else(|e| panic!("case {label} w={w} failed: {e}"));
            }
        }
    }
}
