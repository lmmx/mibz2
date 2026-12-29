//! Direct, refusal and whole-result parity tests on the staged decoder.
use super::*;
use crate::placed::tests::bzip2;

fn noise(n: usize, mut x: u32) -> Vec<u8> {
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

fn parity(z: &[u8], threads: usize, limit: usize) -> Option<usize> {
    let expected = crate::decode_parallel(z, threads);
    let measured = probe(z, threads, threads, limit);
    let width = measured.as_ref().ok().map(|v| v.1);
    assert!(
        measured.map(|v| v.0) == expected,
        "speculation changed output or error"
    );
    assert!(
        guarded(z, threads).map(|v| v.0) == expected,
        "guard changed output or error"
    );
    width
}

#[test]
fn geometry_ignores_no_bad_offset_and_charges_local_spans() {
    let mut data = vec![0; 400_000];
    data[..4].copy_from_slice(b"BZh9");
    data[96..100].copy_from_slice(b"BZh1");
    let z = &data;
    // First is a singleton member, second a full level-1 block.
    let pair = budget(z, &[32, 800], &[9, 1], 10).unwrap();
    assert_eq!(pair.capacity, 4 * 96 + PER_BLOCK.div_ceil(9));
    assert_eq!(pair.workers, 2);
    let split = budget(z, &[32, 799, 800], &[9, 9, 1], 0).unwrap();
    assert_eq!(split.capacity, 24 * (96 + 1) + PER_BLOCK.div_ceil(9));
    assert_eq!(split.workers, 1);
    assert!(budget(z, &[], &[], 10).is_none());
    assert!(budget(z, &[32, 32], &[9, 1], 5).is_none());
    assert!(budget(z, &[32, 31], &[9, 1], 5).is_none());
    assert!(budget(z, &[32, u64::MAX], &[9, 1], 5).is_none());
    assert!(budget(z, &[32], &[], 1).is_none());
    for l in [0, 10, u32::MAX] {
        assert!(budget(z, &[32], &[l], 1).is_none());
    }
    let many = vec![32; MAX_BLOCKS + 1];
    assert!(budget(z, &many, &vec![9; many.len()], 1).is_none());
}

#[test]
fn dispatched_width_is_bounded_by_useful_work_and_request() {
    let bits: Vec<_> = (0..10).map(|i| (40_000 * 8 * i) as u64).collect();
    let sparse = vec![0; 400_000];
    let dense = vec![0; 2_000_000];
    for n in [0, 1, 3, 8, 9, 10, 11, 20, usize::MAX] {
        assert_eq!(
            budget(&sparse, &bits, &[9; 10], n).unwrap().workers,
            n.clamp(1, 10)
        );
        assert_eq!(
            budget(&dense, &bits, &[9; 10], n).unwrap().workers,
            n.clamp(1, 8)
        );
    }
}

#[test]
fn accepted_level_transitions_and_limit_refusal() {
    let mut z = Vec::new();
    let mut raw = Vec::new();
    for level in 1..=9 {
        let data = noise(10_000 + 1_777 * level, 581320 + level as u32);
        z.extend(bzip2(&data, &format!("-{level}")));
        raw.extend(data);
        z.extend(bzip2(&[], "-1"));
    }
    let (blocks, cap, workers) = projected(&z, 10).unwrap();
    assert_eq!((blocks, workers), (9, 8));
    assert!(cap >= raw.len());
    // a hard limit refuses only an output that does not fit, wherever the estimate lies
    assert_eq!(parity(&z, 10, raw.len() - 1), Some(0));
    assert_eq!(parity(&z, 10, raw.len()), Some(workers));
    for w in [1, 4, 10, 20] {
        let (out, width) = attempt_budget(&z, w, cap).unwrap();
        assert_eq!(width, w.min(workers));
        assert!(out == raw);
        assert_eq!(parity(&z, w, cap), Some(width));
    }
}

#[test]
fn refuse_after_writing_a_prefix_and_on_late_checksum_damage() {
    let good = bzip2(&noise(75_000, 32405), "-1");
    let mut z = good.repeat(4);
    assert!(attempt_budget(&z, 3, MAX_OUTPUT).is_some());
    // The prefix is larger than any task window at a single worker
    // once repeated, and the last block will not fit its estimate: the
    // destination grows for it, or, under a hard limit, the attempt is
    // refused whole after writing the prefix.
    let mut short = good.repeat(25);
    short.extend(bzip2(&vec![23; 4 << 20], "-9"));
    assert_eq!(parity(&short, 1, MAX_OUTPUT), Some(1));
    assert_eq!(parity(&short, 1, 25 * 75_000 + (4 << 20) - 1), Some(0));
    let n = z.len();
    z[n - 2] ^= 0x80;
    assert!(attempt_budget(&z, 4, MAX_OUTPUT).is_none());
    assert_eq!(parity(&z, 4, MAX_OUTPUT), None);
    z[n - 2] ^= 0x80;
    z[good.len() * 3 + 10] ^= 0x80;
    assert_eq!(parity(&z, 4, MAX_OUTPUT), None);
}

#[test]
fn empty_dense_and_fake_magics() {
    let empty = bzip2(&[], "-1");
    assert_eq!(parity(&empty.repeat(5), 4, MAX_OUTPUT), Some(0));
    for z in [b"".as_slice(), b"BZh", b"1AY&SY", b"BZh91AY&SY", b"BZh0"] {
        parity(z, 2, MAX_OUTPUT);
    }
    let mut z = bzip2(&noise(8192, 43211), "-1");
    z.extend(b"1AY&SY".repeat(MAX_BLOCKS + 5));
    assert!(attempt_budget(&z, 4, MAX_OUTPUT).is_none());
    parity(&z, 4, MAX_OUTPUT);
    let mut z = bzip2(&noise(32_768, 179), "-1");
    z[301..311].copy_from_slice(b"BZh91AY&SY");
    assert!(attempt_budget(&z, 4, MAX_OUTPUT).is_none());
    parity(&z, 4, MAX_OUTPUT);
}

#[test]
fn deterministic_differential_damage() {
    let z = bzip2(&noise(2500, 50799), "-7").repeat(2);
    for (i, b) in noise(192, 1307).into_iter().enumerate() {
        let k = (i * 1373 + b as usize) % z.len();
        let mut damaged = z.clone();
        match i % 4 {
            0 => damaged.truncate(k),
            1 => damaged[k] ^= 1 << (b % 8),
            2 => damaged[k] = b,
            _ => damaged.splice(k..k, [b; 2]).for_each(drop),
        }
        parity(&damaged, 1 + i % 3, MAX_OUTPUT);
    }
}

fn frame_input() -> Vec<u8> {
    // Widen only the declared bound. At level 1 the first block misses
    // the rank front's literal screen, so neither test would lend a tape.
    let mut one =
        include_bytes!("../../../open/out_tail_tour/program/fixtures/runs-185k.bz2").to_vec();
    one[3] = b'2';
    one.repeat(3)
}

/// Witness the routes of the growth and damage tests below on the first block.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[test]
fn frame_input_lends_queues_then_codes_unless_refused() {
    let k = Kernels::detect();
    if !(k.avx2
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt"))
    {
        return;
    }
    let _lock = crate::open::witness::LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let data = frame_input();
    let raw = crate::decode(&data).unwrap();
    for untaped in [false, true] {
        let mut slab = Slab::new(3000);
        let mut shelf = Shelf::new(slab.frames());
        shelf.untaped = untaped;
        let mut decoder = Decoder::default();
        let mut buf = Buffer::default();
        let until = data.len() as u64 * 8;
        let plan = decoder
            .plan(&data, 32, until, 2, &mut buf, k, &shelf)
            .unwrap();
        if !Front::able(k) {
            assert!(decoder.lent.last.1 > 0);
        } else {
            assert!(!shelf.queues.lock().unwrap().is_empty());
        }
        assert_eq!(buf.tape.is_empty(), untaped);
        let mut out = vec![0; plan.len];
        assert_eq!(buf.finish(&mut out, k), Some(plan.crc));
        assert_eq!(out, raw[..plan.len]);
    }
}

/// Whatever number of frames a call has, none included, its output and its error are the same: with
/// too few for all who ask, with buffers that hold frames across growth, and on damaged input.
#[test]
fn any_number_of_frames_gives_one_answer() {
    use crate::placed::contiguous::FRAMES;
    let good = frame_input();
    let raw = crate::decode(&good).unwrap();
    let given = noise(72, 90125);
    for (i, n) in [0, 1, 150, 300, 696, 700, 1100, 3000, usize::MAX]
        .into_iter()
        .enumerate()
    {
        FRAMES.with(|f| f.set(Some(n)));
        for w in [1, 3, 8] {
            assert!(
                attempt_budget(&good, w, MAX_OUTPUT).unwrap().0 == raw,
                "{n} frames, {w}"
            );
            // a first reservation of one block: the destination grows with plans pending
            let ((out, fell), epochs) =
                epochs(|| decode_direct_within(&good, w, raw.len() / 5, MAX_OUTPUT).unwrap());
            assert!(
                out == raw && !fell && epochs > 1,
                "{n} frames, {w}, {epochs} epochs"
            );
        }
        for j in 0..8 {
            let mut z = good.clone();
            let k = (given[8 * i + j] as usize * 7919 + 40 * j) % z.len();
            match j % 3 {
                0 => z[k] ^= 4,
                1 => z.truncate(k),
                _ => z[k..].iter_mut().take(9).for_each(|b| *b = 0x5A),
            }
            parity(&z, 1 + j % 4, MAX_OUTPUT);
        }
    }
    FRAMES.with(|f| f.set(None));
}

/// Refusing frames for the codes must preserve the result even across growth.
#[test]
fn codes_that_get_no_frames_give_one_answer() {
    use crate::placed::contiguous::UNTAPED;
    let good = frame_input();
    let raw = crate::decode(&good).unwrap();
    UNTAPED.with(|u| u.set(true));
    for w in [1, 3, 8] {
        assert!(
            attempt_budget(&good, w, MAX_OUTPUT).unwrap().0 == raw,
            "{w}"
        );
        let ((out, fell), epochs) =
            epochs(|| decode_direct_within(&good, w, raw.len() / 5, MAX_OUTPUT).unwrap());
        assert!(out == raw && !fell && epochs > 1, "{w}, {epochs} epochs");
    }
    for k in (300..good.len()).step_by(good.len() / 24) {
        let mut z = good.clone();
        z[k] ^= 4;
        parity(&z, 3, MAX_OUTPUT);
    }
    UNTAPED.with(|u| u.set(false));
}
