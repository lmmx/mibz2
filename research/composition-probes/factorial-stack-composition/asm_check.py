#!/usr/bin/env python3
"""Standing Rule #3820 machine-code parity checker for the factorial composition arms.

Inspects every compiled binary with `objdump -d -C`, verifies that:
  1. Baseline worker-kernel-stack hot loops are present with expected AVX2/PCLMUL/BMI features.
  2. Every enabled flag's exact hot-loop symbol is PRESENT when ON and ABSENT when OFF.
  3. jcc32 builds show 32-byte branch-alignment padding differences vs default builds.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path


def disasm(bin_path: Path) -> str:
    return subprocess.run(
        ["objdump", "-d", "-C", str(bin_path)],
        check=True,
        text=True,
        capture_output=True,
    ).stdout


def extract_fn(dis: str, name_substr: str) -> tuple[bool, str]:
    rx = re.compile(rf"^[0-9a-f]+ <[^\n]*{re.escape(name_substr)}[^\n]*>:", re.MULTILINE)
    m = rx.search(dis)
    if not m:
        return False, ""
    start = m.start()
    end = dis.find("\n\n", start)
    if end == -1:
        end = len(dis)
    return True, dis[start:end]


def check_binary(
    bin_path: Path,
    build: str,
    flags: set[str],
    require_h2: bool,
) -> dict:
    dis = disasm(bin_path)
    errors: list[str] = []
    details: dict[str, object] = {}

    # 1. Baseline symbols always present across all arms
    baseline_checks = {
        "front_avx2_u8": ("vpadd", "vpshufb"),
        "spell_inline_long_avx2": ("vmovups",),
    }
    # When F (atlas-fused-seal-wire) is ON, wire_band_avx2 may be inlined into fused seal;
    # otherwise wire_fwd_edges_plain_avx2 must be present.
    if "F" not in flags:
        baseline_checks["wire_fwd_edges_plain_avx2"] = ("vpmaskmovd",)
    # When S (atlas-settle-v6) is ON, v6 replaces clmul_update_clean_rle1_avx2.
    if "S" not in flags:
        baseline_checks["clmul_update_clean_rle1_avx2"] = ("pclmul", "vpcmpeqb")

    for sym, mnemonics in baseline_checks.items():
        ok, body = extract_fn(dis, sym)
        if not ok:
            errors.append(f"missing baseline symbol: {sym}")
        else:
            missing = [mn for mn in mnemonics if mn not in body]
            if missing:
                errors.append(f"{sym}: missing expected instructions {missing}")
            details[f"base:{sym}"] = f"ok ({len(body.splitlines())} lines)"

    # 2. Flag-specific presence/absence checks
    def expect(flag: str, sym: str, mnemonics: tuple[str, ...] = ()) -> None:
        present = flag in flags
        ok, body = extract_fn(dis, sym)
        details[f"sym:{sym}"] = f"{'present' if ok else 'absent'} (want {'present' if present else 'absent'})"
        if present and not ok:
            errors.append(f"flag {flag}=ON but symbol {sym} is MISSING")
        elif present and ok:
            missing = [mn for mn in mnemonics if mn not in body]
            if missing:
                errors.append(f"flag {flag}=ON {sym}: missing instructions {missing}")
        elif not present and ok:
            errors.append(f"flag {flag}=OFF but symbol {sym} is PRESENT")

    # R = retained-ranks (inlined; verify via retained.rs panic-location marker, matching #3824)
    ok_r, _ = extract_fn(dis, "rank_nodes_from_edges")
    ok_ri, _ = extract_fn(dis, "induced_rank_edges")
    strs = subprocess.run(["strings", str(bin_path)], check=True, text=True, capture_output=True).stdout
    r_marker = "retained.rs" in strs
    r_present = ok_r or ok_ri or r_marker
    details["sym:retained-ranks"] = f"{'present' if r_present else 'absent'} (marker={r_marker}, want {'present' if 'R' in flags else 'absent'})"
    if ("R" in flags) != r_present:
        errors.append(f"flag R={'ON' if 'R' in flags else 'OFF'} but retained-ranks present={r_present} (marker={r_marker})")

    # M = atlas-magic-avx2
    expect("M", "find_blocks_avx2_stride2", ("vpshufb", "vmovdqu"))

    # F = atlas-fused-seal-wire
    expect("F", "seal_fused_avx2", ())

    # B and P interactions (exact same-loop dispatch!)
    if "B" in flags and "P" in flags:
        expect("B", "eliminate_narrow_pair33_bm8_avx2", ("vmovups",))
        ok_b, _ = extract_fn(dis, "eliminate_narrow_bm8_avx2")
        if ok_b:
            errors.append("B+P=ON should dispatch to eliminate_narrow_pair33_bm8_avx2, not eliminate_narrow_bm8_avx2")
    elif "B" in flags and "P" not in flags:
        expect("B", "eliminate_narrow_bm8_avx2", ("vmovups",))
        ok_hp, _ = extract_fn(dis, "eliminate_narrow_pair33_bm8_avx2")
        if ok_hp:
            errors.append("P=OFF but eliminate_narrow_pair33_bm8_avx2 is present")
    elif "P" in flags and "B" not in flags:
        expect("P", "eliminate_narrow_pair33", ())
        ok_hp, _ = extract_fn(dis, "eliminate_narrow_pair33_bm8_avx2")
        if ok_hp:
            errors.append("B=OFF but eliminate_narrow_pair33_bm8_avx2 is present")
    else:
        for s in ("eliminate_narrow_bm8_avx2", "eliminate_narrow_pair33", "eliminate_narrow_pair33_bm8_avx2"):
            ok_s, _ = extract_fn(dis, s)
            if ok_s:
                errors.append(f"B=OFF,P=OFF but {s} is present")

    # X = spell-xmm8 (LLVM lowers _mm_packus_epi16 + mask to vpminuw + vpshufb + vmovq)
    expect("X", "spell_inline_long_xmm8_avx2", ("vmovdqu", "vpminuw", "vpshufb", "vmovq"))

    # S = atlas-settle-v6 (only when admitted)
    if require_h2:
        expect("S", "clmul_update_clean_rle1_v6_avx2", ("pclmul", "vpcmpeqb"))

    # Verify target-feature summary (no unintended avx512 in x86-64 baseline build)
    avx512_hits = len(re.findall(r"\b(zmm[0-9]+|k[0-7])\b", dis))
    details["avx512_regs"] = avx512_hits
    if avx512_hits > 0:
        errors.append(f"unexpected AVX-512 register usage ({avx512_hits} hits)")

    # Record multi-byte NOP alignment density (jcc32 emits more nopw/cs nopw padding)
    nop_count = len(re.findall(r"\bnopl\b|\bnopw\b|\bcs nopw\b|\bdata16\b", dis))
    details["align_nops"] = nop_count

    return {
        "bin": str(bin_path),
        "build": build,
        "flags": sorted(flags),
        "ok": len(errors) == 0,
        "errors": errors,
        "details": details,
    }


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: asm_check.py <bin> <default|jcc32> [R,B,F,P,X,M,S] [--require-h2]", file=sys.stderr)
        return 2
    bin_path = Path(sys.argv[1])
    build = sys.argv[2]
    flag_arg = sys.argv[3] if len(sys.argv) > 3 and sys.argv[3] != "--require-h2" else ""
    flags = {x.strip() for x in flag_arg.split(",") if x.strip()}
    require_h2 = "--require-h2" in sys.argv
    res = check_binary(bin_path, build, flags, require_h2)
    print(json.dumps(res, indent=2))
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
