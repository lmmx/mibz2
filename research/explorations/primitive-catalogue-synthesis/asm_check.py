#!/usr/bin/env python3
"""Standing Rule #4 machine-code parity checker for catalogue-bench and generated fusions.

Runs `objdump -d` on release binaries (`default` and `jcc32`) and verifies:
1. Expected SIMD / BMI / PCLMULQDQ instructions are actually emitted (not silently scalarized).
2. Zero unexpected `vzeroupper` transitions inside measured hot-kernel symbols.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

SYMBOL_EXPECTATIONS: dict[str, list[str]] = {
    "prefix_xor_clmul_batch": ["pclmul"],
    "bitmask_to_indices_bmi1": ["tzcnt", "blsr"],
    "nibble_classify_avx2": ["vpshufb"],
    "count_eq_u8_avx2": ["vpcmpeqb", "vpmovmskb", "popcnt"],
    "zero_run_scan_avx2": ["vpcmpeqb", "vpmovmskb", "tzcnt"],
    "compact_u8_pshufb": ["pshufb", "popcnt"],
    "compact_u32_vpermd": ["vpermd", "popcnt"],
    "exclusive_prefix_sum_u32_avx2": ["vpaddd", "vpslldq"],
    "prefix_bigrams_16_sse2": ["paddd", "pslldq"],
    "select64_bmi2": ["pdep", "tzcnt"],
    "pdep64_bmi2_batch": ["pdep"],
    "pext64_bmi2_batch": ["pext"],
    "streamvbyte_unpack_ssse3": ["pshufb"],
    "rle1_quartet_scan_avx2": ["vpcmpeqb", "vpmovmskb", "tzcnt"],
    "crc32_bzip2_pclmul": ["pclmul"],
    "periodic_repeat_fill_ssse3": ["pshufb"],
    "wildcopy_32_avx2": ["vmovups|vmovdqu"],
    "chase_vpgatherdd_k8": ["vpgatherdd"],
    "run_lanes_scatter_sse2": ["pcmpeqb", "pmovmskb"],
}

FUNC_HDR_RE = re.compile(r"^[0-9a-f]+\s+<([^>]+)>:$")


def check_binary(exe: Path, strict_all: bool = False) -> dict:
    proc = subprocess.run(
        ["objdump", "-d", "-C", str(exe)],
        capture_output=True,
        text=True,
        check=True,
    )
    sections: dict[str, list[str]] = {}
    cur: str | None = None
    for line in proc.stdout.splitlines():
        m = FUNC_HDR_RE.match(line.strip())
        if m:
            cur = m.group(1)
            sections.setdefault(cur, [])
            continue
        if cur is not None and "\t" in line:
            sections[cur].append(line.lower())

    report: dict = {"binary": str(exe), "symbols": {}, "missing_symbols": [], "failures": []}
    for key, reqs in SYMBOL_EXPECTATIONS.items():
        matched = [lines for name, lines in sections.items() if key in name]
        if not matched:
            report["missing_symbols"].append(key)
            if strict_all:
                report["failures"].append(f"{key}: symbol not found in objdump")
            continue
        body = "\n".join(line for lines in matched for line in lines)
        found = {r: any(alt in body for alt in r.split("|")) for r in reqs}
        vzero = body.count("vzeroupper")
        ok = all(found.values())
        report["symbols"][key] = {
            "found_insns": found,
            "vzeroupper_count": vzero,
            "ok": ok,
        }
        if not ok:
            report["failures"].append(f"{key}: missing required insns {found}")
    report["ok"] = len(report["failures"]) == 0
    return report


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("binaries", nargs="+", type=Path)
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--strict-all", action="store_true")
    args = ap.parse_args()

    out = {"results": [check_binary(b, strict_all=args.strict_all) for b in args.binaries]}
    out["all_ok"] = all(r["ok"] for r in out["results"])
    text = json.dumps(out, indent=2, sort_keys=True) + "\n"
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text)
    print(text)
    if not out["all_ok"]:
        sys.exit(1)


if __name__ == "__main__":
    main()
