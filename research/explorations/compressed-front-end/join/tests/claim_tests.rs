//! The claiming rule, and what the pool makes of blocks planned two at a time.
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

/// Candidates whose distances are `sizes`, from bit 32 on, and the input's end
fn at(sizes: &[u64]) -> (Vec<u64>, u64) {
    let mut bit = 32;
    let bits = sizes.iter().map(|s| {
        bit += s;
        bit - s
    });
    (bits.collect(), sizes.iter().sum::<u64>() + 32)
}

const BIG: u64 = 2_000_000;
const TINY: u64 = 400;
/// Held by tiny blocks that wait: too much for them to stay uncounted
const MUCH: usize = claim::FREE + 1;

fn claims(sizes: &[u64]) -> Claims {
    let (bits, eof) = at(sizes);
    Claims::new(&bits, &vec![9; bits.len()], eof, true, |_| false)
}

#[test]
fn full_is_judged_by_the_distance_to_the_next_candidate() {
    let c = claims(&[BIG, TINY, (1 << 16) - 1, 1 << 16, TINY]);
    let full: Vec<_> = (0..5).map(|i| c.full(i)).collect();
    assert_eq!(full, [true, false, false, true, false]);
    // the last one up to the input's end
    assert!(claims(&[TINY, BIG]).full(1));
    // bits given twice, or out of order, are nobody's length
    let c = Claims::new(&[500, 100, 100], &[9; 3], 9_000_000, true, |_| false);
    assert_eq!([c.full(0), c.full(1), c.full(2)], [false, false, true]);
    // nor is one that is not for the lanes
    let (bits, eof) = at(&[BIG; 3]);
    let c = Claims::new(&bits, &vec![9; bits.len()], eof, true, |bit| bit == bits[1]);
    assert_eq!([c.full(0), c.full(1), c.full(2)], [true, false, true]);
    assert_eq!([c.lane(0), c.lane(1), c.lane(2)], [true, false, true]);
    // and it counts for the window as the full block that it is
    assert_eq!([c.small(1), c.small(2)], [false; 2]);
    assert_eq!(c.ahead(0, 2, 0), 2);
    // a tiny block goes by a lane only where there is a full one to make a lane for
    let (bits, eof) = at(&[TINY, BIG, TINY]);
    let c = Claims::new(&bits, &vec![9; bits.len()], eof, true, |_| false);
    assert_eq!([0, 1, 2].map(|i| (c.full(i), c.lane(i))), [(false, true), (true, true), (false, true)]);
    let (bits, eof) = at(&[TINY; 3]);
    let c = Claims::new(&bits, &vec![9; bits.len()], eof, true, |_| false);
    assert!((0..3).all(|i| !c.full(i) && !c.lane(i)));
    // nothing is full where the lanes cannot run, so every claim is one block
    let (bits, eof) = at(&[BIG; 20]);
    let off = Claims::new(&bits, &vec![9; bits.len()], eof, false, |_| false);
    assert!((0..20).all(|i| !off.full(i) && off.claim(0, i, 20, 1, 0) == Claim { first: i, last: i }));
    // and the window counts every candidate
    assert!((0..=20).all(|i| off.ahead(0, i, 0) == i));
}

#[test]
fn pairs_go_over_a_tiny_block_and_stay_in_the_window() {
    let c = claims(&[BIG, TINY, BIG, TINY, BIG, BIG]);
    let of = |next, window, workers, held| {
        let c = c.claim(0, next, window, workers, held);
        (c.first, c.last)
    };
    if LANES < 2 {
        assert!((0..6).all(|i| of(i, 6, 1, 0) == (i, i)));
        return;
    }
    assert_eq!(of(0, 6, 1, 0), (0, 2));
    assert_eq!(of(0, 70, 1, 0), (0, 2));
    assert_eq!(of(0, 2, 1, 0), (0, 2));
    // the second full block is outside, or it is once the tiny one counts
    assert_eq!(of(0, 1, 1, 0), (0, 0));
    assert_eq!(of(0, 2, 1, MUCH), (0, 0));
    assert_eq!(of(0, 3, 1, MUCH), (0, 2));
    // a tiny one first is planned alone
    assert_eq!(of(1, 6, 1, 0), (1, 1));
    assert_eq!(of(3, 6, 1, 0), (3, 3));
    assert_eq!(of(4, 6, 1, 0), (4, 5));
    assert_eq!(of(5, 6, 1, 0), (5, 5));
    // four full blocks are not more than a pair a worker for two of them
    assert_eq!(of(0, 6, 2, 0), (0, 0));
}

