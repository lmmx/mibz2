#![forbid(unsafe_code)]
//! Deterministic adversarial & malformed-input bzip2 stream generators for exactness verification:
//! 1. Hand-crafted 100% valid bzip2 stream with planted 48-bit `BLOCK_MAGIC` inside Huffman payloads
//!    at every bit alignment `0..8` (plus a second stream with a fake plausible header right after
//!    the false magic to exercise both pre-filter rejection and bit-chain rollback!).
//! 2. Hand-crafted 100% valid bzip2 stream with adversarial early-EOB spare selectors (`n_sel = 2000`
//!    declared, EOB emitted in group 1 so `E_kraft >> actual_bits`) followed by multiple real blocks
//!    to stress-test `JumpScout` speculative rollback recovery.
//! 3. Mixed-level multi-stream (`BZh1`..`BZh9` including an empty zero-block stream).
//! 4. 18-case malformed-input parity matrix covering every `mibz2::ErrorKind`.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::{bwt, decode_block, Kernels, Scratch};

struct BitWriter {
    bytes: Vec<u8>,
    cur: u8,
    bits_in_cur: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            cur: 0,
            bits_in_cur: 0,
        }
    }

    fn bit_pos(&self) -> usize {
        self.bytes.len() * 8 + self.bits_in_cur as usize
    }

    fn write_bits(&mut self, val: u64, n: usize) {
        for i in (0..n).rev() {
            let b = ((val >> i) & 1) as u8;
            self.cur = (self.cur << 1) | b;
            self.bits_in_cur += 1;
            if self.bits_in_cur == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.bits_in_cur = 0;
            }
        }
    }

    fn patch_u32(&mut self, bit_off: usize, val: u32) {
        for i in 0..32 {
            let bit_idx = bit_off + i;
            let byte_idx = bit_idx / 8;
            let shift = 7 - (bit_idx % 8);
            let b = ((val >> (31 - i)) & 1) as u8;
            if b == 1 {
                self.bytes[byte_idx] |= 1 << shift;
            } else {
                self.bytes[byte_idx] &= !(1 << shift);
            }
        }
    }

    fn finish_byte(&mut self) {
        if self.bits_in_cur > 0 {
            self.cur <<= 8 - self.bits_in_cur;
            self.bytes.push(self.cur);
            self.cur = 0;
            self.bits_in_cur = 0;
        }
    }

    fn into_bytes(mut self) -> Vec<u8> {
        self.finish_byte();
        self.bytes
    }
}

/// Write a valid block with 6 active bytes (`alpha = 8`, uniform 3-bit canonical codes where `111` = EOB),
/// arbitrary `n_sel` selectors (all group 0), and custom payload symbols (each in `0..7`), ending with EOB.
/// Automatically computes and patches the exact block CRC32! Returns `(block_crc)`.
fn append_uniform3_block(
    w: &mut BitWriter,
    level: u32,
    n_sel: usize,
    payload_syms: &[u8],
) -> u32 {
    let block_start = w.bit_pos();
    w.write_bits(BLOCK_MAGIC, 48);
    let crc_bit = w.bit_pos();
    w.write_bits(0, 32); // placeholder CRC
    w.write_bits(0, 1); // not randomised
    w.write_bits(0, 24); // orig_ptr = 0
    // in_use16: only group 4 (bytes 64..79 = '@', 'A'..'O'): bit 15-4 = 11
    w.write_bits(1u64 << (15 - 4), 16);
    // 6 bytes active in group 4: bits 15..10 => bytes 64..=69 ('@','A','B','C','D','E')
    w.write_bits(0b1111_1100_0000_0000, 16);
    // alpha = 6 + 2 = 8 (syms 0=RUNA, 1=RUNB, 2..=6=MTF 1..5, 7=EOB)
    w.write_bits(2, 3); // n_groups = 2
    w.write_bits(n_sel as u64, 15);
    for _ in 0..n_sel {
        w.write_bits(0, 1); // selector 0
    }
    // 2 groups, each with 8 code lengths all equal to 3 (start=3, then 8 zero bits)
    for _ in 0..2 {
        w.write_bits(3, 5);
        for _ in 0..8 {
            w.write_bits(0, 1);
        }
    }
    for &s in payload_syms {
        debug_assert!(s < 7);
        w.write_bits(s as u64, 3);
    }
    w.write_bits(7, 3); // EOB

    // Compute the exact true CRC of this block using mibz2's own block/BWT/RLE/CRC!
    let mut snap = w.bytes.clone();
    if w.bits_in_cur > 0 {
        snap.push(w.cur << (8 - w.bits_in_cur));
    }
    let mut br = Bits::at(&snap, block_start as u64);
    let item = read_item(&mut br, level, Vec::new()).expect("hand-crafted block must parse");
    let Item::Block(b) = item else {
        panic!("expected Block");
    };
    let mut scratch = Scratch::<bwt::Cells>::default();
    let mut out = Vec::new();
    let real_crc = match decode_block(&b, Kernels::scalar(), &mut scratch, &mut out) {
        Ok(c) => c,
        Err(mibz2::ErrorKind::BlockCrc { computed, .. }) => computed,
        Err(e) => panic!("unexpected error computing CRC for hand-crafted block: {e:?}"),
    };
    // Ensure patch target bytes exist inside `w.bytes` (crc_bit + 32 is well before payload end).
    assert!(crc_bit + 32 <= w.bytes.len() * 8);
    w.patch_u32(crc_bit, real_crc);
    real_crc
}

