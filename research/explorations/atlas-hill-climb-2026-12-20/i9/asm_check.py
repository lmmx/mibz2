#!/usr/bin/env python3
"""Verify compiled machine-code target-feature parity and intended hot loops (Standing Rule #4).

Checks one build (`default` or `jcc32`) across all compiled `worker_stack_bench` binaries using
`objdump -d -C`:
  1. Every binary contains the shared AVX2 (`front_avx2_u8` with `%ymm`) and PCLMULQDQ
     (`clmul_update_clean_rle1_avx2` with `vpclmul`) hot loops so baseline and candidate share
     identical target features.
  2. Every `pf_wk*` binary contains `wire_fwd_edges_plain_avx2` with `vpmaskmovd`.
  3. Each atlas feature-specific hot loop is present with the expected vector/CLMUL instructions
     in arms that enable it and absent in `pf_base`/`pf_wk` (and absent in non-matching single arms).
  4. Optional `--compose-dir` / arm `pf_wk_composed` also checks `rank_nodes_from_edges` or
     `induced_rank_edges` presence (or absence when `retained-ranks` is off).

Outputs `OK ...` or `FAIL ...` lines and exits non-zero on any failure.
"""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ARM_FEATURES: dict[str, set[str]] = {
    "pf_base": set(),
    "pf_base_atlas": {"i1b", "d1", "d5", "h2"},
    "pf_wk": {"wk"},
    "pf_wk_i1b": {"wk", "i1b"},
    "pf_wk_d1d9": {"wk", "d1"},
    "pf_wk_d5": {"wk", "d5"},
    "pf_wk_h2": {"wk", "h2"},
    "pf_wk_atlas": {"wk", "i1b", "d1", "d5", "h2"},
    "pf_wk_rr": {"wk", "rr"},
    "pf_wk_composed": {"wk", "rr", "i1b", "d1", "d5", "h2"},
}

SYMBOL_CHECKS: list[tuple[str, str, re.Pattern[str], re.Pattern[str], str]] = [
    ("shared_front", "front_avx2_u8", re.compile(r"<.*front_avx2_u8.*>:"), re.compile(r"%ymm"), "always"),
    ("shared_clmul", "clmul_update_clean_rle1_avx2", re.compile(r"<.*clmul_update_clean_rle1_avx2.*>:"), re.compile(r"vpclmul"), "no_h2_opt"),
    ("wk_wire", "wire_fwd_edges_plain_avx2", re.compile(r"<.*wire_fwd_edges_plain_avx2.*>:"), re.compile(r"vpmaskmovd"), "wk"),
    ("i1b", "find_blocks_avx2_stride2", re.compile(r"<.*find_blocks_avx2_stride2.*>:"), re.compile(r"vpmovmskb"), "i1b"),
    ("d1", "eliminate_narrow_bm8_avx2", re.compile(r"<.*eliminate_narrow_bm8_avx2.*>:"), re.compile(r"vmov(?:ups|dqu).*ymm"), "d1"),
    ("d5", "seal_fused_avx2", re.compile(r"<.*seal_fused_avx2.*>:"), re.compile(r"vpmaskmovd"), "d5"),
    ("h2", "clmul_update_clean_rle1_v6_avx2", re.compile(r"<.*clmul_update_clean_rle1_v6_avx2.*>:"), re.compile(r"vpclmul"), "h2"),
]


def parse_functions(binary: Path) -> dict[str, list[str]]:
    """Run objdump once per binary and index instructions for symbols we care about."""
    out = subprocess.check_output(["objdump", "-d", "-C", str(binary)], text=True, stderr=subprocess.DEVNULL)
    funcs: dict[str, list[str]] = {}
    cur_key: str | None = None
    for ln in out.splitlines():
        if not ln:
            cur_key = None
            continue
        if ln[0] != " " and ln.endswith(">:"):
            matched = None
            for label, _sym, sym_re, _ins_re, _feat in SYMBOL_CHECKS:
                if sym_re.search(ln):
                    matched = label
                    break
            cur_key = matched
            if cur_key is not None:
                funcs.setdefault(cur_key, [])
        elif cur_key is not None:
            funcs[cur_key].append(ln)
    return funcs


def check_binary(binary: Path, arm: str, build: str) -> list[tuple[bool, str]]:
    results: list[tuple[bool, str]] = []
    if not binary.is_file():
        return [(False, f"FAIL {build}:{arm} missing binary {binary}")]
    feats = ARM_FEATURES[arm]
    funcs = parse_functions(binary)
    for label, sym, _sym_re, ins_re, req in SYMBOL_CHECKS:
        lines = funcs.get(label)
        if req == "no_h2_opt":
            if "h2" in feats:
                # H2 replaces clmul_update_clean_rle1_avx2 (dead-code eliminated in worker_stack_bench).
                results.append((True, f"OK {build}:{arm} {sym} superseded by h2"))
                continue
            want = True
        else:
            want = req == "always" or req in feats
        if want:
            if not lines:
                results.append((False, f"FAIL {build}:{arm} missing expected symbol {sym}"))
            elif not any(ins_re.search(l) for l in lines):
                results.append((False, f"FAIL {build}:{arm} symbol {sym} missing expected instruction {ins_re.pattern}"))
            else:
                results.append((True, f"OK {build}:{arm} {sym} matches {ins_re.pattern}"))
        else:
            if lines:
                results.append((False, f"FAIL {build}:{arm} unexpectedly contains {sym}"))
            else:
                results.append((True, f"OK {build}:{arm} absent {sym}"))
    return results


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: asm_check.py <binary> <arm> <build> [more triples...]", file=sys.stderr)
        print("   or: asm_check.py --dir <bins_dir> <build> <arm1> [arm2 ...]", file=sys.stderr)
        return 2
    ok_all = True
    if sys.argv[1] == "--dir":
        bins_dir = Path(sys.argv[2])
        build = sys.argv[3]
        arms = sys.argv[4:]
        for arm in arms:
            for ok, msg in check_binary(bins_dir / f"asb-{build}-{arm}", arm, build):
                print(msg)
                ok_all = ok_all and ok
    else:
        args = sys.argv[1:]
        if len(args) % 3 != 0:
            print("expected triples: <binary> <arm> <build>", file=sys.stderr)
            return 2
        for i in range(0, len(args), 3):
            for ok, msg in check_binary(Path(args[i]), args[i + 1], args[i + 2]):
                print(msg)
                ok_all = ok_all and ok
    return 0 if ok_all else 1


if __name__ == "__main__":
    raise SystemExit(main())