/// While pairs would hold too much beside, a block at a time is planned and tiny ones count
#[test]
fn nothing_is_paired_while_pairs_do_not_pay() {
    let sizes: Vec<_> = (0..40).map(|i| [BIG, TINY][i % 2]).collect();
    let c = claims(&sizes);
    for i in 0..40 {
        assert_eq!(c.claim(i, i, 40, 1, claim::ALONE), Claim { first: i, last: i });
        assert_eq!(c.ahead(0, i, claim::ALONE), i);
    }
    // F full blocks at level 9, so many workers, and what a block holds and writes
    let pays = |full: usize, workers, holds, writes| {
        let c = claims(&vec![BIG; full]);
        assert!(!c.pays(&Seen::default(), workers));
        let mut seen = Seen::default();
        seen.add(holds, writes);
        c.pays(&seen, workers)
    };
    // Wikidata, and four times
    assert!(pays(233, 10, 720_000, 890_000) && pays(932, 40, 720_000, 890_000) && pays(40, 1, 720_000, 890_000));
    // base 64, and letters three times each, which hold as much as three blocks of Wikidata and write no more
    assert!(!pays(24, 1, 1_700_000, 890_000) && !pays(200, 10, 1_700_000, 890_000) && pays(1000, 10, 1_700_000, 890_000));
    assert!(!pays(224, 10, 2_900_000, 890_000) && !pays(224, 4, 2_900_000, 890_000));
    // the most that one held counts, and what they write on average
    let c = claims(&[BIG; 100]);
    let mut seen = Seen::default();
    seen.add(700_000, 900_000);
    assert!(c.pays(&seen, 3));
    seen.add(2_000_000, 900_000);
    seen.add(700_000, 900_000);
    assert!(!c.pays(&seen, 3));
    // a file of level 1 has less besides
    let (bits, eof) = at(&[BIG; 20]);
    let c = |level| Claims::new(&bits, &[level; 20], eof, true, |_| false);
    let mut seen = Seen::default();
    seen.add(60_000, 80_000);
    assert!(c(1).pays(&seen, 1) && c(9).pays(&seen, 20) && !c(1).pays(&seen, 20));
}

/// Work that others could do is not left inside a claim: one worker had up to a whole window of large blocks, and the others waited
#[test]
fn a_claim_ends_at_a_block_for_others() {
    // full-size blocks for the shipped reader (the second and those to the last but one), one or many
    for many in [1, 2, 14, 30] {
        let (bits, eof) = at(&vec![BIG; many + 2]);
        let c = Claims::new(&bits, &vec![9; bits.len()], eof, true, |bit| bit != bits[0] && bit != bits[many + 1]);
        assert!(c.full(0) && c.full(many + 1) && !c.full(1));
        assert_eq!(c.claim(0, 0, 40, 1, 0), Claim { first: 0, last: 0 }, "{many}");
        // and tiny ones: any may have as many rows as a full one, so one goes along and no more
        let sizes: Vec<_> = [vec![BIG], vec![TINY; many], vec![BIG]].concat();
        let last = if LANES == 2 && many == 1 { 2 } else { 0 };
        assert_eq!(claims(&sizes).claim(0, 0, 40, 1, 0), Claim { first: 0, last }, "{many}");
    }
}