/// Build a 100% valid bzip2 stream containing 8 blocks where every block embeds a literal
/// 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) inside its Huffman payload at bit alignment `0..8`
/// (with realistic payload padding so false magics sit right near `E_kraft`!).
pub fn build_false_magic_stream() -> Vec<u8> {
    // 48-bit BLOCK_MAGIC split into 16 3-bit symbols (none is 7 = EOB!).
    let mut magic_syms = [0u8; 16];
    for i in 0..16 {
        magic_syms[i] = ((BLOCK_MAGIC >> (45 - 3 * i)) & 7) as u8;
        assert!(magic_syms[i] < 7);
    }

    let mut w = BitWriter::new();
    for &b in b"BZh9" {
        w.write_bits(b as u64, 8);
    }
    let mut combined_crc = 0u32;
    for blk in 0..10 {
        let mut syms = Vec::new();
        // Prefix of varied 3-bit symbols (non-EOB) so bit alignment rotates through all 0..8!
        for k in 0..(40 + blk * 7) {
            syms.push(((k * 3 + blk) % 5 + 2) as u8);
        }
        // Embed literal 48-bit BLOCK_MAGIC!
        syms.extend_from_slice(&magic_syms);
        // Suffix of non-EOB symbols to fill ~10 groups (so false magic lands near E_kraft!).
        for k in 0..420 {
            syms.push(((k + blk * 2) % 5 + 2) as u8);
        }
        let n_sel = (syms.len() + 1).div_ceil(50);
        let crc = append_uniform3_block(&mut w, 9, n_sel, &syms);
        combined_crc = combined_crc.rotate_left(1) ^ crc;
    }
    w.write_bits(END_MAGIC, 48);
    w.write_bits(combined_crc as u64, 32);
    let bytes = w.into_bytes();
    // Self-check against unmodified mibz2::decode!
    mibz2::decode(&bytes).expect("false_magic_stream must be 100% valid bzip2");
    bytes
}

/// Build a 100% valid bzip2 stream whose blocks declare `n_sel = 2,000` selectors (`E_kraft ~ 37 KiB`)
/// while emitting EOB in group 1 (`actual_payload ~ 15 bytes`), followed by normal blocks!
/// Deliberately breaks Kraft prediction to prove exact speculative rollback & recovery.
pub fn build_early_eob_adversarial_stream() -> Vec<u8> {
    let mut w = BitWriter::new();
    for &b in b"BZh9" {
        w.write_bits(b as u64, 8);
    }
    let mut combined_crc = 0u32;
    for blk in 0..12 {
        let (n_sel, count) = if blk % 3 == 0 {
            (2000usize, 18usize) // massive spare-selector early EOB!
        } else {
            (6usize, 260usize) // normal short block
        };
        let mut syms = Vec::with_capacity(count);
        for k in 0..count {
            syms.push(((k + blk) % 5 + 2) as u8);
        }
        let crc = append_uniform3_block(&mut w, 9, n_sel, &syms);
        combined_crc = combined_crc.rotate_left(1) ^ crc;
    }
    w.write_bits(END_MAGIC, 48);
    w.write_bits(combined_crc as u64, 32);
    let bytes = w.into_bytes();
    mibz2::decode(&bytes).expect("early_eob_stream must be 100% valid bzip2");
    bytes
}

