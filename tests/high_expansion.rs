//! Blocks that expand far, which are left compact until their bytes are asked for: the same bytes
//! as libbzip2 from every entry point and by every buffer size, and the same errors as `decode`
//! with no byte of the failing block given.

mod common;
use common::{compress, craft, oracle, Rng, Spec};
use mibz2::{BzReader, Error, ErrorKind};
use std::io::{self, BufRead, Cursor, Read};

fn extract_mibz2_error(err: io::Error) -> Error {
    assert_eq!(
        err.kind(),
        io::ErrorKind::InvalidData,
        "unexpected io kind: {err}"
    );
    *err.into_inner()
        .expect("missing inner mibz2::Error")
        .downcast::<Error>()
        .expect("inner error is not mibz2::Error")
}

fn flip_block_crc_bit(z: &[u8], block_index: usize) -> Vec<u8> {
    // Flip 1 bit inside the stored 32-bit block CRC (bits 48..80 after each 48-bit block magic).
    // For streams produced by bzip2, locate the `block_index`-th occurrence of 0x314159265359.
    const MAGIC: u64 = 0x3141_5926_5359;
    let total_bits = z.len() * 8;
    let get_bit = |i: usize| -> u64 { ((z[i >> 3] >> (7 - (i & 7))) & 1) as u64 };
    let mut seen = 0usize;
    let mut pos = 0usize;
    let mut acc = 0u64;
    let mut crc_bit = None;
    while pos < total_bits {
        acc = ((acc << 1) | get_bit(pos)) & 0xFFFF_FFFF_FFFF;
        pos += 1;
        if pos >= 48 && acc == MAGIC {
            if seen == block_index {
                crc_bit = Some(pos + 31); // LSB of 32-bit stored block CRC
                break;
            }
            seen += 1;
        }
    }
    let b = crc_bit.expect("block magic not found");
    let mut out = z.to_vec();
    out[b >> 3] ^= 1 << (7 - (b & 7));
    out
}

fn gen_varied_runs(seed: u64, target_len: usize) -> Vec<u8> {
    let mut rng = Rng(seed);
    let mut out = Vec::with_capacity(target_len);
    while out.len() < target_len {
        let len = 1 + (rng.below(4096) as usize);
        let byte = rng.below(256) as u8;
        let take = len.min(target_len - out.len());
        out.resize(out.len() + take, byte);
    }
    out
}

fn gen_sparse_mixed(target_len: usize) -> Vec<u8> {
    let text = b"fn sample(x: usize) -> usize { x.wrapping_mul(2654435761) }\n";
    let mut out = Vec::with_capacity(target_len);
    let mut i = 0usize;
    while out.len() < target_len {
        if i % 2 == 0 {
            let hole = (64 << 10).min(target_len - out.len());
            out.resize(out.len() + hole, 0);
        } else {
            let take = 1024.min(target_len - out.len());
            for j in 0..take {
                out.push(text[(i * 13 + j) % text.len()]);
            }
        }
        i += 1;
    }
    out
}

fn assert_all_apis_match(label: &str, z: &[u8], expected: &[u8]) {
    assert_eq!(oracle(z).unwrap(), expected, "{label}: oracle mismatch");

    assert_eq!(mibz2::decode(z).unwrap(), expected, "{label}: decode");
    for t in [1usize, 2, 4] {
        assert_eq!(
            mibz2::decode_parallel(z, t).unwrap(),
            expected,
            "{label}: decode_parallel T={t}"
        );
    }

    // Read::read_to_end
    let mut buf = Vec::new();
    BzReader::new(Cursor::new(z.to_vec()))
        .read_to_end(&mut buf)
        .unwrap();
    assert_eq!(buf, expected, "{label}: BzReader::new read_to_end");
    for t in [1usize, 2, 4] {
        let mut buf = Vec::new();
        BzReader::parallel(Cursor::new(z.to_vec()), t)
            .read_to_end(&mut buf)
            .unwrap();
        assert_eq!(
            buf, expected,
            "{label}: BzReader::parallel({t}) read_to_end"
        );
    }

    // Read::read with 64 KiB buffer
    let mut buf = Vec::new();
    let mut chunk = vec![0u8; 64 << 10];
    let mut r = BzReader::new(Cursor::new(z.to_vec()));
    loop {
        let n = r.read(&mut chunk).unwrap();
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    assert_eq!(buf, expected, "{label}: BzReader::new read(64K)");
    for t in [1usize, 2, 4] {
        let mut buf = Vec::new();
        let mut r = BzReader::parallel(Cursor::new(z.to_vec()), t);
        loop {
            let n = r.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        assert_eq!(buf, expected, "{label}: BzReader::parallel({t}) read(64K)");
    }

    // BufRead::fill_buf / consume
    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.to_vec()))),
        ("par1", BzReader::parallel(Cursor::new(z.to_vec()), 1)),
        ("par2", BzReader::parallel(Cursor::new(z.to_vec()), 2)),
        ("par4", BzReader::parallel(Cursor::new(z.to_vec()), 4)),
    ] {
        let mut buf = Vec::new();
        loop {
            let b = r.fill_buf().unwrap();
            if b.is_empty() {
                break;
            }
            let n = b.len();
            buf.extend_from_slice(b);
            r.consume(n);
        }
        assert_eq!(buf, expected, "{label}: {name} fill_buf/consume");
    }
}

