//! What the pool makes of blocks that go different ways: by the lane, by the shipped reader, and by one after the other.
use super::*;
use crate::placed::tests::bzip2;
use crate::pooled::block_magics;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n
    }
}

/// Bytes that no front takes for runs, `len` of them
fn noise(rng: &mut Rng, len: usize, kinds: usize) -> Vec<u8> {
    (0..len).map(|_| rng.below(kinds) as u8 ^ 0x20).collect()
}

/// Streams of full blocks at every level, with tiny ones between them
fn mixed(rng: &mut Rng, streams: usize) -> (Vec<u8>, Vec<u8>) {
    let (mut raw, mut enc) = (Vec::new(), Vec::new());
    for _ in 0..streams {
        let level = 1 + rng.below(9);
        let kinds = [4, 60, 255, 256][rng.below(4)];
        let len = match rng.below(4) {
            0 => rng.below(40),
            1 => level * 100_000 - 19 + rng.below(30),
            _ => level * 100_000 + rng.below(150_000),
        };
        let part = noise(rng, len, kinds);
        enc.extend(bzip2(&part, &format!("-{level}")));
        raw.extend(part);
    }
    (raw, enc)
}

fn decodes(raw: &[u8], enc: &[u8], bits: &[u64], what: &str) {
    for workers in [1, 2, 3, 4, MAX_WORKERS] {
        let mut dst = vec![0; raw.len()];
        assert_eq!(
            place(enc, bits, &mut dst, workers),
            Some(raw.len()),
            "{what}, {workers} workers"
        );
        assert!(dst == raw, "{what}, {workers} workers");
    }
}

#[test]
fn mixed_levels_and_tiny_blocks_at_every_worker_count() {
    let mut rng = Rng(4_242);
    for case in 0..4 {
        let (raw, enc) = mixed(&mut rng, 9);
        decodes(&raw, &enc, &block_magics(&enc, 2), &format!("case {case}"));
    }
}

/// Blocks for the lane (F), blocks for the shipped reader (W: all 256 byte values, and no lane reads it) and tiny ones, in every order
#[test]
fn blocks_for_either_reader_in_every_order() {
    let mut rng = Rng(256);
    let (mut raw, mut enc) = (Vec::new(), Vec::new());
    let kinds = "tFWWWWWWFFWWFtFttFWF";
    for kind in kinds.bytes() {
        let part = match kind {
            b'F' => noise(&mut rng, 80_000, 255),
            b'W' => noise(&mut rng, 80_000, 256),
            _ => noise(&mut rng, 23, 5),
        };
        enc.extend(bzip2(&part, "-1"));
        raw.extend(part);
    }
    let bits = block_magics(&enc, 2);
    assert_eq!(bits.len(), kinds.len());
    decodes(&raw, &enc, &bits, kinds);
}

/// Records of a few kinds with two numbers in each: blocks with runs enough for the front that is made beside the lane
fn records(rng: &mut Rng, len: usize) -> Vec<u8> {
    let kinds: Vec<_> = (0..50)
        .map(|_| {
            let n = 30 + rng.below(40);
            noise(rng, n, 26)
        })
        .collect();
    let mut out = Vec::new();
    while out.len() < len {
        out.extend(&kinds[rng.below(50)]);
        out.extend(format!("{} {}\n", rng.below(3_000), rng.below(70)).bytes());
    }
    out.truncate(len);
    out
}

/// The pool gives the reader the places in which it later asks for the front, so that each is made once: the first of a file's level after the
/// lane, for the queues' buffer has to grow for it, and all others beside it
#[test]
fn fronts_are_made_beside_the_lane_and_handed_over() {
    let mut rng = Rng(77);
    for (level, blocks) in [("-9", 4), ("-2", 5)] {
        let (mut raw, mut enc) = (Vec::new(), Vec::new());
        for _ in 0..blocks {
            // (a stream each, nearly as much as a block holds)
            let part = records(&mut rng, 95_000 * usize::from(level.as_bytes()[1] - b'0'));
            enc.extend(bzip2(&part, level));
            raw.extend(part);
        }
        let bits = block_magics(&enc, 1);
        assert_eq!(bits.len(), blocks);
        let mut dst = vec![0; raw.len()];
        let mut slab = slab(1, bits.len());
        let mut decode = Decode::new(&enc, &bits, 1, slab.frames()).unwrap();
        assert!(decode
            .epoch(State::fresh(blocks).rebind(&mut dst))
            .is_some_and(|st| st.need == 0));
        assert!(dst == raw, "{level}");
        #[cfg(all(
            feature = "front-ranks",
            target_arch = "x86_64",
            target_pointer_width = "64",
            target_os = "linux"
        ))]
        if let Some(front) = &decode.decoders[0].joined {
            assert_eq!(front.handed, blocks - 1, "{level}");
        }
    }
}

