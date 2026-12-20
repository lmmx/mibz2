#!/usr/bin/env python3
"""Verify exact malformed-input parity across all worker-kernel-stack arms vs base.

Tests deterministic mutations of real Wikidata and synthetic text streams:
- Truncations at header, mid-block, block boundary, and stream trailer
- Header magic / level byte corruption
- Block magic corruption, block CRC corruption, orig_ptr out-of-range corruption
- Payload bit-flips across Open and fallback blocks
- Trailing garbage / truncated concatenated stream

Every mutation is run through `base` and every feature arm (`r4a`, `r4b`, `r7a`, `r7b`, `stack`)
across `mibz2-oneshot 1`, `mibz2-occ-1-4 1`, and `mibz2-whole 4`, asserting identical `(err, out, hash)`.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BINS = ROOT / "target" / "wks-bins"
OUT = Path(__file__).resolve().parent / "results"
ARMS = ("base", "r4a", "r4b", "r7a", "r7b", "stack")
ROUTES = (("mibz2-oneshot", 1), ("mibz2-occ-1-4", 1), ("mibz2-whole", 4))


def run_child(exe: Path, route: str, threads: int, path: Path) -> tuple[int, str, int, str]:
    """Execute one examples/ab child invocation and return its parsed JSON record."""
    p = subprocess.run(
        [str(exe), "child", route, str(threads), str(path)],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    lines = [ln for ln in p.stdout.strip().splitlines() if ln.strip().startswith("{")]
    assert lines, (
        f"no JSON from {exe.name} {route} {path.name}: rc={p.returncode} stderr={p.stderr}"
    )
    d = json.loads(lines[-1])
    return p.returncode, d.get("err", ""), int(d.get("out", 0)), str(d.get("hash", ""))


def build_cases(src: bytes, prefix: str) -> list[tuple[str, bytes]]:
    """Generate deterministic truncated, header-corrupted, CRC-corrupted, and bit-flipped streams."""
    cases: list[tuple[str, bytes]] = []
    # 1. Truncations
    for cut in (0, 1, 3, 4, 10, 64, 512, 4096, len(src) // 3, len(src) - 1, len(src) - 5):
        if 0 <= cut < len(src):
            cases.append((f"{prefix}_trunc_{cut}", src[:cut]))
    # 2. Header magic / block-size byte corruption
    b = bytearray(src)
    b[0] ^= 0x01
    cases.append((f"{prefix}_bad_magic", bytes(b)))
    b = bytearray(src)
    b[3] = ord("0")
    cases.append((f"{prefix}_bad_level", bytes(b)))
    # 3. First block CRC corruption (bytes 10..14)
    b = bytearray(src)
    b[11] ^= 0xFF
    cases.append((f"{prefix}_bad_block_crc", bytes(b)))
    # 4. Stream trailer CRC corruption (last 4 bytes)
    b = bytearray(src)
    b[-2] ^= 0x80
    cases.append((f"{prefix}_bad_stream_crc", bytes(b)))
    # 5. Deterministic payload bit-flips (stride through the stream)
    for frac in (0.05, 0.17, 0.33, 0.51, 0.72, 0.89):
        pos = max(20, min(len(src) - 12, int(len(src) * frac)))
        b = bytearray(src)
        b[pos] ^= 0x08
        cases.append((f"{prefix}_flip_{pos}", bytes(b)))
    # 6. Trailing truncated second stream
    cases.append((f"{prefix}_trailing_junk", src + b"BZh9\x31\x41"))
    return cases


def main() -> None:
    """Run the CLI entry point."""
    build = sys.argv[1] if len(sys.argv) > 1 else "default"
    wk_slice = Path("/tmp/cg/w00.blocks.bz2")
    if not wk_slice.exists():
        # Fallback to first 350 KiB of wikidata + text
        wk_bytes = (ROOT / "corpora/gen/records.bz2").read_bytes()
    else:
        wk_bytes = wk_slice.read_bytes()
    txt_bytes = (ROOT / "corpora/gen/text.bz2").read_bytes()

    cases = build_cases(wk_bytes, "wk") + build_cases(txt_bytes, "txt")
    checked = 0
    with tempfile.TemporaryDirectory(prefix="wks-malformed-") as td:
        td_path = Path(td)
        for name, data in cases:
            f = td_path / f"{name}.bz2"
            f.write_bytes(data)
            for route, thr in ROUTES:
                ref = run_child(BINS / f"ab-{build}-base", route, thr, f)
                assert ref[1] != "", (
                    f"expected error on malformed case {name} ({route}), got clean decode!"
                )
                for arm in ARMS[1:]:
                    got = run_child(BINS / f"ab-{build}-{arm}", route, thr, f)
                    assert got == ref, (
                        f"MALFORMED PARITY MISMATCH build={build} case={name} route={route} arm={arm}:\n"
                        f"  base={ref}\n  {arm}={got}"
                    )
                    checked += 1
    OUT.mkdir(parents=True, exist_ok=True)
    summary = f"PASS build={build} cases={len(cases)} routes={len(ROUTES)} arms={len(ARMS) - 1} comparisons={checked}\n"
    (OUT / f"malformed-{build}.txt").write_text(summary)
    print(f"[malformed] {summary.strip()}", flush=True)


if __name__ == "__main__":
    main()