#[test]
fn high_expansion_exact_byte_parity_all_apis() {
    let single_onebyte = vec![0x41u8; 2 << 20];
    let z_onebyte = compress(&single_onebyte, 9);
    assert_all_apis_match("single_onebyte_2m", &z_onebyte, &single_onebyte);

    let varied_runs = gen_varied_runs(0x5EED_1234, 2 << 20);
    let z_runs = compress(&varied_runs, 9);
    assert_all_apis_match("single_varied_runs_2m", &z_runs, &varied_runs);

    // Level-1 (100k blocks) with 2.5 MiB varied runs -> multiple high-expansion blocks.
    let multi_runs = gen_varied_runs(0xCAFE_BABE, (2 << 20) + (512 << 10));
    let z_multi_runs = compress(&multi_runs, 1);
    assert_all_apis_match("multi_block_runs_l1", &z_multi_runs, &multi_runs);

    // Sparse mixed text + 64 KiB zero holes across multiple blocks.
    let sparse = gen_sparse_mixed(3 << 20);
    let z_sparse = compress(&sparse, 1);
    assert_all_apis_match("sparse_mixed_3m_l1", &z_sparse, &sparse);

    // Multi-stream concatenated high-expansion + normal text + high-expansion.
    let text = "ordinary text line for boundary check\n".repeat(4_000);
    let mut concat_raw = single_onebyte[..1 << 20].to_vec();
    concat_raw.extend_from_slice(text.as_bytes());
    concat_raw.extend_from_slice(&varied_runs[..1 << 20]);
    let mut z_concat = compress(&single_onebyte[..1 << 20], 9);
    z_concat.extend_from_slice(&compress(text.as_bytes(), 1));
    z_concat.extend_from_slice(&compress(&varied_runs[..1 << 20], 9));
    assert_all_apis_match("concat_highexp_text_highexp", &z_concat, &concat_raw);
}

#[test]
fn buffer_size_sweep_and_interleaved_bufread() {
    let raw = gen_sparse_mixed((1 << 20) + (256 << 10));
    let z = compress(&raw, 9);
    assert_eq!(oracle(&z).unwrap(), raw);

    for cap in [1usize, 7, 64, 4096, 65_536, 4 << 20] {
        for (name, mut r) in [
            ("seq", BzReader::new(Cursor::new(z.clone()))),
            ("par2", BzReader::parallel(Cursor::new(z.clone()), 2)),
        ] {
            let mut got = Vec::with_capacity(raw.len());
            let mut buf = vec![0u8; cap];
            loop {
                let n = r.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
            }
            assert_eq!(got, raw, "{name} cap={cap}");
        }
    }

    // Interleaved fill_buf/consume + read + read_to_end.
    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.clone()))),
        ("par1", BzReader::parallel(Cursor::new(z.clone()), 1)),
        ("par4", BzReader::parallel(Cursor::new(z.clone()), 4)),
    ] {
        let mut got = Vec::new();
        let b1 = r.fill_buf().unwrap();
        assert!(!b1.is_empty(), "{name}: first fill_buf empty");
        let take1 = 19.min(b1.len());
        got.extend_from_slice(&b1[..take1]);
        r.consume(take1);

        let mut mid = [0u8; 777];
        let n_mid = r.read(&mut mid).unwrap();
        got.extend_from_slice(&mid[..n_mid]);

        let b2 = r.fill_buf().unwrap();
        let take2 = 4097.min(b2.len());
        got.extend_from_slice(&b2[..take2]);
        r.consume(take2);

        r.read_to_end(&mut got).unwrap();
        assert_eq!(got, raw, "{name}: interleaved");
    }
}

