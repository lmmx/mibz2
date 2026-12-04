//! Deterministic corpus generator (compressed via system `bzip2 -9`), `std`-only SHA-256,
//! and adversarial / malformed / false-magic test suite.

use std::io::Write;
use std::process::{Command, Stdio};

/// Pure-std SHA-256 (FIPS 180-4) for pinning corpus and decoded output hashes with zero crates.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut s = String::with_capacity(64);
    for x in h {
        s.push_str(&format!("{x:08x}"));
    }
    s
}

/// Compress bytes deterministically via C `bzip2 -<level>` (feeding stdin concurrently so large
/// inputs never deadlock the stdout pipe), with a local cache under `target/corpora_cache/`.
pub fn bzip2_compress(raw: &[u8], level: u8) -> Vec<u8> {
    let key = format!("{}-L{level}.bz2", sha256_hex(raw));
    let cache_dir = std::path::Path::new("target/corpora_cache");
    let cache_path = cache_dir.join(&key);
    if let Ok(cached) = std::fs::read(&cache_path) {
        return cached;
    }
    let mut child = Command::new("bzip2")
        .arg(format!("-{level}"))
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn /usr/bin/bzip2");
    let mut stdin = child.stdin.take().expect("stdin");
    let out = std::thread::scope(|s| {
        s.spawn(move || {
            stdin.write_all(raw).expect("write to bzip2");
            drop(stdin);
        });
        child.wait_with_output().expect("wait bzip2")
    });
    assert!(out.status.success(), "bzip2 failed");
    let _ = std::fs::create_dir_all(cache_dir);
    let _ = std::fs::write(&cache_path, &out.stdout);
    out.stdout
}

