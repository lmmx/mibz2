//! Verification tests for the `project-rle1-crc-direct-i9` physical qualification overlay.
//! Exercises `carried`, `lifetime`, and `project` arms on real repo corpora, verifies
//! `invert_projected` route activation (returning exact `Status::Ready` edits, length, and CRC),
//! and verifies exact malformed-input `ErrorKind`/block/bit parity.
#![forbid(unsafe_code)]

use crate::{configure_project_arm, decode_parallel, ErrorKind};

#[test]
fn all_three_modes_match_on_guard_corpora() {
    let files = [
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "research/pooled-division/corpora/random.bz2",
        "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    ];
    for path in files {
        let Ok(data) = std::fs::read(path) else {
            continue;
        };
        configure_project_arm("carried");
        let carried = decode_parallel(&data, 10).expect("carried decode");
        configure_project_arm("lifetime");
        let lifetime = decode_parallel(&data, 10).expect("lifetime decode");
        configure_project_arm("project");
        let projected = decode_parallel(&data, 10).expect("project decode");
        assert_eq!(carried, lifetime, "lifetime mismatch on {path}");
        assert_eq!(carried, projected, "project mismatch on {path}");
        let mut serial = Vec::new();
        std::io::Read::read_to_end(&mut crate::BzReader::new(&data[..]), &mut serial).unwrap();
        assert_eq!(projected, serial, "serial mismatch on {path}");
    }
    configure_project_arm("project");
}

#[test]
fn invert_projected_activates_on_real_open_block() {
    let path = "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2";
    let Ok(data) = std::fs::read(path) else {
        return;
    };
    let k = crate::Kernels::detect();
    assert!(data.len() >= 4 && &data[..3] == b"BZh");
    let level = u32::from(data[3] - b'0');
    let mut br = crate::bits::Bits::at(&data, 32);
    let mut scan = crate::block::ScanScratch::default();
    let mut syms = crate::block::SymBuf::default();
    let mut runs = crate::runs::Runs::default();
    let mut open = crate::open::OpenCells::default();
    let mut out_proj = Vec::new();
    let mut edits_proj = Vec::new();
    let mut out_plain = Vec::new();
    let mut edits_plain = Vec::new();
    let mut projected_blocks = 0usize;

    while let (crate::block::CompactItem::Block(b), _) =
        crate::block::read_item_compact_with_scratch(&mut br, level, syms, &mut scan).unwrap()
    {
        if crate::runs::takes_runs_compact(&b) {
            let n = crate::runs::front_compact(&b, &mut runs, k).unwrap();
            out_proj.clear();
            let (ok_p, ready) =
                open.invert_projected(&runs, n, b.orig_ptr, &mut out_proj, k, &mut edits_proj);
            assert!(ok_p);
            assert_eq!(out_proj.len(), n);
            out_plain.clear();
            assert!(crate::bwt::InverseBwt::invert_runs(
                &mut open,
                &runs,
                n,
                b.orig_ptr,
                &mut out_plain,
                k,
            ));
            assert_eq!(out_proj, out_plain);
            let want_len = crate::rle::plan(&out_plain, &mut edits_plain, k).unwrap();
            let mut decoded = Vec::new();
            crate::rle::unrle_scalar(&out_plain, &mut decoded, 0).unwrap();
            let want_crc = crate::crc::crc32(&decoded, k);
            if let Some((len, sum)) = ready {
                projected_blocks += 1;
                assert_eq!(len, want_len);
                assert_eq!(sum, want_crc);
                assert_eq!(sum, b.crc);
                assert_eq!(edits_proj, edits_plain);
            }
        }
        syms = b.syms;
    }
    assert!(
        projected_blocks > 0,
        "expected invert_projected to return Status::Ready on at least one real Open block"
    );
}

#[test]
fn malformed_errors_match_serial_across_modes() {
    let path = "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2";
    let Ok(good) = std::fs::read(path) else {
        return;
    };
    let truncated = good[..good.len() / 2].to_vec();
    let mut bad_crc = good.clone();
    // Flip a bit in the first block's stored CRC (bytes 10..14).
    bad_crc[11] ^= 0x01;
    let mut trailing = good.clone();
    trailing.extend_from_slice(b"JUNK");
    let bad_magic = b"BZz9".to_vec();

    for (name, input) in [
        ("truncated", &truncated[..]),
        ("bad_crc", &bad_crc[..]),
        ("trailing", &trailing[..]),
        ("bad_magic", &bad_magic[..]),
    ] {
        let mut serial_buf = Vec::new();
        let serial_err = std::io::Read::read_to_end(
            &mut crate::BzReader::new(input),
            &mut serial_buf,
        )
        .expect_err(name);
        let serial_inner = serial_err
            .into_inner()
            .expect("io error wraps mibz2::Error")
            .downcast::<crate::Error>()
            .expect("downcast mibz2::Error");
        for mode in ["carried", "lifetime", "project"] {
            configure_project_arm(mode);
            let err = decode_parallel(input, 10).expect_err(name);
            assert_eq!(err.kind, serial_inner.kind, "{name} kind under {mode}");
            assert_eq!(err.block, serial_inner.block, "{name} block under {mode}");
            assert_eq!(err.bit, serial_inner.bit, "{name} bit under {mode}");
        }
    }
    configure_project_arm("project");
    assert!(matches!(
        decode_parallel(&bad_magic, 10).unwrap_err().kind,
        ErrorKind::NotBz2
    ));
    assert!(matches!(
        decode_parallel(&bad_crc, 10).unwrap_err().kind,
        ErrorKind::BlockCrc { .. }
    ));
}
