#![forbid(unsafe_code)]

//! Standalone `#![forbid(unsafe_code)]` probe for
//! `decoder-composition--forward-slot4-text-rescue-compose`.

pub mod endpoint_p32;
pub mod kernel;
pub mod lanes_v3;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
pub mod outq_slot4;

use crate::kernel::{
    A1InplaceCells, A2InplaceCapCells, R1ParityCells, R2ParityPatCells, V1ChunkLongCells,
    V2Packed32Cells, V3ClPrivOutqCells, V4P32PrivOutqCells,
};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::{BzReader, Kernels};
use openlf_decoupled_overlaid::open_fwd::OpenFwdSotaCells;
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::Arc;

pub const ALL_ARMS: &[&str] = &[
    "C0_ship",
    "C1_fwd_orig",
    "A1_inplace",
    "A2_inplace_cap",
    "R1_parity",
    "R2_parity_pat",
    "V1_chunklong",
    "V2_packed32",
    "V3_cl_privoutq",
    "V4_p32_privoutq",
];

fn decode_with<I: InverseBwt + 'static>(
    data: &Arc<[u8]>,
    threads: usize,
    buf: &mut [u8],
    collect: Option<&mut Vec<u8>>,
) -> io::Result<(usize, usize)> {
    let input = io::Cursor::new(Arc::clone(data));
    let mut reader = if threads == 1 {
        BzReader::parallel_workers_with::<I>(input, 1, 4, Kernels::detect())
    } else {
        BzReader::parallel_lazy_as::<I>(input, threads)
    };
    let workers = reader.parallel_decoder().unwrap().threads();
    let mut bytes = 0usize;
    let mut out_vec = collect;
    loop {
        let n = reader.read(buf)?;
        if n == 0 {
            break;
        }
        if let Some(ref mut v) = out_vec {
            v.extend_from_slice(&buf[..n]);
        } else {
            black_box(&buf[..n]);
        }
        bytes += n;
    }
    Ok((bytes, workers))
}

pub fn decode_arm(
    arm: &str,
    data: &Arc<[u8]>,
    threads: usize,
    buf: &mut [u8],
    collect: Option<&mut Vec<u8>>,
) -> io::Result<(usize, usize)> {
    match arm {
        "C0_ship" => decode_with::<OpenCells>(data, threads, buf, collect),
        "C1_fwd_orig" => decode_with::<OpenFwdSotaCells>(data, threads, buf, collect),
        "A1_inplace" => decode_with::<A1InplaceCells>(data, threads, buf, collect),
        "A2_inplace_cap" => decode_with::<A2InplaceCapCells>(data, threads, buf, collect),
        "R1_parity" => decode_with::<R1ParityCells>(data, threads, buf, collect),
        "R2_parity_pat" => decode_with::<R2ParityPatCells>(data, threads, buf, collect),
        "V1_chunklong" => decode_with::<V1ChunkLongCells>(data, threads, buf, collect),
        "V2_packed32" => decode_with::<V2Packed32Cells>(data, threads, buf, collect),
        "V3_cl_privoutq" => decode_with::<V3ClPrivOutqCells>(data, threads, buf, collect),
        "V4_p32_privoutq" => decode_with::<V4P32PrivOutqCells>(data, threads, buf, collect),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown arm: {arm}"),
        )),
    }
}

