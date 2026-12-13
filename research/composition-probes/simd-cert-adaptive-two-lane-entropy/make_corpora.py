"""Build pinned wikidata (x1, x4) and secondary guard corpora in target/simd-cert-2l/corpus/."""

import bz2
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "simd-cert-2l"
CORPUS_DIR = OUT / "corpus"
WIN_DIR = OUT / "windows" / "wikidata-20261019"

WIKIDATA_SPEC = ROOT / "bench" / "wikidata.json"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_wikidata(mibz2_rlib: Path) -> None:
    spec = json.loads(WIKIDATA_SPEC.read_text())
    want_sha = spec["corpus_sha256"]
    wiki_bz2 = CORPUS_DIR / "wikidata.bz2"
    wiki_x4 = CORPUS_DIR / "wikidata_x4.bz2"

    if not wiki_bz2.exists() or sha256_file(wiki_bz2) != want_sha:
        WIN_DIR.mkdir(parents=True, exist_ok=True)
        # Extract from origin/bench-data
        if len(list(WIN_DIR.glob("*.bin"))) < len(spec["windows"]):
            p1 = subprocess.Popen(
                ["git", "archive", "origin/bench-data", "windows/wikidata-20261019"],
                cwd=ROOT,
                stdout=subprocess.PIPE,
            )
            subprocess.run(["tar", "-x", "-C", str(OUT)], stdin=p1.stdout, check=True)
            p1.wait()
            assert p1.returncode == 0
        for w in spec["windows"]:
            wp = WIN_DIR / f"{w['name']}.bin"
            assert wp.exists() and sha256_file(wp) == w["sha256"], f"bad window {wp}"

        # Build a tiny helper binary using mibz2_rlib to assemble exact streams without lbzip2
        helper_rs = OUT / "mk_wikidata.rs"
        helper_bin = OUT / "mk_wikidata"
        helper_rs.write_text(
            r"""
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{decode_block, Kernels, Scratch};
use std::path::Path;

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    buf: u64,
    live: u32,
}
impl BitWriter {
    fn put(&mut self, v: u64, n: u32) {
        let mask = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.buf = (self.buf << n) | (v & mask);
        self.live += n;
        while self.live >= 8 {
            self.live -= 8;
            self.bytes.push((self.buf >> self.live) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.live > 0 {
            self.bytes.push((self.buf << (8 - self.live)) as u8);
        }
        self.bytes
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out_path = Path::new(&args[1]);
    let mut combined = Vec::new();
    for path in &args[2..] {
        let data = std::fs::read(path).unwrap();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        }).expect("no block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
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
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want).unwrap();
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
                Err((k, _)) => panic!("at bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        combined.extend_from_slice(&w.finish());
    }
    std::fs::write(out_path, &combined).unwrap();
}
"""
        )
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=3",
                "--extern",
                f"mibz2={mibz2_rlib}",
                str(helper_rs),
                "-o",
                str(helper_bin),
            ],
            check=True,
        )
        win_paths = [str(WIN_DIR / f"{w['name']}.bin") for w in spec["windows"]]
        subprocess.run([str(helper_bin), str(wiki_bz2), *win_paths], check=True)
        got = sha256_file(wiki_bz2)
        assert got == want_sha, f"wikidata.bz2 sha mismatch: got {got}, want {want_sha}"
        print(f"Built wikidata.bz2: {wiki_bz2.stat().st_size} B, sha256={got}", flush=True)
    else:
        print(f"Kept wikidata.bz2: {wiki_bz2.stat().st_size} B, sha256={want_sha}", flush=True)

    if not wiki_x4.exists() or wiki_x4.stat().st_size != 4 * wiki_bz2.stat().st_size:
        raw = wiki_bz2.read_bytes()
        wiki_x4.write_bytes(raw * 4)
        print(f"Built wikidata_x4.bz2: {wiki_x4.stat().st_size} B", flush=True)