/// An epoch that ends for want of room keeps every plan
#[test]
fn an_epoch_that_ends_for_want_of_room() {
    let mut rng = Rng(99);
    let raw = noise(&mut rng, 1_555_555, 200);
    let mut enc = bzip2(&raw[..777_777], "-1");
    enc.extend(bzip2(&raw[777_777..777_800], "-1"));
    enc.extend(bzip2(&raw[777_800..], "-1"));
    for workers in [1, 2, 3, MAX_WORKERS] {
        for step in [1, 100_000, 202_137, 1_555_554] {
            let mut grows = 0;
            let out = attempt(&enc, workers, step, |dst, end| {
                grows += 1;
                grow(dst, end)
            });
            assert!(
                out.as_deref() == Some(&raw[..]),
                "{workers} workers, {step}"
            );
            assert!(grows >= 2);
        }
    }
}

/// Damage in any block ends the attempt, and the public decoder names it
#[test]
fn damage_in_any_block_is_refused() {
    let mut rng = Rng(31);
    let raw = noise(&mut rng, 390_000, 250);
    let enc = bzip2(&raw, "-1");
    let bits = block_magics(&enc, 1);
    assert_eq!(bits.len(), 4);
    let mut dst = vec![0; raw.len()];
    for (n, &bit) in bits.iter().enumerate() {
        // the CRC, the origin, the map of bytes, a selector, a length, and symbols
        for from in [50, 90, 110, 400, 9_000, 9_400, 60_000, 500_000] {
            let mut bad = enc.clone();
            let i = bit as usize + from + rng.below(8);
            bad[i / 8] ^= 128 >> (i % 8);
            for workers in [1, 2] {
                assert_eq!(
                    place(&bad, &bits, &mut dst, workers),
                    None,
                    "block {n}, bit {from}"
                );
            }
            let (got, want) = (decode_whole(&bad, 2, 2), crate::decode_parallel(&bad, 2));
            assert_eq!(got.map(|x| x.0), want, "block {n}, bit {from}");
        }
    }
    // the worker's scratch is as good as new after a refusal
    assert_eq!(place(&enc, &bits, &mut dst, 1), Some(raw.len()));
    assert!(dst == raw);
}

/// A candidate that is none, before, between and after the blocks
#[test]
fn false_candidates_end_the_attempt() {
    let mut rng = Rng(8);
    let raw = noise(&mut rng, 390_000, 250);
    let enc = bzip2(&raw, "-1");
    let bits = block_magics(&enc, 1);
    let mut dst = vec![0; raw.len() * 2];
    for i in 0..bits.len() {
        for off in [0, 97, 300_000] {
            let mut more = bits.clone();
            more.insert(i + 1, bits[i] + off);
            for workers in [1, 3] {
                assert_eq!(
                    place(&enc, &more, &mut dst, workers),
                    None,
                    "after {i}, {off} bits on"
                );
            }
        }
        let mut less = bits.clone();
        less.remove(i);
        assert_eq!(place(&enc, &less, &mut dst, 1), None, "without {i}");
    }
}

