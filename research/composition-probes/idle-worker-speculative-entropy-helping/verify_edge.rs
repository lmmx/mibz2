//! Exhaustive pre-timing exactness, adversarial false-magic, mixed-level multistream,
//! and malformed-input parity verifier for IdleHelp (H1s, H1r, H2s, H2r, H2e).
//! Zero unsafe code (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use mibz2::{
    block::{BLOCK_MAGIC, END_MAGIC},
    idle_help::{self, HelpConfig, HelpMode},
    BzReader, Error, ErrorKind, Kernels,
};
use std::io::{Cursor, Read};

fn bz_reference(data: &[u8]) -> (Vec<u8>, Result<(), ErrorKind>) {
    let mut rdr = BzReader::new(Cursor::new(data));
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match rdr.read(&mut buf) {
            Ok(0) => return (out, Ok(())),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) => {
                let kind = e
                    .get_ref()
                    .and_then(|inner| inner.downcast_ref::<Error>())
                    .map(|me| me.kind.clone())
                    .unwrap_or_else(|| ErrorKind::Internal(e.to_string()));
                return (out, Err(kind));
            }
        }
    }
}

fn run_idle_help(
    data: &[u8],
    mode: HelpMode,
    reader_mode: bool,
    trigger: usize,
    workers: usize,
    chunk_bytes: usize,
) -> (Vec<u8>, Result<idle_help::HelpStats, ErrorKind>) {
    let k = Kernels::detect();
    let mut cfg = HelpConfig::default_for(mode, workers, workers * 4);
    cfg.trigger_jobs_le = trigger;
    cfg.read_chunk_bytes = chunk_bytes;
    cfg.discover_batch_bytes = 32 << 10; // stress fine-grained discovery on small streams
    let mut out = Vec::new();
    let res = if reader_mode {
        idle_help::decode_reader_into(Cursor::new(data.to_vec()), cfg, k, |b| {
            out.extend_from_slice(b)
        })
    } else {
        idle_help::decode_slice_into(data, cfg, k, |b| out.extend_from_slice(b))
    };
    (out, res.map_err(|e| e.kind))
}

/// Bit-level writer to craft exact adversarial streams with embedded false BLOCK_MAGICs.
struct BitWriter {
    buf: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            acc: 0,
            bits: 0,
        }
    }
    fn put(&mut self, val: u64, n: u32) {
        if n == 0 {
            return;
        }
        let mask = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.acc = (self.acc << n) | (val & mask);
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.buf.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.buf.push((self.acc << (8 - self.bits)) as u8);
        }
        self.buf
    }
}

/// Verify `find_block_magics_fast` finds every single BLOCK_MAGIC at every bit offset 0..8
/// across a synthetic buffer containing magics at all 8 alignments + stride boundaries.
fn test_magic_finder_exhaustive() {
    let mut bw = BitWriter::new();
    let mut expected = Vec::new();
    let mut pos = 0u64;
    // Plant 64 magics covering all 32 bit offsets mod 32 and various gaps
    for offset in 0..32u64 {
        let pad = 7 + offset;
        bw.put(0xAAAA_AAAA, pad as u32);
        pos += pad;
        expected.push(pos);
        bw.put(BLOCK_MAGIC, 48);
        pos += 48;
        // Also plant an END_MAGIC that MUST NOT be reported
        bw.put(END_MAGIC, 48);
        pos += 48;
    }
    bw.put(0, 64);
    let data = bw.finish();

    // Full-range scan
    let mut found_all = Vec::new();
    idle_help::find_block_magics_fast(&data, 0, data.len(), &mut found_all);
    assert_eq!(found_all, expected, "full-range magic finder mismatch");

    // Incremental 12-byte chunked scan (stride-4 aligned batches)
    let mut found_inc = Vec::new();
    let mut cur = 0usize;
    while cur < data.len() {
        let next = (cur + 12).min(data.len());
        idle_help::find_block_magics_fast(&data, cur, next, &mut found_inc);
        cur = next;
    }
    assert_eq!(found_inc, expected, "incremental magic finder mismatch");
    println!(
        "PASS magic_finder_exhaustive: {}/{} magics across all 32 bit offsets (0 END_MAGIC leaks)",
        found_all.len(),
        expected.len()
    );
}

fn check_stream_all_arms(name: &str, data: &[u8], expect_ok: bool) {
    let (ref_bytes, ref_res) = bz_reference(data);
    assert_eq!(
        ref_res.is_ok(),
        expect_ok,
        "reference expectation mismatch on {name}: got {ref_res:?}"
    );
    for &w in &[1usize, 2, 4, 8] {
        for &(mode, reader, trig, tag) in &[
            (HelpMode::ScanOnly, false, 0, "H1s"),
            (HelpMode::ScanOnly, true, 0, "H1r"),
            (HelpMode::TwoStage, false, 0, "H2s"),
            (HelpMode::TwoStage, true, 0, "H2r"),
            (HelpMode::TwoStage, true, 1, "H2e"),
        ] {
            let (got_bytes, got_res) = run_idle_help(data, mode, reader, trig, w, 64 << 10);
            assert_eq!(
                got_bytes, ref_bytes,
                "prefix/output byte mismatch on {name} ({tag} w={w}): got {} vs ref {} bytes",
                got_bytes.len(),
                ref_bytes.len()
            );
            assert_eq!(
                got_res.as_ref().map(|_| ()),
                ref_res.as_ref().map(|_| ()),
                "ErrorKind mismatch on {name} ({tag} w={w}): got {:?} vs ref {:?}",
                got_res.as_ref().err(),
                ref_res.as_ref().err()
            );
        }
    }
}