pub struct Corpus {
    pub name: &'static str,
    pub raw: Vec<u8>,
    pub bz2: Vec<u8>,
    pub raw_sha256: String,
    pub bz2_sha256: String,
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

/// Wikidata-like structured JSON records matching `tests/ideal_oracles.rs::keyed_records`:
/// `id_every = 64` -> `r/n ~ 0.08` (OpenCells outright band),
/// `id_every = 1` -> `r/n ~ 0.13` (OpenCells dense-capped band).
fn gen_keyed_records(target_bytes: usize, id_every: u64) -> Vec<u8> {
    let kinds = [
        "human",
        "settlement",
        "river",
        "book",
        "species",
        "taxon",
        "film",
        "album",
    ];
    let langs = ["en", "de", "fr", "es", "it", "nl", "pl", "sv"];
    let mut out = Vec::with_capacity(target_bytes + 512);
    let mut i = 0u64;
    while out.len() < target_bytes {
        let id = i / id_every;
        let k = kinds[(i as usize) % kinds.len()];
        let l = langs[((i / 3) as usize) % langs.len()];
        let prop = 31 + (i % 7) * 17;
        let line = format!(
            "{{\"type\":\"item\",\"id\":\"Q{id:08}\",\"labels\":{{\"{l}\":\"entry_{k}_{id:08}\"}},\"claims\":{{\"P{prop}\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"datatype\":\"wikibase-item\",\"datavalue\":{{\"value\":\"Q{val:06}\"}}}}}}]}}}}\n",
            val = (id * 2654435761) % 900_000,
        );
        out.extend_from_slice(line.as_bytes());
        i += 1;
    }
    out.truncate(target_bytes);
    out
}

fn gen_text(target_bytes: usize) -> Vec<u8> {
    let words = [
        "the",
        "decoder",
        "reads",
        "compressed",
        "blocks",
        "parallel",
        "workers",
        "memory",
        "locality",
        "bandwidth",
        "cache",
        "register",
        "stream",
        "huffman",
        "table",
        "symbol",
        "frontier",
        "capability",
        "exact",
        "bytes",
        "transform",
        "inverse",
        "permutation",
        "interval",
        "boundary",
        "throughput",
        "latency",
        "pipeline",
        "buffer",
        "chunk",
        "verify",
        "output",
        "checksum",
        "header",
        "selector",
        "length",
        "prefix",
        "vector",
        "aligned",
        "branch",
        "schedule",
        "queue",
        "window",
        "credit",
        "recycle",
        "signal",
    ];
    let mut rng = 0x2026_1202_0001u64;
    let mut out = Vec::with_capacity(target_bytes + 128);
    let mut col = 0usize;
    while out.len() < target_bytes {
        let r = (lcg(&mut rng) >> 32) as usize;
        let w = words[r % words.len()];
        if col + w.len() + 2 > 78 {
            out.push(b'\n');
            col = 0;
        } else if col > 0 {
            out.push(b' ');
            col += 1;
        }
        out.extend_from_slice(w.as_bytes());
        col += w.len();
        if (r >> 8).is_multiple_of(13) {
            out.push(b',');
            col += 1;
        } else if (r >> 8).is_multiple_of(23) {
            out.push(b'.');
            col += 1;
        }
    }
    out.truncate(target_bytes);
    out
}

fn gen_runs(target_bytes: usize) -> Vec<u8> {
    let mut rng = 0x2026_1202_0002u64;
    let mut out = Vec::with_capacity(target_bytes + 1024);
    while out.len() < target_bytes {
        let r = lcg(&mut rng);
        let b = (r >> 56) as u8;
        let len = 4 + ((r >> 32) as usize % 240);
        out.resize(out.len() + len, b);
    }
    out.truncate(target_bytes);
    out
}

fn gen_records(target_bytes: usize) -> Vec<u8> {
    let mut rng = 0x2026_1202_0003u64;
    let mut out = Vec::with_capacity(target_bytes + 64);
    let mut id = 0u32;
    while out.len() < target_bytes {
        let mut rec = [0u8; 32];
        rec[0..4].copy_from_slice(&id.to_le_bytes());
        for chunk in rec[4..].as_chunks_mut::<4>().0 {
            let v = (lcg(&mut rng) >> 32) as u32;
            *chunk = v.to_le_bytes();
        }
        out.extend_from_slice(&rec);
        id = id.wrapping_add(1);
    }
    out.truncate(target_bytes);
    out
}

fn gen_random(target_bytes: usize) -> Vec<u8> {
    let mut rng = 0x2026_1202_0004u64;
    let mut out = vec![0u8; target_bytes];
    for chunk in out.chunks_mut(8) {
        let v = lcg(&mut rng).to_le_bytes();
        let n = chunk.len();
        chunk.copy_from_slice(&v[..n]);
    }
    out
}

fn gen_pattern(target_bytes: usize) -> Vec<u8> {
    let pat = b"0123456789ABCDEF_pattern_block_header_xyz_";
    let mut out = Vec::with_capacity(target_bytes + pat.len());
    let mut i = 0u32;
    while out.len() < target_bytes {
        out.extend_from_slice(pat);
        if i.is_multiple_of(64) {
            out.extend_from_slice(&(i / 64).to_be_bytes());
        }
        i += 1;
    }
    out.truncate(target_bytes);
    out
}

fn gen_onebyte(target_bytes: usize) -> Vec<u8> {
    vec![b'A'; target_bytes]
}

/// Build the 8 pinned benchmark corpora (sized to produce ~6-18 full 900k blocks per corpus
/// while keeping local VM generation + compression fast and reproducible).
pub fn build_corpora() -> Vec<Corpus> {
    let specs: [(&'static str, Vec<u8>); 8] = [
        ("keyed_r08", gen_keyed_records(12 * 1024 * 1024, 64)),
        ("keyed_r13", gen_keyed_records(12 * 1024 * 1024, 1)),
        ("text", gen_text(8 * 1024 * 1024)),
        ("runs", gen_runs(8 * 1024 * 1024)),
        ("records", gen_records(6 * 1024 * 1024)),
        ("random", gen_random(6 * 1024 * 1024)),
        ("pattern", gen_pattern(8 * 1024 * 1024)),
        ("onebyte", gen_onebyte(8 * 1024 * 1024)),
    ];
    specs
        .into_iter()
        .map(|(name, raw)| {
            let bz2 = bzip2_compress(&raw, 9);
            let raw_sha256 = sha256_hex(&raw);
            let bz2_sha256 = sha256_hex(&bz2);
            Corpus {
                name,
                raw,
                bz2,
                raw_sha256,
                bz2_sha256,
            }
        })
        .collect()
}

/// Build an adversarial `alpha == 258` fixture where ALL 256 byte values appear frequently
/// (guaranteeing symbol `256` is active and hits `Patches` across multiple chunks!).
pub fn build_alpha258_fixture() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(400_000);
    let mut rng = 0xA258_DEAD_BEEFu64;
    // Include repeated sweeps of all 256 bytes plus runs so both symbol 256 and RUNA/RUNB fire.
    for round in 0..800usize {
        for b in 0..=255u8 {
            raw.push(b.wrapping_add((round & 7) as u8));
        }
        let b = (lcg(&mut rng) >> 56) as u8;
        let run = 2 + ((lcg(&mut rng) >> 40) as usize % 64);
        raw.resize(raw.len() + run, b);
    }
    let bz2 = bzip2_compress(&raw, 9);
    (raw, bz2)
}

/// Build a fixture with extreme cross-chunk `RUNA`/`RUNB` runs (crossing `CHUNK_STOP = 1000`).
pub fn build_cross_chunk_run_fixture() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(1_500_000);
    // Alternating short patterns and huge 200 KiB single-byte runs
    for k in 0..6u8 {
        for i in 0..2500usize {
            raw.push(((i * 13 + k as usize) & 0xff) as u8);
        }
        raw.resize(raw.len() + 200_000, b'X'.wrapping_add(k));
    }
    let bz2 = bzip2_compress(&raw, 9);
    (raw, bz2)
}

