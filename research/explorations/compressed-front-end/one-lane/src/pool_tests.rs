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
        assert_eq!(place(enc, bits, &mut dst, workers), Some(raw.len()), "{what}, {workers} workers");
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

/// The pool tells the reader where each block ends: a worker has made what the lane needs once it has had a full block, and only then
#[test]
fn the_lane_is_for_files_with_full_blocks() {
    let mut rng = Rng(11);
    for (len, full) in [(700, false), (40_000, true)] {
        let parts: Vec<_> = (0..40).map(|_| noise(&mut rng, len, 200)).collect();
        let enc: Vec<u8> = parts.iter().flat_map(|p| bzip2(p, "-1")).collect();
        let raw = parts.concat();
        let bits = block_magics(&enc, 1);
        assert!(bits.len() == 40 && enc.len() as u64 * 8 > 2 * joined::FULL);
        let mut dst = vec![0; raw.len()];
        let mut decode = Decode::new(&enc, &bits, 1).unwrap();
        assert!(decode.epoch(State::fresh(40).rebind(&mut dst)).is_some_and(|st| st.need == 0));
        assert_eq!(decode.decoders[0].joined.is_some(), full && Front::new(decode.k).is_some(), "{len} bytes a block");
        assert!(dst == raw);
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
            assert!(out.as_deref() == Some(&raw[..]), "{workers} workers, {step}");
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
                assert_eq!(place(&bad, &bits, &mut dst, workers), None, "block {n}, bit {from}");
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
                assert_eq!(place(&enc, &more, &mut dst, workers), None, "after {i}, {off} bits on");
            }
        }
        let mut less = bits.clone();
        less.remove(i);
        assert_eq!(place(&enc, &less, &mut dst, 1), None, "without {i}");
    }
}

/// Every sound block meant for the lane is read by it, and a tiny one once there has been a full one; and a worker has the one buffer for
/// symbols, never larger than the shipped reader makes it. Once that reader made one of twice the size out of the lane's
#[test]
fn each_block_has_its_reader_and_all_have_one_buffer() {
    let k = Kernels::detect();
    let mut rng = Rng(21);
    let shipped = block::MAX_SYMS;
    let (few, all) = (255, 256);
    for blocks in [
        [(300, few), (600_000, few), (300, few), (700_000, few)],
        [(500_000, all), (550_000, few), (850_000, all), (300, all)],
        [(899_900, few), (100_000, all), (899_900, few), (300, few)],
    ] {
        let parts = blocks.map(|(len, kinds)| noise(&mut rng, len, kinds));
        let enc: Vec<u8> = parts.iter().flat_map(|p| bzip2(p, "-9")).collect();
        let bits = block_magics(&enc, 1);
        assert_eq!(bits.len(), parts.len());
        let (mut decoder, mut had, mut most) = (Decoder::default(), false, 0);
        for (i, part) in parts.iter().enumerate() {
            let until = bits.get(i + 1).copied().unwrap_or(enc.len() as u64 * 8);
            let full = part.len() > 10_000;
            had |= full && Front::new(k).is_some();
            let by_lane = had && !joined::all_bytes(&enc, bits[i]);
            let (b, end, dense) = decoder.read(&enc, bits[i], until, 9, k).expect("a sound block");
            assert_eq!(dense, by_lane && full, "block {i}");
            assert!(end < until);
            // the lane makes room for the block's own groups, the shipped reader for any block's
            most = most.max(if by_lane { b.syms.bytes.len() + 100 } else { shipped });
            assert!(b.syms.bytes.capacity() <= most, "block {i}: {} for {most}", b.syms.bytes.capacity());
            decoder.syms = b.syms;
            let mut buf = Buffer::default();
            let plan = decoder.plan(&enc, bits[i], until, 9, &mut buf, k).expect("a plan");
            let mut dst = vec![0; plan.len];
            assert_eq!(buf.finish(&mut dst, k), Some(plan.crc));
            assert!(dst == *part, "block {i}");
            assert!(decoder.syms.bytes.capacity() <= most, "block {i}, planned");
        }
    }
}