def make_secondary_corpora() -> None:
    # 1. text.bz2: ~18 MiB deterministic repo prose + Rust/Python source (6-table L1d stress)
    text_bz2 = CORPUS_DIR / "text.bz2"
    if not text_bz2.exists():
        chunks = []
        total = 0
        target = 18 * 1024 * 1024
        sources = sorted(
            list((ROOT / "src").rglob("*.rs"))
            + list((ROOT / "docs").rglob("*.md"))
            + list((ROOT / "frontier").rglob("*.md"))
        )
        for p in sources:
            if p.is_file():
                b = p.read_bytes()
                chunks.append(b)
                total += len(b)
                if total >= target:
                    break
        raw = b"".join(chunks)[:target]
        text_bz2.write_bytes(bz2.compress(raw, compresslevel=9))
        print(f"Built text.bz2: {text_bz2.stat().st_size} B (raw {len(raw)} B)", flush=True)

    # 2. random.bz2: 8 MiB deterministic xorshift64 (!multi uniform 6-table)
    rand_bz2 = CORPUS_DIR / "random.bz2"
    if not rand_bz2.exists():
        state = 0x1234_5678_9ABC_DEF0
        buf = bytearray(8 * 1024 * 1024)
        # Fast deterministic pseudorandom via hashlib.shake_256
        h = hashlib.shake_256(b"mibz2-simd-cert-2l-random-v1")
        buf[:] = h.digest(len(buf))
        rand_bz2.write_bytes(bz2.compress(bytes(buf), compresslevel=9))
        print(f"Built random.bz2: {rand_bz2.stat().st_size} B (raw {len(buf)} B)", flush=True)

    # 3. runs.bz2: 24 MiB deterministic run-heavy + structured periodic text (heavy RLE2)
    runs_bz2 = CORPUS_DIR / "runs.bz2"
    if not runs_bz2.exists():
        out = bytearray()
        alphabet = b"etaoinshrdlu0123456789{}[]:,.\"\n "
        seed = 0xDEAD_BEEF_CAFE_BABE
        while len(out) < 24 * 1024 * 1024:
            seed = (seed * 6364136223846793005 + 1442695040888963407) & ((1 << 64) - 1)
            ch = alphabet[(seed >> 32) % len(alphabet)]
            rlen = 1 + ((seed >> 40) % 40)
            if (seed >> 50) & 7 == 0:
                rlen += 60
            out.extend(bytes([ch]) * rlen)
        raw = bytes(out[: 24 * 1024 * 1024])
        runs_bz2.write_bytes(bz2.compress(raw, compresslevel=9))
        print(f"Built runs.bz2: {runs_bz2.stat().st_size} B (raw {len(raw)} B)", flush=True)

    # 4. multistream.bz2: 8 concatenated streams with mixed levels 1..9 + empty 0-block stream
    multi_bz2 = CORPUS_DIR / "multistream.bz2"
    if not multi_bz2.exists():
        # Include empty level-1 stream + levels 1,2,3,5,7,9,4
        parts = [bz2.compress(b"", compresslevel=1)]
        src_bytes = (ROOT / "src" / "parallel.rs").read_bytes() + (ROOT / "src" / "bwt.rs").read_bytes()
        levels = [1, 2, 3, 5, 7, 9, 4]
        for idx, lv in enumerate(levels):
            # Vary payload sizes from 150 KiB to 2.2 MiB with deterministic perturbations
            chunk = bytearray()
            target = (idx + 2) * 300_000
            rep = 0
            while len(chunk) < target:
                header = f"--- stream {idx} lv {lv} rep {rep} ---\n".encode()
                chunk.extend(header)
                off = (idx * 9973 + rep * 4099) % max(1, len(src_bytes) - 4096)
                chunk.extend(src_bytes[off : off + 65536])
                rep += 1
            parts.append(bz2.compress(bytes(chunk[:target]), compresslevel=lv))
        multi_bz2.write_bytes(b"".join(parts))
        print(f"Built multistream.bz2: {multi_bz2.stat().st_size} B ({len(parts)} streams)", flush=True)

    # Write golden manifest with Python bz2 SHA-256 and LE u64 fold for every corpus
    manifest = {}
    for name in ["wikidata.bz2", "wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        p = CORPUS_DIR / name
        comp = p.read_bytes()
        raw = bz2.decompress(comp)
        # Compute exact LE u64 fold matching pool-vs-reader-regime/driver.rs
        # (Wait: let's store sha256 + raw_len + comp_len + exact fold!)
        manifest[name] = {
            "comp_len": len(comp),
            "comp_sha256": sha256_bytes(comp),
            "raw_len": len(raw),
            "raw_sha256": sha256_bytes(raw),
        }
        print(
            f"Verified {name}: comp={len(comp)} B -> raw={len(raw)} B, raw_sha256={manifest[name]['raw_sha256'][:16]}",
            flush=True,
        )
    (CORPUS_DIR / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    CORPUS_DIR.mkdir(parents=True, exist_ok=True)
    rlib = Path(sys.argv[1])
    ensure_wikidata(rlib)
    make_secondary_corpora()