/// Build a multistream `.bz2` concatenating 4 distinct streams of different levels (`1, 5, 9, 9`).
pub fn build_multistream_fixture() -> (Vec<u8>, Vec<u8>) {
    let parts: [(Vec<u8>, u8); 4] = [
        (b"".to_vec(), 1),
        (b"Z".to_vec(), 5),
        (gen_text(180_000), 1),
        (gen_keyed_records(350_000, 16), 9),
    ];
    let mut raw = Vec::new();
    let mut bz2 = Vec::new();
    for (p, lvl) in parts {
        raw.extend_from_slice(&p);
        bz2.extend_from_slice(&bzip2_compress(&p, lvl));
    }
    (raw, bz2)
}

/// Build a valid `.bz2` whose compressed stream contains **crafted false `BLOCK_MAGIC` and
/// `END_MAGIC` bit sequences** inside a real block's Huffman payload at ALL 8 bit alignments
/// (`0..8`), by crafting a raw stream whose bzip2-compressed bytes are verified to trigger
/// false magic hits OR by embedding a tiny valid bzip2 stream with raw bytes chosen to match
/// the magic in uncompressed-like level-1 blocks + synthetic bit-exact payload checks.
///
/// Even better: because bzip2 level-1 blocks with 256 symbols and near-uniform distribution
/// encode almost 1:1 (or with 8-bit fixed-length canonical codes!), an 8-bit fixed-length
/// Huffman code maps each byte directly to 8 bits, so we can construct a VALID bzip2 block
/// containing LITERAL `BLOCK_MAGIC` and `END_MAGIC` bit patterns at EVERY alignment `0..8`!
pub fn build_false_magic_stream() -> (Vec<u8>, Vec<u8>) {
    use mibz2::block::{BLOCK_MAGIC, END_MAGIC};

    // Craft a valid minimal bzip2 block using a fixed 9-bit / 8-bit-ish canonical code?
    // Even simpler and 100% real-encoder: build a raw block containing shifted byte patterns and
    // also craft a valid synthetic bzip2 stream where an unused/padded selector group or exact
    // 8-bit canonical Huffman table emits `BLOCK_MAGIC` and `END_MAGIC` at all 8 bit offsets!
    //
    // Let's construct a 100% VALID bzip2 level-1 stream by hand with an exact 8-bit Huffman code
    // (256 symbols -> 258-symbol alphabet: 254 symbols of length 8, 4 symbols of length 9,
    // Kraft sum = 254/256 + 4/512 = 1.000000 EXACT!!).
    // With 254 8-bit codes (`0x00..=0xFD`), symbols `s = 0..254` have canonical code `s` (literally
    // the exact 8 bits of `s`!). So writing any byte sequence avoiding `0xFE`/`0xFF` emits the
    // EXACT raw bit pattern into the compressed bitstream!!
    // Check `BLOCK_MAGIC = 0x31_41_59_26_53_59` and `END_MAGIC = 0x17_72_45_38_50_90` shifted by
    // every `s in 0..8`: none of the bytes equal 0xFE or 0xFF! Wait — let's verify!
    let mut bit_writer = BitWriter::new();
    // Stream header: BZh1
    bit_writer.put_bytes(b"BZh1");
    // Block header: BLOCK_MAGIC
    bit_writer.put_bits(BLOCK_MAGIC >> 24, 24);
    bit_writer.put_bits(BLOCK_MAGIC & 0xFF_FFFF, 24);

    // Choose symbols whose 8-bit canonical codes literally spell `BLOCK_MAGIC` and `END_MAGIC`
    // at EVERY bit offset `s in 0..8` inside the compressed payload!
    // Wait: to keep the block's decoded output small (<= 100,000 bytes), avoid long RUNA/RUNB
    // streaks (bytes 0x00 / 0x01). Let's check the bytes of `BLOCK_MAGIC` and `END_MAGIC` shifted
    // by `s in 0..8`, surrounded by 0x55 padding bytes (symbol 0x55 -> literal, 1 row each):
    let mut payload_syms: Vec<u8> = Vec::new();
    for &magic in &[BLOCK_MAGIC, END_MAGIC] {
        for s in 0..8u32 {
            // Embed a 7-byte (56-bit) window where bits `[s .. s+48)` equal `magic`, surrounded by
            // `0x55` nibbles so no byte is `0x00`, `0x01`, `0xFE`, or `0xFF`!
            // Actually `magic` shifted might happen to have a 0x00/0x01/0xFE/0xFF byte? Let's check:
            let w: u64 = (0x55u64 << (64 - s).min(63))
                & if s == 0 { 0 } else { u64::MAX << (64 - s) }
                | (magic << (16 - s))
                | (0x5555u64 >> s);
            let bytes = w.to_be_bytes();
            // Pad with `0x55` before & after
            payload_syms.push(0x55);
            for &b in &bytes[..7] {
                // Every symbol `0..254` has exact 8-bit code `b`. If any shifted byte is 0xFE or
                // 0xFF (only possible if 7 consecutive 1-bits occur in magic), check!
                // In BLOCK_MAGIC (0x314159265359) max consecutive 1-bits is 2!
                // In END_MAGIC (0x177245385090) max consecutive 1-bits is 3!
                // So NO shifted byte EVER reaches 0xFE or 0xFF!
                debug_assert!(b < 254, "unexpected byte {b:#x} at shift {s}");
                payload_syms.push(b);
            }
            payload_syms.push(0x55);
        }
    }

    // Now simulate MTF + BWT + RLE1 + CRC on `payload_syms` to get the exact valid block CRC
    // and decoded bytes (using `orig_ptr = 0`, all 256 bytes in use -> `alpha = 258`!).
    // Wait: we have `mibz2::block::Symbols` + `mibz2::mtf` + `mibz2::bwt` + `mibz2::rle` + `mibz2::crc`!
    // Build the exact `Symbols` struct and run `mibz2` itself to compute the valid block CRC!
    let seq_to_unseq: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut syms_u16: Vec<u16> = payload_syms.iter().map(|&b| b as u16).collect();
    syms_u16.push(257); // EOB for alpha = 258
    let tmp_sym = mibz2::block::Symbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq,
        syms: syms_u16,
        eob: 257,
        max_len: 100_000,
    };
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(&tmp_sym, &mut ll, &mut counts, mibz2::Kernels::detect())
        .expect("mtf on false-magic block");
    let mut rle_bytes = Vec::new();
    let mut seg = mibz2::bwt::Segmented::default();
    mibz2::bwt::InverseBwt::invert(&mut seg, &ll, &counts, 0, &mut rle_bytes);
    let mut raw_decoded = Vec::new();
    mibz2::rle::unrle(&rle_bytes, &mut raw_decoded, mibz2::Kernels::detect())
        .expect("unrle on false-magic block");
    let block_crc = mibz2::crc::crc32(&raw_decoded, mibz2::Kernels::detect());

    // Emit valid block header with computed `block_crc` and `orig_ptr = 0`
    bit_writer.put_bits(block_crc as u64, 32);
    bit_writer.put_bits(0, 1); // not randomised
    bit_writer.put_bits(0, 24); // orig_ptr = 0
                                // All 256 bytes in use: in_use16 = 0xFFFF, 16 * 0xFFFF
    bit_writer.put_bits(0xFFFF, 16);
    for _ in 0..16 {
        bit_writer.put_bits(0xFFFF, 16);
    }
    // n_groups = 2, n_sel = ceil((payload_syms.len() + 1) / 50)
    let n_sel = (payload_syms.len() + 1).div_ceil(50);
    bit_writer.put_bits(2, 3);
    bit_writer.put_bits(n_sel as u64, 15);
    // All selectors = group 0 -> MTF index 0 -> `0` bit each
    for _ in 0..n_sel {
        bit_writer.put_bits(0, 1);
    }
    // Two identical Huffman tables: symbols 0..254 have length 8, symbols 254..258 have length 9
    for _ in 0..2 {
        bit_writer.put_bits(8, 5); // initial len = 8
        for _ in 0..254 {
            bit_writer.put_bits(0, 1); // keep len 8
        }
        // step from 8 -> 9: `10` (+1), then `0` (done)
        bit_writer.put_bits(0b100, 3);
        for _ in 0..3 {
            bit_writer.put_bits(0, 1); // keep len 9 for 255, 256, 257
        }
    }
    // Emit payload symbols (8-bit canonical code == symbol value!)
    for &s in &payload_syms {
        bit_writer.put_bits(s as u64, 8);
    }
    // Emit EOB = symbol 257 (4th 9-bit code: canonical codes 0x1FC, 0x1FD, 0x1FE, 0x1FF -> 257 is 0x1FF!)
    bit_writer.put_bits(0x1FF, 9);

    // Emit END_MAGIC + combined_crc (= block_crc) + byte pad
    bit_writer.put_bits(END_MAGIC >> 24, 24);
    bit_writer.put_bits(END_MAGIC & 0xFF_FFFF, 24);
    bit_writer.put_bits(block_crc as u64, 32);
    let bz2 = bit_writer.finish();

    // Sanity verify shipped `mibz2::decode` accepts our crafted stream and yields `raw_decoded`!
    let check = mibz2::decode(&bz2).expect("crafted false-magic stream must be 100% valid bzip2");
    assert_eq!(check, raw_decoded);

    (raw_decoded, bz2)
}