#[test]
fn bad_crc_high_expansion_delivers_zero_bytes() {
    let raw = vec![0x5Au8; 2 << 20];
    let z = flip_block_crc_bit(&compress(&raw, 9), 0);
    assert!(oracle(&z).is_err());

    let want = mibz2::decode(&z).unwrap_err();
    assert!(
        matches!(want.kind, ErrorKind::BlockCrc { .. }),
        "got {want}"
    );
    assert_eq!(want.block, Some(0));

    for t in [1usize, 2, 4] {
        let got = mibz2::decode_parallel(&z, t).unwrap_err();
        assert_eq!(got, want, "decode_parallel T={t}");
    }

    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.clone()))),
        ("par2", BzReader::parallel(Cursor::new(z.clone()), 2)),
        ("par4", BzReader::parallel(Cursor::new(z.clone()), 4)),
    ] {
        let mut out = Vec::new();
        let err = extract_mibz2_error(r.read_to_end(&mut out).unwrap_err());
        assert_eq!(err, want, "{name}: read_to_end error");
        assert!(
            out.is_empty(),
            "{name}: leaked {} bytes before BlockCrc",
            out.len()
        );
    }

    // Small-buffer read loop must also deliver 0 bytes before returning BlockCrc.
    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.clone()))),
        ("par2", BzReader::parallel(Cursor::new(z.clone()), 2)),
        ("par4", BzReader::parallel(Cursor::new(z.clone()), 4)),
    ] {
        let mut buf = [0u8; 64];
        let err = extract_mibz2_error(r.read(&mut buf).unwrap_err());
        assert_eq!(err, want, "{name}: read error");
    }
}

#[test]
fn good_high_expansion_then_bad_high_expansion_keeps_prefix_only() {
    let good = vec![0x33u8; 1 << 20];
    let bad = vec![0x77u8; 1 << 20];
    let mut z = compress(&good, 9);
    let bad_z = flip_block_crc_bit(&compress(&bad, 9), 0);
    z.extend_from_slice(&bad_z);

    let want = mibz2::decode(&z).unwrap_err();
    assert!(
        matches!(want.kind, ErrorKind::BlockCrc { .. }),
        "got {want}"
    );
    assert_eq!(want.block, Some(1));

    for t in [1usize, 2, 4] {
        let got = mibz2::decode_parallel(&z, t).unwrap_err();
        assert_eq!(got, want, "decode_parallel T={t}");
    }

    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.clone()))),
        ("par2", BzReader::parallel(Cursor::new(z.clone()), 2)),
        ("par4", BzReader::parallel(Cursor::new(z.clone()), 4)),
    ] {
        let mut out = Vec::new();
        let err = extract_mibz2_error(r.read_to_end(&mut out).unwrap_err());
        assert_eq!(err, want, "{name}: error mismatch");
        assert_eq!(
            out, good,
            "{name}: must deliver exact good block 0 and 0 bytes of block 1"
        );
    }
}

#[test]
fn run_unfinished_high_expansion_delivers_zero_bytes() {
    // All-0xFF last column of length 5*2000 + 4 = 10_004:
    // inverted bytes are [0xFF; 10_004], so 2000 runs of (4 + 255 = 259) bytes -> 518_004 bytes
    // (> 2x raw and >= 256 KiB -> triggers deferred high-expansion path), ending on 4x 0xFF
    // with no count byte (RunUnfinished).
    let ll = vec![0xFFu8; 5 * 2000 + 4];
    let spec = Spec::of(ll, 0);
    let z = craft(9, &[spec], None);
    assert!(oracle(&z).is_err(), "oracle must reject RunUnfinished");

    let want = mibz2::decode(&z).unwrap_err();
    assert_eq!(want.kind, ErrorKind::RunUnfinished, "got {want}");
    assert_eq!(want.block, Some(0));

    for t in [1usize, 2, 4] {
        let got = mibz2::decode_parallel(&z, t).unwrap_err();
        assert_eq!(got, want, "decode_parallel T={t}");
    }

    for (name, mut r) in [
        ("seq", BzReader::new(Cursor::new(z.clone()))),
        ("par2", BzReader::parallel(Cursor::new(z.clone()), 2)),
        ("par4", BzReader::parallel(Cursor::new(z.clone()), 4)),
    ] {
        let mut out = Vec::new();
        let err = extract_mibz2_error(r.read_to_end(&mut out).unwrap_err());
        assert_eq!(err, want, "{name}: error mismatch");
        assert!(
            out.is_empty(),
            "{name}: leaked {} bytes before RunUnfinished",
            out.len()
        );
    }
}