/// Only a tiny block right behind a full one is free, and only where blocks are paired
#[test]
fn the_window_counts_full_blocks_and_tiny_ones_among_themselves() {
    let c = claims(&[TINY, TINY, BIG, TINY, BIG, TINY, TINY, TINY, BIG]);
    let ahead: Vec<_> = (0..=9).map(|i| c.ahead(0, i, claim::FREE)).collect();
    if LANES == 2 {
        assert_eq!(ahead, [0, 1, 2, 3, 3, 4, 4, 5, 6, 7]);
        assert_eq!(c.ahead(3, 4, 0), 0);
        assert_eq!(c.ahead(4, 9, 0), 4);
        let small: Vec<_> = (0..9).filter(|&i| c.small(i)).collect();
        assert_eq!(small, [3, 5]);
    } else {
        assert_eq!(ahead, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }
    // never more than the candidates, nor less than half of them
    let mut rng = Rng(5);
    let sizes: Vec<_> = (0..400).map(|_| [BIG, TINY][rng.below(2)]).collect();
    let c = claims(&sizes);
    for i in 0..400 {
        for j in i..400 {
            assert!(c.ahead(i, j, 0) <= j - i && 2 * c.ahead(i, j, 0) + 1 >= j - i);
            // and every one, when those that do not count hold too much
            assert_eq!(c.ahead(i, j, MUCH), j - i);
        }
    }
}

#[test]
fn pairs_stop_when_a_pair_a_worker_is_left() {
    if LANES < 2 {
        return;
    }
    for workers in 2..=MAX_WORKERS {
        let c = claims(&vec![BIG; 60]);
        for next in 0..60 {
            let pair = c.claim(next, next, 60, workers, 0).last != next;
            assert_eq!(pair, 60 - next > 2 * workers, "{workers} workers at {next}");
        }
    }
}

/// Every candidate is in exactly one claim, whatever the order of finishes, and none past the window
#[test]
fn claims_tile_the_queue() {
    let mut rng = Rng(77);
    for _ in 0..3_000 {
        let n = 1 + rng.below(60);
        let tiny = rng.below(4);
        let sizes: Vec<_> = (0..n).map(|_| if rng.below(4) < tiny { TINY } else { BIG }).collect();
        let (bits, eof) = at(&sizes);
        let odd: Vec<_> = bits.iter().copied().filter(|_| rng.below(6) == 0).collect();
        let c = Claims::new(&bits, &vec![9; bits.len()], eof, true, |bit| odd.contains(&bit));
        let workers = 1 + rng.below(MAX_WORKERS);
        let window = workers * WINDOW_PER_WORKER;
        let (mut front, mut next) = (0, 0);
        while next < n {
            let held = [0, claim::FREE, MUCH][rng.below(3)];
            if c.ahead(front, next, held) >= window || rng.below(3) == 0 && front < next {
                front += 1;
                continue;
            }
            let got = c.claim(front, next, window, workers, held);
            assert!(got.first == next && got.last >= next && got.last < n);
            assert!(c.ahead(front, got.last, held) < window && got.last - front < 2 * window);
            assert!(held <= claim::FREE || got.last - front < window);
            if got.last != next {
                assert!(LANES == 2 && c.full(next) && c.full(got.last) && got.last - next <= 2);
                assert!((next + 1..got.last).all(|i| c.small(i)));
            }
            next = got.last + 1;
        }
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

#[test]
fn mixed_levels_and_tiny_blocks_at_every_worker_count() {
    let mut rng = Rng(4_242);
    for case in 0..4 {
        let (raw, enc) = mixed(&mut rng, 9);
        let bits = block_magics(&enc, 2);
        for workers in [1, 2, 3, 4, MAX_WORKERS] {
            let mut dst = vec![0; raw.len()];
            assert_eq!(place(&enc, &bits, &mut dst, workers), Some(raw.len()), "case {case}, {workers} workers");
            assert!(dst == raw, "case {case}, {workers} workers");
        }
    }
}

/// The same of a whole file, whose blocks' own headers say which are for others: every claim is of one block, or of two for the lanes with a tiny one between at most
#[test]
fn a_file_with_blocks_for_others_between_the_pairs() {
    let mut rng = Rng(256);
    let (mut raw, mut enc) = (Vec::new(), Vec::new());
    let kinds = "FWWWWWWFFWWFtFttFWF";
    for kind in kinds.bytes() {
        let part = match kind {
            b'F' => noise(&mut rng, 80_000, 255),
            // all 256 byte values, so no lane reads it
            b'W' => noise(&mut rng, 80_000, 256),
            _ => noise(&mut rng, 23, 5),
        };
        enc.extend(bzip2(&part, "-1"));
        raw.extend(part);
    }
    let bits = block_magics(&enc, 2);
    assert_eq!(bits.len(), kinds.len());
    let decode = Decode::new(&enc, &bits, 1).unwrap();
    let mut next = 0;
    let mut got = Vec::new();
    while next < bits.len() {
        let c = decode.claims.claim(next, next, 40, 1, 0);
        got.push(&kinds[c.first..=c.last]);
        next = c.last + 1;
    }
    if joined::able(Kernels::detect()) && LANES == 2 {
        assert_eq!(got, ["F", "W", "W", "W", "W", "W", "W", "FF", "W", "W", "FtF", "t", "t", "F", "W", "F"]);
    } else {
        assert!(got.iter().all(|c| c.len() == 1));
    }
    for workers in [1, 2, 3, MAX_WORKERS] {
        let mut dst = vec![0; raw.len()];
        assert_eq!(place(&enc, &bits, &mut dst, workers), Some(raw.len()), "{workers} workers");
        assert!(dst == raw, "{workers} workers");
    }
}

/// A tiny block that waits keeps no more than it holds, and what it holds is told to the pool: past `FREE` it takes a place in the window
#[test]
fn tiny_blocks_that_wait_count_by_what_they_hold() {
    if !joined::able(Kernels::detect()) || LANES < 2 {
        return;
    }
    let mut rng = Rng(12);
    let full = [noise(&mut rng, 80_000, 200), noise(&mut rng, 80_000, 200)];
    // (a block without runs goes by its column, which is written in the worker's own room for the largest block)
    for (tiny, much) in [((40..63).collect(), false), (b"aaaabbbb".repeat(80_000), true)] {
        let raw = [&full[0][..], &tiny, &full[1]].concat();
        let enc: Vec<u8> = [&full[0], &tiny, &full[1]].iter().flat_map(|p| bzip2(p, "-9")).collect();
        let bits = block_magics(&enc, 2);
        assert_eq!(bits.len(), 3);
        // no room at all: the one worker plans the pair, and all three wait
        let mut decode = Decode::new(&enc, &bits, 1).unwrap();
        let mut st = decode.epoch(State::fresh(3)).unwrap();
        assert!(st.need == 80_000 && st.next == 3 && st.pending.iter().all(|p| p.is_some()));
        assert_eq!(st.held, st.pending[1].as_ref().unwrap().bytes());
        assert_eq!(st.held > claim::FREE, much, "{} bytes", st.held);
        assert!(much || st.held < 1000, "{} bytes for a block of 23", st.held);
        // a place for the next claim, with a window of three and the first block still being planned: only if the second does not count
        let first = st.pending[0].take();
        st.need = 0;
        let sizes = [BIG, TINY, BIG, BIG];
        let more = claims(&sizes);
        st.plans.push(None);
        st.pending.push(None);
        let pool = Pool {
            state: Mutex::new(st),
            moved: Condvar::new(),
            window: 3,
            workers: 1,
            claims: &more,
        };
        let given = std::thread::scope(|s| {
            let asks = s.spawn(|| matches!(pool.take(), Some(Work::Plan(Claim { first: 3, last: 3 }, _))));
            // (whoever finds no place waits until this)
            std::thread::sleep(std::time::Duration::from_millis(300));
            pool.cancel();
            asks.join().unwrap()
        });
        assert_eq!(given, !much);
        // and it is told when the block is written
        let mut st = pool.state.into_inner().unwrap();
        st.plans.pop();
        st.pending.pop();
        (st.pending[0], st.failed, st.next) = (first, false, 3);
        let mut dst = vec![0; raw.len()];
        let st = decode.epoch(st.rebind(&mut dst)).unwrap();
        assert_eq!((st.need, st.front, st.held), (0, 3, 0));
        assert!(dst == raw);
    }
}

/// An epoch that ends for want of room, wherever that is in a pair, keeps every plan
#[test]
fn a_claim_outlives_the_epoch_that_made_it() {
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

/// Damage in either block of a pair ends the attempt, and the public decoder names it
#[test]
fn damage_in_either_block_of_a_pair_is_refused() {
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

/// A candidate that is none, before, between and after the blocks of a pair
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

/// The lanes and the shipped reader in one worker, in both orders, on the same buffers
#[test]
fn a_pair_whose_blocks_go_different_ways() {
    let k = Kernels::detect();
    if !joined::able(k) {
        return;
    }
    let mut rng = Rng(5);
    let raw = noise(&mut rng, 290_000, 250);
    let enc = bzip2(&raw, "-1");
    let bits = block_magics(&enc, 1);
    let levels = vec![1; bits.len()];
    let claims = Claims::new(&bits, &levels, enc.len() as u64 * 8, true, |_| false);
    let mut decoder = Decoder::default();
    for (first, last) in [(0, 1), (1, 2), (0, 2)] {
        for dropped in 0..4 {
            let claim = Claim { first, last: if LANES == 2 { last } else { first } };
            let mut read = decoder.read(&enc, &bits, &levels, &claims, claim, k);
            for i in [claim.first, claim.last] {
                let which = usize::from(i != claim.first);
                let taken = read[which].take();
                assert!(taken.is_some(), "a sound block");
                let taken = if dropped >> which & 1 == 0 {
                    taken
                } else {
                    decoder.syms.push(taken.unwrap().0.syms);
                    None
                };
                let mut buf = Buffer::default();
                let plan = decoder.plan(&enc, bits[i], 1, taken, true, &mut buf, k).expect("a plan");
                let from = i * 99_981;
                let mut dst = vec![0; plan.len];
                assert_eq!(buf.finish(&mut dst, k), Some(plan.crc));
                assert!(dst == raw[from..from + plan.len], "block {i}");
                if LANES < 2 {
                    break;
                }
            }
            assert!(decoder.syms.len() <= LANES);
        }
    }
}
