//! Targeted safety and exactness unit tests for `followup/program.rs`, construction-state
//! survival rollback, `[u8; 4112]` direct spelling window boundaries, and disconnected-cycle
//! cancellation under `Q2` and `Q3`.
#![forbid(unsafe_code)]

use super::*;
use crate::bwt::InverseBwt;
use crate::placed::contiguous::{decode_whole, try_decode_into};
use crate::runs::Runs;
use crate::{decode_parallel, Kernels};

fn encode_u16s(codes: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(codes.len() * 2);
    for &c in codes {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out
}

fn base_dict() -> (Vec<[u8; INLINE]>, Vec<u8>, Vec<u8>) {
    let mut slots = vec![[0u8; INLINE]; 256];
    for (b, s) in slots.iter_mut().enumerate() {
        s[0] = b as u8;
    }
    let widths = vec![1u8; 256];
    (slots, widths, Vec::new())
}

#[test]
fn spell_page_fast_256_max16_and_zero_len_and_longs() {
    let (mut slots, mut widths, mut long) = base_dict();
    // Code 256: length 16 exact
    slots.push(*b"0123456789ABCDEF");
    widths.push(16);
    // Code 257: length 0 (count-only edited word whose count was 0)
    slots.push([0u8; INLINE]);
    widths.push(0);
    // Code 258: LONG len 17
    let w17 = b"seventeen_bytes!!";
    let s0 = long.len() as u32;
    long.extend_from_slice(w17);
    slots.push(crate::open::long_slot(s0, long.len() as u32));
    widths.push(LONG);
    // Code 259: LONG len 32
    let w32 = b"0123456789abcdef0123456789ABCDEF";
    let s1 = long.len() as u32;
    long.extend_from_slice(w32);
    slots.push(crate::open::long_slot(s1, long.len() as u32));
    widths.push(LONG);
    // Code 260: LONG len 64
    let w64: Vec<u8> = (0..64u8).map(|i| b'a' + (i % 26)).collect();
    let s2 = long.len() as u32;
    long.extend_from_slice(&w64);
    slots.push(crate::open::long_slot(s2, long.len() as u32));
    widths.push(LONG);
    // Code 261: LONG len 70_000 (cold >64 path)
    let w70k: Vec<u8> = (0..70_000usize).map(|i| (i % 251) as u8).collect();
    let s3 = long.len() as u32;
    long.extend_from_slice(&w70k);
    slots.push(crate::open::long_slot(s3, long.len() as u32));
    widths.push(LONG);

    // Case 1: 256 codes all of length 16 -> exact 4096 bytes inside WIN_LEN=4112
    let page256 = encode_u16s(&[256u16; 256]);
    let mut dst = vec![0xAAu8; 4112];
    let wrote = spell_page_fast(&page256, &mut dst, &slots, &widths, &long).unwrap();
    assert_eq!(wrote, 4096);
    assert_eq!(&dst[..4096], b"0123456789ABCDEF".repeat(256).as_slice());

    // Case 2: exact 4096-byte destination (< WIN_LEN, exercises tail loop)
    let mut dst_exact = vec![0x55u8; 4096];
    let wrote2 = spell_page_fast(&page256, &mut dst_exact, &slots, &widths, &long).unwrap();
    assert_eq!(wrote2, 4096);
    assert_eq!(dst_exact, &dst[..4096]);

    // Case 3: too-small destination must return None, never panic
    let mut dst_short = vec![0u8; 4095];
    assert!(spell_page_fast(&page256, &mut dst_short, &slots, &widths, &long).is_none());

    // Case 4: mix of literals, 0-length, len-16, and LONGs (17, 32, 64, 70_000)
    let mut codes = Vec::new();
    let mut expect = Vec::new();
    for i in 0..200u16 {
        let c = match i % 10 {
            0 => b'x' as u16,
            1 => 257,
            2 => 256,
            3 => 258,
            4 => 259,
            5 => 260,
            6 => b'y' as u16,
            7 => b'z' as u16,
            8 => 257,
            _ => if i == 199 { 261 } else { b'q' as u16 },
        };
        codes.push(c);
        match c {
            256 => expect.extend_from_slice(b"0123456789ABCDEF"),
            257 => {}
            258 => expect.extend_from_slice(w17),
            259 => expect.extend_from_slice(w32),
            260 => expect.extend_from_slice(&w64),
            261 => expect.extend_from_slice(&w70k),
            lit => expect.push(lit as u8),
        }
    }
    let page_mix = encode_u16s(&codes);
    let mut dst_mix = vec![0u8; expect.len() + 8192];
    let wrote_mix = spell_page_fast(&page_mix, &mut dst_mix, &slots, &widths, &long).unwrap();
    assert_eq!(wrote_mix, expect.len());
    assert_eq!(&dst_mix[..wrote_mix], expect.as_slice());

    // Same mixed page into exact-length destination (exercises LONG crossing WIN_LEN boundary)
    let mut dst_tight = vec![0u8; expect.len()];
    let wrote_tight = spell_page_fast(&page_mix, &mut dst_tight, &slots, &widths, &long).unwrap();
    assert_eq!(wrote_tight, expect.len());
    assert_eq!(dst_tight, expect);
}

#[test]
fn rollback_leaves_kernel_pristine_for_open_walk() {
    // Build a block with >4096 RLE1 hits or cyclic seam so edited_length/record declines,
    // and verify that plan_invert falls back to the already-constructed Open graph cleanly.
    let mut col = Vec::with_capacity(90_000);
    for i in 0..90_000usize {
        col.push(match i % 11 {
            0..=4 => b'A',
            5..=8 => b'B',
            _ => b'C' + ((i / 11) % 5) as u8,
        });
    }
    let runs = Runs::of_column(&col);
    let mut reference = crate::bwt::Segmented::default();
    let mut expected = Vec::new();
    assert!(reference.invert_runs(&runs, col.len(), 7, &mut expected, Kernels::detect()));

    let mut open = crate::open::OpenCells::default();
    let mut work = Vec::new();
    let mut pre = Vec::new();
    let mut prog = Program::default();
    let mut local = LocalTour::default();
    let res = open.plan_invert(
        &runs,
        col.len(),
        7,
        &mut work,
        &mut pre,
        &mut prog,
        &mut local,
        Kernels::detect(),
        |_len| None,
    );
    match res {
        crate::open::PlanOutcome::Materialized => {
            assert_eq!(pre, expected);
        }
        crate::open::PlanOutcome::Deferred(_) => {
            // If accepted, spelling it must match RLE1-expanded expected bytes
            let mut rle_runs = Vec::new();
            let expanded_len = crate::rle::plan(&expected, &mut rle_runs, Kernels::detect()).unwrap();
            let mut out = vec![0u8; expanded_len];
            let got_crc = prog.finish_borrowed(open.kernel_ref(), &pre, &mut out, Kernels::detect()).unwrap();
            let mut exp_out = expected.clone();
            let mut stage = Vec::new();
            crate::rle::unrle_in_place(&mut exp_out, &mut rle_runs, &mut stage, Kernels::detect());
            assert_eq!(out, exp_out);
            assert_eq!(got_crc, !crate::crc::update_with(!0, &exp_out, Kernels::detect()));
        }
        other => panic!("unexpected outcome: {other:?}"),
    }
}

#[test]
fn periodic_disconnected_cycle_and_multi_epoch_exact() {
    // Periodic input creates disconnected BWT cycles and exercises fallback/cancellation.
    let mut raw = b"ab".repeat(50_000);
    raw.extend_from_slice(&b"xyz1234567890".repeat(12_000));
    let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
    std::io::Write::write_all(&mut enc, &raw).unwrap();
    let bz = enc.finish().unwrap();

    let ref_out = decode_parallel(&bz, 2).unwrap();
    assert_eq!(ref_out, raw);

    let mut dst = vec![0u8; raw.len()];
    for w in [1, 2, 4] {
        if let Some(n) = try_decode_into(&bz, &mut dst, w) {
            assert_eq!(n, raw.len());
            assert_eq!(&dst[..n], raw.as_slice());
        }
        let (out, _) = decode_whole(&bz, 2, w).unwrap();
        assert_eq!(out, raw);
    }
}
