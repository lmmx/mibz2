#![forbid(unsafe_code)]

//! Deterministic corpus loaders & SHA-256 verification (100% `#![forbid(unsafe_code)]`).
//!
//! - Reconstructs the canonical pinned `wikidata.bz2` directly from `origin/bench-data`
//!   windows (`w00.bin..w11.bin`), checking its exact SHA-256 against `bench/wikidata.json`
//!   (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
//! - Builds deterministic guard corpora (`text`, `runs`, `records`, `random`, `onebyte`)
//!   compressed with `bzip2 -9`.
//! - Extracts block-level `(records, n, orig_ptr, open_admitted, expected_ibwt, crc)` for
//!   paired `C+E` and end-to-end `C+E+R` verification and benchmarking.

use bzip2::write::BzEncoder;
use bzip2::Compression;
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::InverseBwt;
use mibz2::{decode_block, Kernels, Scratch};
use std::io::Write;
use std::path::Path;

pub const WIKIDATA_CORPUS_SHA256: &str =
    "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

/// Minimal pure-Rust SHA-256 (`#![forbid(unsafe_code)]`, FIPS 180-4).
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
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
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
    for word in h {
        s.push_str(&format!("{word:08x}"));
    }
    s
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.buf >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.buf << (8 - self.bits)) as u8);
        }
        self.out
    }
}

/// Build or load canonical `wikidata.bz2` from `windows_dir` (`w00.bin..w11.bin`), verifying
/// its exact `bench/wikidata.json` SHA-256.
pub fn load_or_build_wikidata_bz2(windows_dir: &Path, cache_path: &Path) -> Vec<u8> {
    if cache_path.exists() {
        let data = std::fs::read(cache_path).expect("read cached wikidata.bz2");
        let digest = sha256_hex(&data);
        assert_eq!(
            digest, WIKIDATA_CORPUS_SHA256,
            "cached wikidata.bz2 digest mismatch"
        );
        return data;
    }
    let mut combined = Vec::with_capacity(12 * 1024 * 1024);
    let mut scratch: Scratch = Scratch::default();
    let mut want = Vec::new();
    for wi in 0..12 {
        let path = windows_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24) | (br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            panic!("no BLOCK_MAGIC in {path:?}");
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("decode {path:?} at {bit}: {k}"));
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("scan {path:?} at {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(u64::from(c), 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(u64::from(br.bits(n)), n);
                left -= u64::from(n);
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(u64::from(mibz2::combine(blocks.iter().map(|b| b.2))), 32);
        combined.extend_from_slice(&w.finish());
    }
    let digest = sha256_hex(&combined);
    assert_eq!(
        digest, WIKIDATA_CORPUS_SHA256,
        "built wikidata.bz2 SHA-256 mismatch: got {digest}"
    );
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(cache_path, &combined).expect("write cached wikidata.bz2");
    combined
}

/// One parsed bzip2 block ready for BWT inversion benchmarking & verification.
pub struct BlockCase {
    pub index: usize,
    pub runs: mibz2::runs::Runs,
    pub n: usize,
    pub orig_ptr: u32,
    pub open_admitted: bool,
    #[allow(dead_code)]
    pub crc: u32,
    pub expected_ibwt_sha256: String,
}

/// Exact replica of `OpenCells` admission predicate (matches `src/open.rs:961-1035`).
fn is_open_admitted(records: &[u16], n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || p as usize >= n {
        return false;
    }
    let r = records.len();
    if r * 64 < n || r * 100 >= n * 21 {
        return false;
    }
    if r * 10 < n {
        return true; // OPEN_OUTRIGHT
    }
    let m_cap = 256_000u32.min((n as u64 * 27 / 100) as u32);
    let mut m = 0u32;
    let mut strips = 0usize;
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < r {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < r && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        let end = pos + w;
        if w > 16 && pos <= p && p < end {
            if pos < p {
                strips += 1;
            }
            m += 1;
            if p + 1 < end {
                strips += 1;
            }
        } else if w <= 16 {
            m += w;
        } else {
            strips += 1;
        }
        if m > m_cap || strips > 16_384 {
            return false;
        }
        pos = end;
    }
    true
}