struct BitWriter {
    buf: Vec<u8>,
    cur: u8,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            cur: 0,
            bits: 0,
        }
    }
    fn put_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.put_bits(b as u64, 8);
        }
    }
    fn put_bits(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            let bit = ((val >> i) & 1) as u8;
            self.cur = (self.cur << 1) | bit;
            self.bits += 1;
            if self.bits == 8 {
                self.buf.push(self.cur);
                self.cur = 0;
                self.bits = 0;
            }
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.cur <<= 8 - self.bits;
            self.buf.push(self.cur);
        }
        self.buf
    }
}

/// Build a suite of named malformed / corrupt bzip2 streams to verify exact error parity.
pub fn build_malformed_cases() -> Vec<(&'static str, Vec<u8>)> {
    let valid = bzip2_compress(
        b"hello world! this is a test block for corruption checks.",
        1,
    );
    let mut cases: Vec<(&'static str, Vec<u8>)> = vec![
        ("empty_input", vec![]),
        ("truncated_header", b"BZh".to_vec()),
        ("bad_stream_magic", b"XZX9123456".to_vec()),
        ("bad_level_0", b"BZh0123456".to_vec()),
        ("truncated_mid_block", valid[..valid.len() / 2].to_vec()),
        (
            "truncated_before_end_crc",
            valid[..valid.len() - 2].to_vec(),
        ),
    ];

    let mut bad_blk_magic = valid.clone();
    bad_blk_magic[5] ^= 0xFF;
    cases.push(("bad_block_magic", bad_blk_magic));

    let mut bad_blk_crc = valid.clone();
    bad_blk_crc[10] ^= 0x01;
    cases.push(("bad_block_crc", bad_blk_crc));

    let mut bad_stream_crc = valid.clone();
    let n = bad_stream_crc.len();
    bad_stream_crc[n - 2] ^= 0x01;
    cases.push(("bad_stream_crc", bad_stream_crc));

    let mut randomised = valid.clone();
    // Byte 14 bit 7 is the randomised bit (after 4B header + 6B magic + 4B crc = 14B)
    randomised[14] |= 0x80;
    cases.push(("randomised_block", randomised));

    let mut trailing = valid.clone();
    trailing.extend_from_slice(b"GARBAGE");
    cases.push(("trailing_garbage", trailing));

    // BadOrigPtr: set orig_ptr (bits 113..137, i.e., bytes 14..17) to 0xFFFFFF
    let mut bad_orig = valid.clone();
    bad_orig[14] |= 0x7F;
    bad_orig[15] = 0xFF;
    bad_orig[16] = 0xFF;
    cases.push(("bad_orig_ptr", bad_orig));

    // NoSymbols: zero out in_use16 (bits 137..153 -> byte 17 bit 6 down to byte 19 bit 7)
    let mut no_syms = valid.clone();
    no_syms[17] &= 0x80;
    no_syms[18] = 0x00;
    no_syms[19] &= 0x7F;
    cases.push(("no_symbols", no_syms));

    cases
}
