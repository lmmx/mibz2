#!/usr/bin/env python3
"""Verify mixed-stream dual-table retention (A B A C B A B A), refusal/reuse, and malformed-input parity."""

import bz2
import hashlib
import random
import shutil
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE_SHA = "a60552acc7deef25c68515f50932acc87cb3634f"

RETENTION_TEST = r'''
use mibz2::bits::Bits;
use mibz2::block::{read_item_compact, CompactItem, SymBuf};
use mibz2::bwt::InverseBwt;
use mibz2::runs::{self, Runs};
use mibz2::Kernels;

fn decode_stream(path: &str, seg: &mut mibz2::bwt::Segmented, r: &mut Runs, k: Kernels) -> (Vec<u8>, usize, usize) {
    let data = std::fs::read(path).unwrap();
    assert_eq!(&data[0..3], b"BZh");
    let level = (data[3] - b'0') as u32;
    let mut br = Bits::at(&data, 32);
    let mut out = Vec::new();
    let mut tt_cap = 0;
    let mut aux_cap = 0;
    loop {
        match read_item_compact(&mut br, level, SymBuf::default()) {
            Ok((CompactItem::Block(b), _)) => {
                let n = runs::front_compact_pub(&b, r, k).unwrap();
                let mut blk = Vec::new();
                assert!(seg.invert_runs(r, n, b.orig_ptr, &mut blk, k));
                tt_cap = seg.tt_cap_bytes();
                aux_cap = seg.aux_cap_bytes();
                println!("block rows={n} tt_cap={tt_cap} aux_cap={aux_cap} total_link={} seg_cap={}",
                    tt_cap + aux_cap, seg.seg_cap_bytes());
                out.extend_from_slice(&blk);
            }
            Ok((CompactItem::End { .. }, _)) => break,
            Err(e) => panic!("decode error: {e:?}"),
        }
    }
    (out, tt_cap, aux_cap)
}

fn main() {
    let d = std::env::args().nth(1).unwrap();
    let k = Kernels::detect();
    let mut seg = mibz2::bwt::Segmented::default();
    let mut r = Runs::default();
    let seq = ["A", "B", "A", "C", "B", "A", "B", "A"];
    let mut total_bytes = 0usize;
    let mut max_link = 0usize;
    for (idx, tag) in seq.iter().enumerate() {
        let p = format!("{d}/mixed_{tag}.bz2");
        let ref_p = format!("{d}/mixed_{tag}.out");
        print!("step {idx} ({tag}): ");
        let (got, tt_cap, aux_cap) = decode_stream(&p, &mut seg, &mut r, k);
        let want = std::fs::read(&ref_p).unwrap();
        assert_eq!(got, want, "mismatch on step {idx} ({tag})");
        total_bytes += got.len();
        max_link = max_link.max(tt_cap + aux_cap);
    }
    println!("MIXED_OK total_bytes={total_bytes} max_link_bytes={max_link}");
}
'''

ERROR_HARNESS = r'''
use mibz2::BzReader;
use std::io::Read;

fn run_read(data: Vec<u8>, mode: &str) -> String {
    let mut buf = [0u8; 4096];
    let mut delivered = 0usize;
    let mut out = Vec::new();
    let mut r: Box<dyn Read> = match mode {
        "serial" => Box::new(BzReader::new(std::io::Cursor::new(data))),
        "par4" => Box::new(BzReader::parallel_workers(std::io::Cursor::new(data), 4, 4, mibz2::Kernels::detect(), true)),
        _ => panic!("bad mode"),
    };
    let mut errs = Vec::new();
    loop {
        match r.read(&mut buf) {
            Ok(0) => {
                errs.push("EOF".to_string());
                break;
            }
            Ok(n) => {
                delivered += n;
                out.extend_from_slice(&buf[..n]);
            }
            Err(e) => {
                errs.push(format!("{:?}:{}", e.kind(), e));
                if errs.len() >= 2 {
                    break;
                }
            }
        }
    }
    // Simple FNV-1a digest of delivered bytes (no external dep)
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in &out {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{mode} len={delivered} fnv={h:016x} events={}", errs.join("|"))
}

fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "bz2"))
        .collect();
    paths.sort();
    for p in paths {
        let data = std::fs::read(&p).unwrap();
        let name = p.file_name().unwrap().to_string_lossy();
        println!("{name} {}", run_read(data.clone(), "serial"));
        println!("{name} {}", run_read(data, "par4"));
    }
}
'''