/// Craft a valid multi-block bzip2 stream with false BLOCK_MAGICs embedded inside payload bytes
/// at all 8 bit alignments by compressing a raw payload via Python bz2 or copying real blocks
/// + checking false-magic injection on a real Wikidata slice.
fn main() {
    #[cfg(overlay)]
    {
        mibz2::configure(true);
    }

    let args: Vec<String> = std::env::args().collect();
    let corpus_dir = &args[1]; // directory with generated test .bz2 fixtures

    test_magic_finder_exhaustive();

    let valid_files = [
        "mixed_levels.bz2",
        "single_byte.bz2",
        "runs_stress.bz2",
        "random_3mb.bz2",
        "alpha258.bz2",
        "false_magic_payload.bz2",
        "multistream_4x.bz2",
    ];
    for f in valid_files {
        let p = format!("{corpus_dir}/{f}");
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {p}: {e}"));
        check_stream_all_arms(f, &data, true);
        println!("PASS valid fixture: {f} ({} B compressed)", data.len());
    }

    // Check false_magic_payload specifically for 0 wasted BWT decodes across H2s/H2r/H2e
    {
        let p = format!("{corpus_dir}/false_magic_payload.bz2");
        let data = std::fs::read(&p).unwrap();
        let (ref_bytes, _) = bz_reference(&data);
        for &(reader, trig, tag) in &[(false, 0, "H2s"), (true, 0, "H2r"), (true, 1, "H2e")] {
            let (got, res) = run_idle_help(&data, HelpMode::TwoStage, reader, trig, 4, 64 << 10);
            let st = res.expect("false_magic_payload must succeed");
            assert_eq!(got, ref_bytes);
            assert_eq!(
                st.false_bwt_wasted, 0,
                "{tag} wasted {} BWT decodes on false_magic_payload",
                st.false_bwt_wasted
            );
            println!(
                "PASS false_magic_audit ({tag}): mhits={} pref_rej={} end_rej={} false_bwt_wasted={}",
                st.magic_hits, st.prefilter_rejected, st.endcert_rejected, st.false_bwt_wasted
            );
        }
    }

    // Malformed-input parity suite (exact ErrorKind + exact prefix bytes delivered before error!)
    let bad_base = std::fs::read(format!("{corpus_dir}/mixed_levels.bz2")).unwrap();
    let mut malformed: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), vec![]),
        ("non_bz2".into(), b"hello world not bz2".to_vec()),
        ("bad_level_0".into(), b"BZh012345678".to_vec()),
        ("trunc_hdr_2".into(), bad_base[..2].to_vec()),
        ("trunc_hdr_8".into(), bad_base[..8].to_vec()),
        ("trunc_mid_block0".into(), bad_base[..bad_base.len() / 6].to_vec()),
        ("trunc_mid_block1".into(), bad_base[..bad_base.len() / 2].to_vec()),
        ("trunc_near_end".into(), bad_base[..bad_base.len() - 5].to_vec()),
        ("trunc_1b_before_end".into(), bad_base[..bad_base.len() - 1].to_vec()),
        ("trailing_garbage".into(), {
            let mut v = bad_base.clone();
            v.extend_from_slice(b"GARBAGE");
            v
        }),
    ];
    // Corrupt stored CRC of block 0 (flip byte 11) -> delivers 0 bytes then BadBlockCrc
    {
        let mut v = bad_base.clone();
        v[11] ^= 0x55;
        malformed.push(("bad_block0_crc".into(), v));
    }
    // Corrupt payload byte deep in stream -> tests mid-stream BadBlockCrc / BadCode with exact prefix delivery!
    {
        let mut v = bad_base.clone();
        let mid = v.len() * 2 / 3;
        v[mid] ^= 0xFF;
        malformed.push(("corrupt_payload_mid".into(), v));
    }
    // Corrupt final stream CRC (last byte) -> delivers ALL blocks then StreamCrc!
    {
        let mut v = bad_base.clone();
        let last = v.len() - 1;
        v[last] ^= 0x01;
        malformed.push(("bad_stream_crc".into(), v));
    }
    // Flip randomised bit of block 0 (byte 14, MSB) -> Randomised
    {
        let mut v = bad_base.clone();
        v[14] ^= 0x80;
        malformed.push(("randomised_bit".into(), v));
    }
    // Corrupt a block magic in stream 2 -> BadBlockMagic after exact stream 1 prefix!
    {
        let mut v = bad_base.clone();
        // Find second "BZh" header and corrupt magic right after it
        if let Some(pos) = v[4..].windows(3).position(|w| w == b"BZh") {
            let p = pos + 4 + 4 + 1;
            if p < v.len() {
                v[p] ^= 0xFF;
                malformed.push(("corrupt_second_stream_magic".into(), v));
            }
        }
    }

    for (name, bytes) in &malformed {
        check_stream_all_arms(name, bytes, false);
        println!("PASS malformed parity: {name}");
    }
    println!(
        "ALL EDGE & MALFORMED GATES PASSED: valid={} malformed={} (20 arm x worker combos each)",
        valid_files.len(),
        malformed.len()
    );
}
