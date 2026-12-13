"""Prepare pinned Wikidata x1/x4 and deterministic guard corpora in target/streaming-parallel-entropy-reader/corpus/."""

import bz2
import hashlib
import json
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "streaming-parallel-entropy-reader"
CORPUS = OUT / "corpus"
CORPUS.mkdir(parents=True, exist_ok=True)
WINS = OUT / "windows"

EXPECTED_WIKI_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def fold_u64_bytes(data: bytes) -> int:
    acc = 0
    mask = (1 << 64) - 1
    n = len(data)
    full = n & ~7
    mv = memoryview(data)
    for i in range(0, full, 8):
        w = int.from_bytes(mv[i : i + 8], "little")
        acc = ((acc * 0x9E3779B97F4A7C15) + w) & mask
    if n > full:
        tail = bytes(mv[full:]) + b"\x00" * (8 - (n - full))
        w = int.from_bytes(tail, "little")
        acc = ((acc * 0x9E3779B97F4A7C15) + w) & mask
    return acc


def build_wikidata():
    wiki1 = CORPUS / "wikidata.bz2"
    if not wiki1.exists() or sha256_file(wiki1) != EXPECTED_WIKI_SHA:
        win_files = [str(WINS / f"w{i:02d}.bin") for i in range(12)]
        mk = ROOT / "docs/journal/2026-10-27-bz2-bakeoff/harness/mkstream.py"
        subprocess.run([sys.executable, str(mk), str(wiki1), *win_files], check=True)
    got = sha256_file(wiki1)
    assert got == EXPECTED_WIKI_SHA, f"wikidata.bz2 SHA mismatch: {got}"
    wiki4 = CORPUS / "wikidata_x4.bz2"
    if not wiki4.exists() or wiki4.stat().st_size != wiki1.stat().st_size * 4:
        b = wiki1.read_bytes()
        wiki4.write_bytes(b * 4)
    print(f"OK wikidata.bz2 ({wiki1.stat().st_size} B, sha256={got[:16]}...)")
    print(f"OK wikidata_x4.bz2 ({wiki4.stat().st_size} B)")


def lcg_bytes(n: int, seed: int) -> bytes:
    # Fast deterministic PRNG using blake2b counter mode (portable, zero deps).
    out = bytearray()
    ctr = 0
    while len(out) < n:
        h = hashlib.blake2b(seed.to_bytes(8, "little") + ctr.to_bytes(8, "little")).digest()
        out.extend(h)
        ctr += 1
    return bytes(out[:n])


def build_guards():
    manifest = {}

    # 1. text: concatenate repository markdown + rust source (~18 MiB repeated cleanly)
    text_parts = []
    for p in sorted((ROOT / "docs").rglob("*.md")):
        if p.is_file() and p.stat().st_size < 512_000:
            text_parts.append(p.read_bytes())
        if sum(len(x) for x in text_parts) >= 18 << 20:
            break
    raw_text = b"".join(text_parts)[: 18 << 20]

    # 2. records: structured 64-byte binary records (~8 MiB)
    rec = bytearray()
    rng = lcg_bytes(1 << 20, 101)
    for i in range((8 << 20) // 64):
        off = (i * 17) % (len(rng) - 64)
        rec.extend(i.to_bytes(8, "little"))
        rec.extend(rng[off : off + 48])
        rec.extend(b"\x00\x01\x02\x03\x04\x05\x06\x07")
    raw_records = bytes(rec)

    # 3. random: incompressible 8 MiB
    raw_random = lcg_bytes(8 << 20, 202)

    # 4. runs: highly compressible long byte runs (24 MiB)
    runs_chunk = bytearray()
    for i in range(256):
        runs_chunk.extend(bytes([i]) * (256 + (i % 7) * 64))
    raw_runs = (bytes(runs_chunk) * ((24 << 20) // len(runs_chunk) + 1))[: 24 << 20]

    # 5. pattern: periodic structured pattern (12 MiB)
    pat_base = b"0123456789ABCDEF_wikidata_pattern_block_repeat_" * 19
    raw_pattern = (pat_base * ((12 << 20) // len(pat_base) + 1))[: 12 << 20]

    # 6. onebyte: 12 MiB of 'Z'
    raw_onebyte = b"Z" * (12 << 20)

    specs = {
        "text": (raw_text, 9),
        "records": (raw_records, 9),
        "random": (raw_random, 9),
        "runs": (raw_runs, 9),
        "pattern": (raw_pattern, 9),
        "onebyte": (raw_onebyte, 9),
    }

    for name, (raw, lvl) in specs.items():
        path = CORPUS / f"{name}.bz2"
        if not path.exists():
            comp = bz2.compress(raw, compresslevel=lvl)
            path.write_bytes(comp)
        comp = path.read_bytes()
        dec = bz2.decompress(comp)
        assert dec == raw, f"bz2 roundtrip failed for {name}"
        manifest[name] = {
            "compressed_bytes": len(comp),
            "decoded_bytes": len(dec),
            "compressed_sha256": hashlib.sha256(comp).hexdigest(),
            "decoded_sha256": hashlib.sha256(dec).hexdigest(),
        }
        print(
            f"OK {name}.bz2 ({len(comp)} -> {len(dec)} B, sha={manifest[name]['decoded_sha256'][:12]}...)"
        )

    # 7. mixed_levels: concatenated streams across BZh1, BZh3, BZh5, BZh9
    mix_path = CORPUS / "mixed_levels.bz2"
    parts = [
        (raw_text[:250_000], 1),
        (raw_runs[:400_000], 3),
        (raw_records[:300_000], 5),
        (raw_pattern[:350_000], 9),
        (raw_text[250_000:500_000], 2),
    ]
    comp_mix = b"".join(bz2.compress(r, compresslevel=l) for r, l in parts)
    raw_mix = b"".join(r for r, _ in parts)
    mix_path.write_bytes(comp_mix)
    assert bz2.decompress(comp_mix) == raw_mix
    manifest["mixed_levels"] = {
        "compressed_bytes": len(comp_mix),
        "decoded_bytes": len(raw_mix),
        "compressed_sha256": hashlib.sha256(comp_mix).hexdigest(),
        "decoded_sha256": hashlib.sha256(raw_mix).hexdigest(),
    }
    print(f"OK mixed_levels.bz2 ({len(comp_mix)} -> {len(raw_mix)} B)")

    # Record wikidata_x1 and wikidata_x4 exact Python bz2 verification
    w1_comp = (CORPUS / "wikidata.bz2").read_bytes()
    w1_raw = bz2.decompress(w1_comp)
    w1_sha = hashlib.sha256(w1_raw).hexdigest()
    assert w1_sha == "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf", w1_sha
    manifest["wikidata_x1"] = {
        "compressed_bytes": len(w1_comp),
        "decoded_bytes": len(w1_raw),
        "compressed_sha256": EXPECTED_WIKI_SHA,
        "decoded_sha256": w1_sha,
    }
    manifest["wikidata_x4"] = {
        "compressed_bytes": len(w1_comp) * 4,
        "decoded_bytes": len(w1_raw) * 4,
        "compressed_sha256": sha256_file(CORPUS / "wikidata_x4.bz2"),
        "expected_fold_u64": 2207528678264994632,
    }
    (CORPUS / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"OK wikidata_x1 Python bz2 decoded sha256 = {w1_sha} ({len(w1_raw)} B)")


if __name__ == "__main__":
    build_wikidata()
    build_guards()
