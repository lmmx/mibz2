#!/usr/bin/env python3
"""Build and SHA-256-pin all corpora for the four-arm #4252 + #4250 composition screen."""

import bz2
import hashlib
import json
import subprocess
import sys
from pathlib import Path


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def git_show_bytes(repo: Path, ref_path: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(repo), "show", ref_path])


def gen_mixed_text_runs(text_raw: bytes, runs4k_raw: bytes, onebyte_raw: bytes) -> bytes:
    tiny_raw = b"abcde" * 120
    tiny_bz2 = bz2.compress(tiny_raw, compresslevel=9)
    out = bytearray()
    # Interleave ordinary text, far-expanding varied runs, tiny repeated streams, and 20MB onebyte.
    # Multiple streams exercise concatenated END_MAGIC + BZh transitions and Deferred/Expanded handoffs.
    out += bz2.compress(text_raw[: 1 << 20], compresslevel=9)
    out += bz2.compress(runs4k_raw[: 2 << 20], compresslevel=9)
    out += tiny_bz2 * 64
    out += bz2.compress(onebyte_raw[: 10 << 20], compresslevel=9)
    out += bz2.compress(text_raw[1 << 20 : 2 << 20], compresslevel=9)
    out += bz2.compress(runs4k_raw[2 << 20 : 4 << 20], compresslevel=9)
    out += tiny_bz2 * 64
    out += bz2.compress(onebyte_raw[: 10 << 20], compresslevel=9)
    return bytes(out)


def gen_mixed_intrablock() -> bytes:
    """Blocks mixing pseudo-random/text literals and long runs inside single 900 KiB blocks.

    Exercises Open's RetryFromRuns -> decode_owned_output -> DeferredRle path at both
    >= 1/64 and < 1/64 run-record density.
    """
    sample = b"fn sample(x: usize) -> usize { x.wrapping_mul(2654435761) }\n"
    out = bytearray()
    for blk in range(6):
        raw = bytearray()
        if blk % 2 == 0:
            # Higher-density mixed block: short text bursts alternating with 32 KiB zero holes.
            for i in range(40):
                raw += b"\x00" * (32 << 10)
                chunk = bytearray()
                for j in range(1500):
                    chunk.append(sample[(blk * 7 + i * 13 + j) % len(sample)])
                raw += chunk
        else:
            # Sparse mixed block: huge runs with small text patches.
            for i in range(8):
                raw += bytes([0x41 + (blk + i) % 3]) * (128 << 10)
                raw += sample * 4
        out += bz2.compress(bytes(raw), compresslevel=9)
    return bytes(out)


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit("usage: make_corpora.py REPO AB_EXE WINDOWS_EXE OUT_DIR")
    repo = Path(sys.argv[1]).resolve()
    ab_exe = Path(sys.argv[2]).resolve()
    windows_exe = Path(sys.argv[3]).resolve()
    out_dir = Path(sys.argv[4]).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    # 1. Standard `ab gen` corpora (text, records, random, pattern, onebyte, runs).
    subprocess.run([str(ab_exe), "gen", str(out_dir)], check=True)

    # 2. Real pinned Wikidata corpus from extracted bench-data windows (if present alongside out_dir).
    win_dir = out_dir / "wikidata-windows"
    if win_dir.is_dir():
        subprocess.run(
            [
                sys.executable,
                str(repo / "bench" / "wikidata.py"),
                "build",
                str(win_dir / "wikidata.json"),
                str(win_dir),
                str(windows_exe),
                str(out_dir / "wikidata.bz2"),
            ],
            check=True,
        )

    # 3. PR-pinned corpora (read-only from PR git objects).
    (out_dir / "pattern-gen.bz2").write_bytes(
        git_show_bytes(repo, "pr/4250:research/composition-probes/sparse-block-open-route/i9/pattern-gen.bz2")
    )
    (out_dir / "runs4k.bz2").write_bytes(
        git_show_bytes(repo, "pr/4252:research/composition-probes/safe-deferred-runs/i9/runs4k.bz2")
    )
    (out_dir / "short63.bz2").write_bytes(
        git_show_bytes(repo, "pr/4252:research/composition-probes/safe-deferred-runs/i9/short63.bz2")
    )

    # 4. Tiny-stream corpus (20,000 streams of 600 repeated bytes, matching #4250's joined600 shape).
    tiny_one = bz2.compress(b"abcde" * 120, compresslevel=9)
    (out_dir / "joined600.bz2").write_bytes(tiny_one * 20_000)

    # 5. Composition-specific corpora.
    onebyte_bz2 = (out_dir / "onebyte.bz2").read_bytes()
    (out_dir / "onebyte-x8.bz2").write_bytes(onebyte_bz2 * 8)

    text_raw = bz2.decompress((out_dir / "text.bz2").read_bytes())
    runs4k_raw = bz2.decompress((out_dir / "runs4k.bz2").read_bytes())
    onebyte_raw = bz2.decompress(onebyte_bz2)
    (out_dir / "mixed-text-runs.bz2").write_bytes(
        gen_mixed_text_runs(text_raw, runs4k_raw, onebyte_raw)
    )
    (out_dir / "mixed-intrablock.bz2").write_bytes(gen_mixed_intrablock())

    manifest = {}
    for p in sorted(out_dir.glob("*.bz2")):
        raw = p.read_bytes()
        manifest[p.stem] = {
            "file": p.name,
            "bz2_bytes": len(raw),
            "bz2_sha256": sha256_bytes(raw),
        }
    manifest_path = out_dir / "corpora_manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"wrote {len(manifest)} corpora to {out_dir}")


if __name__ == "__main__":
    main()