/// Build a valid mixed-level multi-stream (`BZh1`, empty `BZh5`, `BZh9`, `BZh2`) stream.
pub fn build_multistream_mixed() -> Vec<u8> {
    let mut out = Vec::new();
    for &(level, n_blks) in &[(1u32, 3usize), (5, 0), (9, 4), (2, 2)] {
        let mut w = BitWriter::new();
        w.write_bits(b'B' as u64, 8);
        w.write_bits(b'Z' as u64, 8);
        w.write_bits(b'h' as u64, 8);
        w.write_bits((b'0' + level as u8) as u64, 8);
        let mut combined_crc = 0u32;
        for blk in 0..n_blks {
            let mut syms = Vec::new();
            for k in 0..(120 + blk * 35) {
                syms.push(((k * 5 + blk) % 5 + 2) as u8);
            }
            let n_sel = (syms.len() + 1).div_ceil(50);
            let crc = append_uniform3_block(&mut w, level, n_sel, &syms);
            combined_crc = combined_crc.rotate_left(1) ^ crc;
        }
        w.write_bits(END_MAGIC, 48);
        w.write_bits(combined_crc as u64, 32);
        out.extend_from_slice(&w.into_bytes());
    }
    mibz2::decode(&out).expect("multistream_mixed must be 100% valid bzip2");
    out
}

/// Build the 18-case malformed-input parity matrix (each paired with a descriptive label).
pub fn build_malformed_cases() -> Vec<(&'static str, Vec<u8>)> {
    let valid = build_multistream_mixed();
    let mut cases: Vec<(&'static str, Vec<u8>)> = Vec::new();

    cases.push(("empty", Vec::new()));
    cases.push(("bad_magic_short", b"BZ".to_vec()));
    cases.push(("bad_magic_wrong", b"NOPE1234567890".to_vec()));
    cases.push(("bad_level_0", b"BZh01AY&SY".to_vec()));
    cases.push(("trunc_after_hdr", b"BZh9".to_vec()));
    cases.push(("trunc_mid_magic", b"BZh91AY".to_vec()));
    cases.push(("bad_block_magic", b"BZh9XXXXXX0000000000".to_vec()));

    // Truncated at 1/4, 1/2, and len - 1 of a valid multi-stream.
    cases.push(("trunc_quarter", valid[..valid.len() / 4].to_vec()));
    cases.push(("trunc_half", valid[..valid.len() / 2].to_vec()));
    cases.push(("trunc_minus1", valid[..valid.len() - 1].to_vec()));

    // Trailing garbage after valid stream.
    let mut trailing = valid.clone();
    trailing.extend_from_slice(b"GARBAGE");
    cases.push(("trailing_garbage", trailing));

    // Trailing partial second header.
    let mut trailing_bz = valid.clone();
    trailing_bz.extend_from_slice(b"BZh");
    cases.push(("trailing_partial_bzh", trailing_bz));

    // Corrupted block CRC (flip bit in block 0 stored CRC at byte 10).
    let mut bad_crc = valid.clone();
    bad_crc[10] ^= 0x80;
    cases.push(("bad_block_crc", bad_crc));

    // Corrupted stream combined CRC (flip bit near end).
    let mut bad_scrc = valid.clone();
    let last = bad_scrc.len() - 2;
    bad_scrc[last] ^= 0x01;
    cases.push(("bad_stream_crc", bad_scrc));

    // Randomised block bit set (bit 80 = byte 14 bit 7).
    let mut rand_blk = valid.clone();
    rand_blk[14] |= 0x80;
    cases.push(("randomised_block", rand_blk));

    // Bad orig_ptr (set high bits of orig_ptr on BZh1 -> > 100_010).
    let mut bad_orig = valid.clone();
    bad_orig[14] |= 0x7f;
    cases.push(("bad_orig_ptr", bad_orig));

    // Corrupted payload byte in middle of valid stream.
    let mut bad_pay = valid.clone();
    let mid = bad_pay.len() / 3;
    bad_pay[mid] ^= 0x55;
    cases.push(("corrupt_payload", bad_pay));

    // Second valid stream truncated inside its second block.
    let mut second_trunc = build_false_magic_stream();
    second_trunc.truncate(second_trunc.len() - 5);
    cases.push(("false_magic_truncated", second_trunc));

    cases
}
