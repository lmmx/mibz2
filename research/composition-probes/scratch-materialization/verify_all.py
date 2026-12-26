#!/usr/bin/env python3
"""Verify exact output, CRC/malformed-input parity, and multi-epoch growth for every arm."""
from __future__ import annotations

import bz2
import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path


def run(bin_path: Path, args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run([str(bin_path), *args], capture_output=True, text=True)


def make_synthetic_cases(d: Path) -> list[Path]:
    out = []
    # 1. All-256-byte repetitive JSON-like block (forces escape byte `E` to appear literally!)
    all256 = (bytes(range(256)) + b'{"k":"value","n":1234567890}\n') * 3500
    p1 = d / "syn_all256.bz2"
    p1.write_bytes(bz2.compress(all256, 9))
    out.append(p1)
    # 2. RLE1-heavy Open-like block (quartets with counts 0, 1, 2, 255)
    rle = (b'{"a":"aaaa\x00bbbb\x01cccc\x02dddd\xff' + b'x' * 30 + b'","y":12345}\n') * 12000
    p2 = d / "syn_rle1.bz2"
    p2.write_bytes(bz2.compress(rle, 9))
    out.append(p2)
    # 3. Large multi-block mixed concat (> 2 MB)
    mix = bz2.compress(b'{"id":"Q1","claims":{"P31":"Q5"}}\n' * 30000, 9) + bz2.compress(bytes(range(256)) * 2000, 9)
    p3 = d / "syn_mix.bz2"
    p3.write_bytes(mix)
    out.append(p3)
    return out


def make_malformed_cases(base_bz2: bytes, d: Path) -> list[Path]:
    cases = {
        "empty.bz2": b"",
        "not_bz2.bz2": b"not a bzip2 file at all",
        "bad_hdr.bz2": b"BZh0" + base_bz2[4:],
        "trunc_10.bz2": base_bz2[:10],
        "trunc_half.bz2": base_bz2[: len(base_bz2) // 2],
        "trunc_1.bz2": base_bz2[:-1],
        "trailing.bz2": base_bz2 + b"\x00\x01\x02",
        "flip_mid.bz2": base_bz2[: len(base_bz2) // 2] + bytes([base_bz2[len(base_bz2) // 2] ^ 0xFF]) + base_bz2[len(base_bz2) // 2 + 1 :],
        "flip_crc.bz2": base_bz2[:-2] + bytes([base_bz2[-2] ^ 0x01]) + base_bz2[-1:],
    }
    paths = []
    for name, data in cases.items():
        p = d / name
        p.write_bytes(data)
        paths.append(p)
    return paths


def main() -> None:
    if len(sys.argv) < 4:
        print("usage: verify_all.py BASE_BIN CAND_BIN WIKIDATA_BZ2 [C06_BZ2 ...]", file=sys.stderr)
        sys.exit(2)
    base_bin = Path(sys.argv[1])
    cand_bin = Path(sys.argv[2])
    corpora = [Path(x) for x in sys.argv[3:]]
    with tempfile.TemporaryDirectory() as td:
        tdir = Path(td)
        syns = make_synthetic_cases(tdir)
        wbytes = corpora[0].read_bytes()
        malfs = make_malformed_cases(wbytes[:200000], tdir)

        print(f"Checking exactness on {len(corpora)} real + {len(syns)} synthetic corpora...")
        for p in corpora + syns:
            threads = "10" if p in corpora else "4"
            rb = run(base_bin, ["verify", str(p), threads])
            rc = run(cand_bin, ["verify", str(p), threads])
            if rb.returncode != 0 or rc.returncode != 0:
                print(f"FAIL {p.name}: base_rc={rb.returncode} cand_rc={rc.returncode}\n{rb.stderr}\n{rc.stderr}")
                sys.exit(1)
            lb = rb.stdout.strip().split("hwm_kb")[0]
            lc = rc.stdout.strip().split("hwm_kb")[0]
            if lb != lc:
                print(f"MISMATCH {p.name}:\n  base: {lb}\n  cand: {lc}")
                sys.exit(1)
            print(f"  OK {p.name}: {lc.strip()}")

        print("Checking multi-epoch growth (reserve=512KiB, 1MiB, 10MiB on Wikidata)...")
        for res in ("524288", "1048576", "10485760"):
            rb = run(base_bin, ["once", str(corpora[0]), "10", res])
            rc = run(cand_bin, ["once", str(corpora[0]), "10", res])
            assert rb.returncode == 0 and rc.returncode == 0, (rb.stderr, rc.stderr)
            fb = [tok for tok in rb.stdout.split() if tok.startswith("fnv=")][0]
            fc = [tok for tok in rc.stdout.split() if tok.startswith("fnv=")][0]
            hb = [tok for tok in rb.stdout.split() if tok.startswith("hwm_kb=")][0]
            hc = [tok for tok in rc.stdout.split() if tok.startswith("hwm_kb=")][0]
            assert fb == fc, f"multi-epoch fnv mismatch at reserve={res}: {fb} vs {fc}"
            print(f"  OK reserve={res}: {fc} base_{hb} cand_{hc}")

        print(f"Checking malformed/CRC error parity ({len(malfs)} cases)...")
        for p in malfs:
            rb = run(base_bin, ["once", str(p), "4"])
            rc = run(cand_bin, ["once", str(p), "4"])
            # Expect BOTH to refuse direct decode (non-zero) OR both return identical output
            assert (rb.returncode == 0) == (rc.returncode == 0), f"malformed parity diff on {p.name}: {rb.returncode} vs {rc.returncode}"
            if rb.returncode == 0:
                fb = [tok for tok in rb.stdout.split() if tok.startswith("fnv=")][0]
                fc = [tok for tok in rc.stdout.split() if tok.startswith("fnv=")][0]
                assert fb == fc, f"malformed fnv diff on {p.name}"
        print(f"  OK {len(malfs)}/{len(malfs)} malformed/CRC cases identical")


if __name__ == "__main__":
    main()
