#!/usr/bin/env python3
"""Generate and verify data/MANIFEST.sha256 for symbolic-transport-selectors."""

from __future__ import annotations

import hashlib
from pathlib import Path

DATA = Path(__file__).resolve().parent / "data"


def main() -> None:
    files = sorted(
        p for p in DATA.iterdir()
        if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = []
    for p in files:
        digest = hashlib.sha256(p.read_bytes()).hexdigest()
        lines.append(f"{digest}  {p.name}")
    manifest = DATA / "MANIFEST.sha256"
    manifest.write_text("\n".join(lines) + "\n")
    # Self-verify
    mismatches = 0
    for line in manifest.read_text().splitlines():
        expected, name = line.split("  ", 1)
        actual = hashlib.sha256((DATA / name).read_bytes()).hexdigest()
        if actual != expected:
            mismatches += 1
    assert mismatches == 0, f"MANIFEST verification failed ({mismatches} mismatches)"
    print(f"MANIFEST.sha256 written and verified: {len(lines)} files, 0 mismatches")


if __name__ == "__main__":
    main()
