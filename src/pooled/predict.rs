//! Whether blocks suit the whole-block pool, told from their headers before a symbol is read.
//!
//! The pool wins on blocks the open kernel takes and can lose on those it refuses, which are
//! inverted by a table walk. What the kernel takes is settled by how many records a block has a
//! row, and the header bounds the symbols they come from: `n_sel` selectors cover at most
//! `50 * n_sel` symbols, and encoders write no more selectors than they need. Set against the
//! level's block size that separates the two in every input tried, apart from a band around 0.235
//! (research/composition-probes/stream-source-pool/predict/). It is a prediction of speed only: either
//! reader decodes any stream, so a wrong answer costs time and never output.
//!
//! A block of few symbols is either short or very compressible, and its header does not say
//! which. A Wikidata dump starts with one of 13 bytes, in a stream of its own. So such a block decides
//! nothing and the next is looked at, as far as the first `HEAD` bytes go.
use super::{find_blocks, header_level, last_probe};

/// The bytes looked at (a header takes at most 54 up to its selector count)
pub(super) const HEAD: usize = 4096;

/// The selector count of the block whose magic is at `bit`
fn selectors(head: &[u8], bit: u64) -> Option<u32> {
    let bits = |at: usize, n: usize| {
        (at..at + n).try_fold(0u32, |v, i| {
            Some(v << 1 | u32::from(head.get(i / 8)? >> (7 - i % 8) & 1))
        })
    };
    // the magic, the CRC, the flag and the origin pointer stand before the byte map
    let at = bit as usize + 48 + 32 + 25;
    let rows = bits(at, 16)?.count_ones() as usize;
    bits(at + 16 + 16 * rows + 3, 15)
}

/// Whether the block whose magic is at `bit` suits the pool, if its header is there and says:
/// between 1/64 and 1/4 of a symbol for each byte a block of its level may hold
pub(super) fn suits(head: &[u8], bit: u64, level: u32) -> Option<bool> {
    let (symbols, rows) = (50 * selectors(head, bit)?, 100_000 * level);
    (rows <= 64 * symbols).then_some(4 * symbols < rows)
}

/// Whether the stream `head` starts (its first `HEAD` bytes, or all it has) suits the pool: its
/// first block with 1/64 of a symbol or more for each byte a block of its level may hold has
/// less than 1/4
pub(super) fn suits_pool(head: &[u8]) -> bool {
    let mut found = Vec::new();
    find_blocks(head, 0, last_probe(head.len()), &mut found);
    if found.first() != Some(&32) {
        return false;
    }
    let mut level = 9;
    for bit in found {
        level = header_level(head, bit).unwrap_or(level);
        match suits(head, bit, level) {
            Some(suits) => return suits,
            None if selectors(head, bit).is_none() => return false,
            None => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream's start whose block uses `used` of the 16 byte rows and has `n` selectors
    fn head(level: u8, used: u32, n: u32) -> Vec<u8> {
        let mut bits: Vec<u8> = Vec::new();
        let mut put = |v: u64, n: u32| bits.extend((0..n).rev().map(|i| (v >> i & 1) as u8));
        put(0x425A_6830 + u64::from(level), 32);
        put(0x3141_5926_5359, 48);
        put(0xDEAD_BEEF, 32);
        put(5, 25);
        put((1 << used) - 1, 16);
        (0..used).for_each(|_| put(0x8001, 16));
        put(6, 3);
        put(u64::from(n), 15);
        bits.resize(bits.len().next_multiple_of(8), 1);
        bits.chunks(8)
            .map(|b| b.iter().fold(0, |v, x| v << 1 | x))
            .collect()
    }

    #[test]
    fn reads_the_count_wherever_it_stands() {
        for used in 0..=16 {
            let mut h = head(9, used, 12_345);
            assert!(h.len() <= 54);
            assert_eq!(selectors(&h, 32), Some(12_345));
            assert_eq!(selectors(&h[..h.len() - 3], 32), None, "cut");
            // (and after three bits of something else)
            h.push(0);
            let late: Vec<u8> = (0..h.len())
                .map(|i| h[i] >> 3 | if i == 0 { 0 } else { h[i - 1] << 5 })
                .collect();
            assert_eq!(selectors(&late, 35), Some(12_345));
        }
    }

    #[test]
    fn between_its_bounds() {
        for level in 1..=9 {
            let l = u32::from(level);
            let lo = (100_000 * l).div_ceil(3200);
            for (n, suits) in [
                (0, false),
                (lo - 1, false),
                (lo, true),
                (500 * l - 1, true),
                (500 * l, false),
            ] {
                assert_eq!(suits_pool(&head(level, 7, n)), suits, "level {level}, {n}");
            }
        }
        assert!(!suits_pool(b""));
        assert!(!suits_pool(b"BZh9\x17\x72\x45\x38\x50\x90\0\0\0\0"));
        assert!(!suits_pool(&[&b"xxxx"[..], &head(9, 7, 1000)].concat()));
    }

    #[test]
    fn looks_past_a_short_block() {
        let short = [head(1, 3, 4), vec![0; 9]].concat();
        for (n, suits) in [(1000, true), (5000, false), (4, false)] {
            let z = [&short[..], &short, &head(9, 16, n)].concat();
            assert_eq!(suits_pool(&z), suits, "{n}");
        }
        let far = [&short[..], &vec![0; HEAD], &head(9, 16, 1000)].concat();
        assert!(!suits_pool(&far[..HEAD]));
    }
}