/// Deterministic FNV-1a 64-bit digest + exact length (paired with SHA-256 in the Python harness).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::{KernelConfig, RescuedFwdKernel};
    use openlf_decoupled_overlaid::open_lf::Cap;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2_compress(raw: &[u8]) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args(["-9", "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        let mut stdin = child.stdin.take().unwrap();
        let out = std::thread::scope(|s| {
            let writer = s.spawn(move || {
                stdin.write_all(raw).unwrap();
            });
            let out = child.wait_with_output().unwrap();
            writer.join().unwrap();
            out
        });
        assert!(out.status.success());
        out.stdout
    }

    fn plain_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
        let n = ll.len();
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[usize::from(b)] += 1;
        }
        let mut base = [0u32; 256];
        let mut sum = 0u32;
        for i in 0..256 {
            base[i] = sum;
            sum += counts[i];
        }
        let mut tt = vec![0u32; n];
        for (i, &b) in ll.iter().enumerate() {
            let slot = base[usize::from(b)] as usize;
            base[usize::from(b)] += 1;
            tt[slot] = i as u32;
        }
        let mut out = Vec::with_capacity(n);
        let mut cur = orig_ptr as usize;
        for _ in 0..n {
            cur = tt[cur] as usize;
            out.push(ll[cur]);
        }
        out
    }

    fn column_to_records(ll: &[u8]) -> Vec<u16> {
        let mut recs = Vec::new();
        let mut i = 0;
        while i < ll.len() {
            let b = ll[i];
            let mut w = 1usize;
            i += 1;
            while i < ll.len() && ll[i] == b && w < 127 {
                w += 1;
                i += 1;
            }
            recs.push((u16::from(b) << 8) | (w as u16));
        }
        recs
    }

    #[test]
    fn direct_kernel_matches_plain_inverse_across_edge_cases() {
        // Test arbitrary synthetic columns including long words (>=16, 17..31, >=32),
        // spirals, periodic short cycles, non-injective records, and SLAB boundaries.
        let mut cases: Vec<(Vec<u8>, u32)> = Vec::new();
        // 1. Periodic short cycle
        let mut periodic = Vec::new();
        for _ in 0..200 {
            periodic.extend_from_slice(b"aaaaaabbbbbbbbccccccccdddddddd");
        }
        cases.push((periodic, 17));
        // 2. Structured text-like column with many 16..48-byte words
        let mut struct_col = Vec::new();
        let mut rng = 0x1234_5678_9abc_def0u64;
        for _ in 0..4000 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let b = (rng % 16) as u8;
            let w = if rng & 7 == 0 {
                (17 + (rng >> 8) % 60) as usize
            } else {
                (1 + (rng >> 8) % 5) as usize
            };
            for _ in 0..w {
                struct_col.push(b);
            }
        }
        let len_s = struct_col.len() as u32;
        cases.push((struct_col, len_s / 3));
        // 3. Large > 8 KiB column stressing multiple 2048-byte slab flushes & boundaries
        let mut big = Vec::new();
        for i in 0..6000u32 {
            let b = ((i * 7 + (i >> 4)) % 12) as u8;
            let w = if i % 9 == 0 { 25 } else { 3 };
            for _ in 0..w {
                big.push(b);
            }
        }
        cases.push((big, 1234));

        let configs = [
            KernelConfig::R1_PARITY,
            KernelConfig::V1_CHUNKLONG,
            KernelConfig::V2_PACKED32,
            KernelConfig::V3_CL_PRIVOUTQ,
            KernelConfig::V4_P32_PRIVOUTQ,
        ];
        for (ll, p) in &cases {
            let expected = plain_invert(ll, *p);
            let recs = column_to_records(ll);
            let mut non_inj = recs.clone();
            // Split first record of width >= 2 into two adjacent same-byte records to exercise fallback
            if let Some(pos) = non_inj.iter().position(|&r| (r & 0xFF) >= 4) {
                let r = non_inj[pos];
                let c = r & 0xFF00;
                let w = r & 0xFF;
                non_inj[pos] = c | 2;
                non_inj.insert(pos + 1, c | (w - 2));
            }
            for cfg in configs {
                let mut k = RescuedFwdKernel::default();
                for rec_slice in [&recs[..], &non_inj[..]] {
                    let mut out = Vec::new();
                    assert!(k.try_run(rec_slice, ll.len(), *p, Cap::NONE, &mut out, cfg));
                    assert_eq!(out, expected, "mismatch for cfg={cfg:?}");
                }
            }
        }
    }

    #[test]
    fn end_to_end_all_arms_and_malformed_parity() {
        // Multi-stream real bzip2 streams: repetitive Open-route, prose-like, tiny runt, runs
        let mut wiki_like = Vec::with_capacity(600_000);
        for i in 0..10_000u32 {
            wiki_like.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{}\",\"type\":\"item\",\"labels\":{{\"en\":{{\"language\":\"en\",\"value\":\"Entity {}\"}}}}}}\n",
                    100_000 + (i % 4096),
                    i % 512
                )
                .as_bytes(),
            );
        }
        let mut stream = bzip2_compress(&wiki_like);
        let mut concat = stream.clone();
        concat.extend_from_slice(&bzip2_compress(b"hello world tiny block\n"));
        concat.extend_from_slice(&bzip2_compress(&vec![b'Z'; 150_000]));

        let data: Arc<[u8]> = concat.into();
        let mut buf = vec![0u8; 1 << 16];
        let mut ref_out = Vec::new();
        decode_arm("C0_ship", &data, 1, &mut buf, Some(&mut ref_out)).unwrap();

        for &arm in ALL_ARMS {
            for threads in [1, 2] {
                let mut got = Vec::new();
                decode_arm(arm, &data, threads, &mut buf, Some(&mut got)).unwrap();
                assert_eq!(got, ref_out, "mismatch for {arm} t={threads}");
            }
        }

        // Malformed-input ErrorKind parity against C0_ship
        let mut bad_crc = stream.clone();
        let n = bad_crc.len();
        bad_crc[n - 2] ^= 0xFF;
        let mut bad_magic = stream.clone();
        bad_magic[0] = b'X';
        let trunc = stream[..stream.len() / 2].to_vec();
        stream.truncate(5);
        let malformed: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"BZ".to_vec(),
            bad_magic,
            bad_crc,
            trunc,
            stream,
        ];

        for (idx, bad) in malformed.into_iter().enumerate() {
            let arc: Arc<[u8]> = bad.into();
            for threads in [1, 2] {
                let expected = decode_arm("C0_ship", &arc, threads, &mut buf, None)
                    .map_err(|e| e.kind());
                for &arm in ALL_ARMS {
                    let got =
                        decode_arm(arm, &arc, threads, &mut buf, None).map_err(|e| e.kind());
                    assert_eq!(
                        got, expected,
                        "malformed case {idx} t={threads} arm={arm}"
                    );
                }
            }
        }
    }
}