/// Every sound block meant for the lane is read by it, and no other; a worker has the tables of the reader that had the last block and no others; and its one
/// buffer for symbols is what its largest block wants, or what the shipped reader takes for any, whichever reader had it before
#[test]
fn each_block_has_its_reader_and_a_worker_one_readers_tables() {
    let k = Kernels::detect();
    let lane = Front::able(k);
    let mut rng = Rng(21);
    let (few, all) = (255, 256);
    for blocks in [
        [(300, few), (600_000, few), (300, few), (700_000, few)],
        [(500_000, all), (550_000, few), (850_000, all), (300, few)],
        [
            (20_000, few),
            (100_000, all),
            (700_000, few),
            (899_900, all),
        ],
        [(300, few), (5_000, all), (300, few), (100_000, few)],
        [(600_000, few), (5_000, all), (700_000, few), (5_000, all)],
    ] {
        let parts = blocks.map(|(len, kinds)| noise(&mut rng, len, kinds));
        let enc: Vec<u8> = parts.iter().flat_map(|p| bzip2(p, "-9")).collect();
        let bits = block_magics(&enc, 1);
        assert_eq!(bits.len(), parts.len());
        let mut slab = slab(1, bits.len());
        let shelf = Shelf::new(slab.frames());
        let (mut decoder, mut most, mut shipped_last) = (Decoder::default(), 0, false);
        for (i, part) in parts.iter().enumerate() {
            let until = bits.get(i + 1).copied().unwrap_or(enc.len() as u64 * 8);
            let (b, end, by_lane) = decoder
                .read(&enc, bits[i], until, 9, k, &shelf)
                .expect("a sound block");
            // (a tiny block stays with the tables that are there)
            let meant = lane && blocks[i].1 == few && !(part.len() < 1_000 && shipped_last);
            shipped_last = !meant;
            assert_eq!(by_lane, meant, "block {i}");
            assert_eq!(
                (decoder.joined.is_some(), decoder.scan.is_some()),
                (meant, !meant),
                "block {i}"
            );
            assert!(end <= until);
            most = most.max(if meant {
                b.syms.bytes.len() + 120
            } else {
                MAX_SYMS
            });
            let has = b.syms.bytes.capacity();
            assert!(has <= most, "block {i}: {has} for {most}, read once");
            decoder.syms = b.syms;
            let mut buf = Buffer::default();
            let plan = decoder
                .plan(&enc, bits[i], until, 9, &mut buf, k, &shelf)
                .expect("a plan");
            let has = shelf
                .symbols
                .lock()
                .unwrap()
                .iter()
                .map(|(v, _)| v.capacity())
                .max()
                .unwrap_or(0)
                .max(decoder.syms.bytes.capacity());
            assert!(has <= most, "block {i}: {has} for {most}");
            let mut dst = vec![0; plan.len];
            assert_eq!(buf.finish(&mut dst, k), Some(plan.crc));
            #[cfg(feature = "out-scratch-flat")]
            shelf.frames.dead(&mut buf.tape);
            assert!(dst == *part, "block {i}");
        }
    }
}

/// The calling thread has the lane's tables before the others start: a malformed first block then ends the attempt before they have made anything
#[test]
fn the_calling_thread_begins_with_tables() {
    let enc = bzip2(&noise(&mut Rng(22), 3000, 200), "-9");
    let bits = block_magics(&enc, 1);
    let mut slab = slab(1, bits.len());
    let decode = Decode::new(&enc, &bits, 1, slab.frames()).expect("a stream");
    let has = decode.decoders[0].joined.is_some();
    assert_eq!(has, Front::able(Kernels::detect()));
}

/// Blocks that the rank front takes are finished by the worker that planned them when their turn
/// has come, and by any worker when it has not. Either way, and with room for one block at a time,
/// the output is the same; damage in a block that has its destination already is still refused.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[test]
fn blocks_go_straight_to_their_destination_when_their_turn_has_come() {
    use crate::open::witness;
    use std::sync::atomic::Ordering::Relaxed;
    let _alone = witness::LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rng = Rng(541);
    let (mut raw, mut enc) = (Vec::new(), Vec::new());
    for _ in 0..7 {
        let part = records(&mut rng, 850_000);
        enc.extend(bzip2(&part, "-9"));
        raw.extend(part);
    }
    let bits = block_magics(&enc, 1);
    assert_eq!(bits.len(), 7);
    let before = witness::DIRECT.load(Relaxed);
    let mut dst = vec![0; raw.len()];
    assert_eq!(place(&enc, &bits, &mut dst, 1), Some(raw.len()));
    assert!(dst == raw);
    let direct = witness::DIRECT.load(Relaxed) - before;
    if Front::able(Kernels::detect()) {
        // one worker plans every block in its turn
        assert!(direct >= bits.len(), "{direct} direct");
    }
    decodes(&raw, &enc, &bits, "direct");
    for workers in [1, 2, 4, MAX_WORKERS] {
        for step in [1, 850_000, 1_700_001] {
            let out = attempt(&enc, workers, step, grow);
            assert!(out.as_deref() == Some(&raw[..]), "{workers}, {step}");
        }
    }
    // each block's stored checksum, then its primary row: that block alone decodes to other bytes,
    // and only its own checksum can tell
    for (&bit, at) in bits.iter().flat_map(|b| [(b, 50), (b, 100)]) {
        let mut bad = enc.clone();
        let i = bit as usize + at;
        bad[i / 8] ^= 128 >> (i % 8);
        for workers in [1, 3] {
            assert_eq!(place(&bad, &bits, &mut dst, workers), None);
        }
        let (got, want) = (decode_whole(&bad, 2, 2), crate::decode_parallel(&bad, 2));
        assert_eq!(got.map(|x| x.0), want);
    }
}