def make_mixed_streams(out_dir: Path):
    """Exact A (eligible 899,950), B (genuine refusal 899,948), C (below min 99,992) streams."""
    out_dir.mkdir(parents=True, exist_ok=True)
    rng = random.Random(42)
    a_unit = rng.randbytes(179_990)
    b_unit = rng.randbytes(128_564)
    specs = {
        "A": a_unit * 5,
        "B": b_unit * 7,
        "C": b"ab" * 49_996,
    }
    for tag, raw in specs.items():
        (out_dir / f"mixed_{tag}.out").write_bytes(raw)
        (out_dir / f"mixed_{tag}.bz2").write_bytes(bz2.compress(raw, 9))
    return specs


def make_damage_corpus(out_dir: Path, text_bz2: Path, wiki_bz2: Path):
    """Generate ~60 valid & damaged compressed cases covering truncation, CRC, combined CRC,
    bit flips, header damage, empty, tiny, trailing garbage, and multi-stream concat."""
    out_dir.mkdir(parents=True, exist_ok=True)
    for old in out_dir.glob("*.bz2"):
        old.unlink()

    def write(name, data):
        (out_dir / f"{name}.bz2").write_bytes(data)

    # Valid base streams (including eligible forward-psi blocks!)
    rng = random.Random(999)
    prose = (b"the quick brown fox jumps over the lazy dog 0123456789\n" * 4000)
    big_text = bz2.compress(prose, 9)  # > 131,072 bytes, hits forward-psi
    small = bz2.compress(b"hello world", 9)
    empty = bz2.compress(b"", 9)
    one_byte = bz2.compress(b"x", 9)
    mixed_a = bz2.compress(rng.randbytes(179_990) * 5, 9)
    mixed_b = bz2.compress(rng.randbytes(128_564) * 7, 9)

    write("00_empty", empty)
    write("01_one_byte", one_byte)
    write("02_small", small)
    write("03_big_text", big_text)
    write("04_concat_ab", mixed_a + mixed_b)
    write("05_concat_ba", mixed_b + mixed_a)
    write("06_concat_empty_big", empty + big_text + empty)
    write("07_trailing_garbage", big_text + b"GARBAGE!")
    write("08_bad_header", b"BZh0" + big_text[4:])
    write("09_bad_magic", b"XXh9" + big_text[4:])
    write("10_not_bz2", b"hello this is not bzip2 at all")
    write("11_empty_file", b"")

    # Truncations across big_text, mixed_a, mixed_b
    for i, cut in enumerate([1, 3, 4, 10, 50, len(big_text) // 2, len(big_text) - 5, len(big_text) - 1]):
        write(f"20_trunc_big_{i}", big_text[:cut])
    for i, cut in enumerate([len(mixed_a) - 5, len(mixed_a) - 1, len(mixed_a) + 5]):
        write(f"21_trunc_ab_{i}", (mixed_a + mixed_b)[:cut])

    # CRC corruptions (block CRC sits near start; combined CRC sits at last 4 bytes)
    def flip_byte(data, idx):
        b = bytearray(data)
        b[idx] ^= 0xFF
        return bytes(b)

    write("30_big_combined_crc", flip_byte(big_text, len(big_text) - 1))
    write("31_big_combined_crc2", flip_byte(big_text, len(big_text) - 3))
    write("32_big_block_crc", flip_byte(big_text, 11))
    write("33_a_then_corrupt_b", mixed_a + flip_byte(mixed_b, 12))
    write("34_corrupt_a_then_b", flip_byte(mixed_a, len(mixed_a) - 1) + mixed_b)
    write("35_corrupt_a_block_crc", flip_byte(mixed_a, 11) + mixed_b)

    # Randomized single-bit flips inside big_text, mixed_a, and mixed_b
    for i in range(20):
        src = [big_text, mixed_a, mixed_b][i % 3]
        pos = rng.randrange(4, len(src))
        bit = 1 << rng.randrange(8)
        b = bytearray(src)
        b[pos] ^= bit
        write(f"40_bitflip_{i:02d}", bytes(b))

    # Real text/enwiki slices (first 128 KiB truncated & combined CRC corrupted)
    td = text_bz2.read_bytes()
    write("50_real_text_trunc", td[:131_072])
    wd = wiki_bz2.read_bytes()
    write("51_real_wiki_trunc", wd[:131_072])
    # First stream of real text
    second = td.find(b"BZh9", 4)
    if second > 0:
        write("52_real_text_s1_ok", td[:second])
        write("53_real_text_s1_crc", flip_byte(td[:second], second - 1))
        write("54_real_text_s1_hdr", flip_byte(td[:second], 12))
    wsecond = wd.find(b"BZh9", 4)
    if wsecond > 0:
        write("55_real_wiki_s1_ok", wd[:wsecond])
        write("56_real_wiki_s1_crc", flip_byte(wd[:wsecond], wsecond - 1))


def add_cap_accessors(arm_dir: Path, is_base: bool):
    bwt = arm_dir / "src/bwt.rs"
    t = bwt.read_text()
    if "pub fn tt_cap_bytes" not in t:
        if is_base:
            t += """
impl Segmented {
    pub fn tt_cap_bytes(&self) -> usize { self.tt.0.capacity() * 4 }
    pub fn aux_cap_bytes(&self) -> usize { 0 }
    pub fn seg_cap_bytes(&self) -> usize { self.seg.bufs.iter().map(Vec::capacity).sum() }
}
"""
        else:
            t += """
impl Segmented {
    pub fn tt_cap_bytes(&self) -> usize { self.tt.0.capacity() * 4 }
    pub fn aux_cap_bytes(&self) -> usize { self.forward.aux_bytes() }
    pub fn seg_cap_bytes(&self) -> usize { self.seg.bufs.iter().map(Vec::capacity).sum() }
}
"""
        bwt.write_text(t)


def main():
    scratch = Path(sys.argv[1])
    out_dir = Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    mixed_dir = scratch / "mixed"
    dmg_dir = scratch / "damage"

    make_mixed_streams(mixed_dir)
    make_damage_corpus(dmg_dir, scratch / "data/text-fresh.bz2", scratch / "data/enwiki-fresh.bz2")

    # 1. Mixed-stream dual-table retention check
    ret_lines = []
    for arm in ("base", "cand1", "cand2"):
        root = scratch / "arms" / arm
        add_cap_accessors(root, arm == "base")
        (root / "examples/retention_check.rs").write_text(RETENTION_TEST)
        sp.run(["cargo", "build", "--locked", "--release", "--example", "retention_check"], cwd=root, check=True)
        p = sp.run([str(root / "target/release/examples/retention_check"), str(mixed_dir)],
                   capture_output=True, text=True, check=True)
        ret_lines.append(f"=== {arm} ===")
        ret_lines.append(p.stdout.strip())
    (out_dir / "retention.txt").write_text("\n".join(ret_lines) + "\n")
    print("\n".join(ret_lines))

    # 2. Malformed-input error-transcript parity check
    transcripts = {}
    for arm in ("base", "cand1", "cand2"):
        root = scratch / "arms" / arm
        (root / "examples/error_harness.rs").write_text(ERROR_HARNESS)
        sp.run(["cargo", "build", "--locked", "--release", "--example", "error_harness"], cwd=root, check=True)
        p = sp.run([str(root / "target/release/examples/error_harness"), str(dmg_dir)],
                   capture_output=True, text=True, check=True)
        transcripts[arm] = p.stdout
    for arm in ("cand1", "cand2"):
        assert transcripts[arm] == transcripts["base"], (
            f"ERROR TRANSCRIPT MISMATCH for {arm}!\n"
            + "\n".join(
                f"  DIFF: base={b!r} vs {arm}={c!r}"
                for b, c in zip(transcripts["base"].splitlines(), transcripts[arm].splitlines())
                if b != c
            )
        )
    ncases = len(list(dmg_dir.glob("*.bz2")))
    sha = hashlib.sha256(transcripts["base"].encode()).hexdigest()
    summary = f"ERROR_PARITY_OK cases={ncases} modes=serial,par4 lines={len(transcripts['base'].splitlines())} sha256={sha}\n"
    (out_dir / "errors.txt").write_text(summary)
    print(summary.strip())


if __name__ == "__main__":
    main()