/// Scan every block in a (single or multi-stream) `.bz2` buffer into `Vec<BlockCase>`,
/// recording each block's exact `mibz2::bwt::OpenCells` output SHA-256.
pub fn extract_blocks(bz2: &[u8]) -> Vec<BlockCase> {
    let kernels = Kernels::detect();
    let mut open_ref = mibz2::bwt::OpenCells::default();
    let mut ibwt_out = Vec::new();
    let mut blocks = Vec::new();

    let mut pos = 0usize;
    let mut idx = 0usize;
    while pos < bz2.len() {
        assert!(
            bz2.len() - pos >= 4 && &bz2[pos..pos + 3] == b"BZh",
            "expected BZh header at byte {pos}"
        );
        let level = (bz2[pos + 3] - b'0') as u32;
        let mut bit = (pos as u64 + 4) * 8;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(bz2, bit);
            match read_item(&mut br, level, syms).expect("read_item") {
                Item::Block(b) => {
                    bit = br.bit_pos();
                    let mut runs_buf = mibz2::runs::Runs::default();
                    let n = mibz2::runs::front(&b, &mut runs_buf, kernels).expect("runs::front");
                    let admitted = is_open_admitted(runs_buf.records(), n, b.orig_ptr);
                    open_ref.invert_runs(&runs_buf, n, b.orig_ptr, &mut ibwt_out, kernels);
                    let expected_ibwt_sha256 = sha256_hex(&ibwt_out);
                    blocks.push(BlockCase {
                        index: idx,
                        runs: runs_buf,
                        n,
                        orig_ptr: b.orig_ptr,
                        open_admitted: admitted,
                        crc: b.crc,
                        expected_ibwt_sha256,
                    });
                    idx += 1;
                    syms = b.syms;
                }
                Item::End(_) => {
                    pos = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
            }
        }
    }
    blocks
}

fn bz2_compress(raw: &[u8]) -> Vec<u8> {
    let mut enc = BzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(raw).expect("bz2 write");
    enc.finish().expect("bz2 finish")
}

/// Deterministic guard corpora matching `fused-scan-mtf` / `transport-geometry` style.
pub fn build_guard_corpora(repo_root: &Path) -> Vec<(&'static str, Vec<u8>)> {
    // 1. text: deterministic concatenation of pinned repo source files up to ~6 MiB
    let mut text_raw = Vec::with_capacity(6 * 1024 * 1024);
    let src_files = [
        "src/open.rs",
        "src/open/endpoint.rs",
        "src/open/lanes.rs",
        "src/open/outq.rs",
        "src/bwt.rs",
        "src/parallel.rs",
        "src/block.rs",
        "src/huff.rs",
        "frontier/README.md",
        "frontier/SWARM.md",
    ];
    while text_raw.len() < 6 * 1024 * 1024 {
        for rel in &src_files {
            if let Ok(bytes) = std::fs::read(repo_root.join(rel)) {
                text_raw.extend_from_slice(&bytes);
                if text_raw.len() >= 6 * 1024 * 1024 {
                    break;
                }
            }
        }
    }
    text_raw.truncate(6 * 1024 * 1024);

    // 2. runs: long repetitive runs (~4 MiB)
    let mut runs_raw = Vec::with_capacity(4 * 1024 * 1024);
    let mut s = 0x1234_5678_9abc_def0u64;
    while runs_raw.len() < 4 * 1024 * 1024 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let b = (s & 0x3f) as u8 + b' ';
        let len = ((s >> 8) % 200 + 20) as usize;
        let take = len.min(4 * 1024 * 1024 - runs_raw.len());
        runs_raw.extend(std::iter::repeat_n(b, take));
    }

    // 3. records: structured semi-random records (~3 MiB)
    let mut rec_raw = Vec::with_capacity(3 * 1024 * 1024);
    let mut id = 0u32;
    s = 0xfedc_ba98_7654_3210u64;
    while rec_raw.len() < 3 * 1024 * 1024 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let line = format!(
            "{{\"id\":\"Q{}\",\"type\":\"item\",\"v\":{:08x},\"tag\":\"{}\"}}\n",
            id,
            (s as u32),
            match s & 3 {
                0 => "en",
                1 => "de",
                2 => "fr",
                _ => "es",
            }
        );
        rec_raw.extend_from_slice(line.as_bytes());
        id += 1;
    }
    rec_raw.truncate(3 * 1024 * 1024);

    // 4. random: incompressible PRNG bytes (~2 MiB)
    let mut rand_raw = Vec::with_capacity(2 * 1024 * 1024);
    s = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..(2 * 1024 * 1024 / 8) {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        rand_raw.extend_from_slice(&s.to_le_bytes());
    }

    // 5. onebyte: 2 MiB single byte
    let one_raw = vec![b'A'; 2 * 1024 * 1024];

    vec![
        ("text", bz2_compress(&text_raw)),
        ("runs", bz2_compress(&runs_raw)),
        ("records", bz2_compress(&rec_raw)),
        ("random", bz2_compress(&rand_raw)),
        ("onebyte", bz2_compress(&one_raw)),
    ]
}
