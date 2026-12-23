#!/usr/bin/env python3
"""Verify LeanBwt.HillClimbCounts against independent reference computations via `lake env lean`."""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LEAN_DIR = ROOT / "research" / "lean-bwt"
ELAN_BIN = Path.home() / ".elan" / "bin"


def ref_inline_put_counts(lens: list[int]) -> tuple[int, int, int, int, int]:
    c = [0, 0, 0, 0, 0]
    for s in lens:
        if s <= 3:
            c[0] += 1
        elif s <= 7:
            c[1] += 1
        elif s <= 16:
            c[2] += 1
        elif s <= 32:
            c[3] += 1
        else:
            c[4] += 1
    return tuple(c)


def ref_seal_band_counts(limit: int, wlens: list[int]) -> tuple[int, int, int]:
    lit = inl = lng = 0
    for w in wlens:
        if w == 0:
            lit += 1
        elif w < limit:
            inl += 1
        else:
            lng += 1
    return (lit, inl, lng)


def ref_mtf_pair_counts(lits: list[int]) -> tuple[int, int]:
    pairs = 0
    i = 0
    while i + 1 < len(lits):
        if lits[i] <= 16 and lits[i + 1] <= 16:
            pairs += 1
            i += 2
        else:
            i += 1
    trips = 0
    j = 0
    while j + 2 < len(lits):
        if lits[j] <= 7 and lits[j + 1] <= 7 and lits[j + 2] <= 7:
            trips += 1
            j += 3
        else:
            j += 1
    return pairs, trips


def ref_pack_le(bs: list[int]) -> int:
    acc = 0
    for i, b in enumerate(bs):
        acc += (b % 256) * (256 ** i)
    return acc


def ref_mtf_step(s: int, L: list[int]) -> list[int]:
    if s < len(L):
        return [L[s]] + L[:s] + L[s + 1:]
    return list(L)


def lean_list(xs: list[int]) -> str:
    return "[" + ", ".join(str(x) for x in xs) + "]"


def main() -> int:
    put_cases = [
        [],
        [2, 3, 4, 7, 8, 16, 17, 32, 33, 128],
        [2, 2, 3, 3, 5, 6, 7, 7, 9, 15, 16, 20, 32, 33, 100, 2],
    ]
    band_cases = [
        (16, []),
        (16, [0, 0, 1, 5, 15, 16, 17, 100, 0, 15, 16]),
        (16, [0, 1, 2, 14, 15, 16, 16, 0, 0, 0]),
    ]
    lit_cases = [
        [],
        [2, 3, 16, 17, 5, 6, 7, 8, 2, 2, 2, 16, 16, 33, 4, 4, 4],
        [2, 2, 3, 4, 5, 6, 7, 8, 16, 16, 20, 2, 3, 4, 5, 6, 7],
    ]
    w64_cases = [
        [[0, 1, 2, 3, 16], [0, 0, 1], [2, 17, 3], [5, 6, 7, 16, 0, 1]],
    ]

    lines = [
        "import LeanBwt.HillClimbCounts",
        "open LeanBwt.HillClimbCounts",
        "#print axioms inline7_concat_eq",
        "#print axioms inlinePutCountsOf_total",
        "#print axioms sealBandCountsOf_total",
        "#print axioms pair_rot_eq",
        "#print axioms pairIdx_fixes_ge16",
        "#print axioms firstLongPartition_eq",
        "",
    ]

    for idx, xs in enumerate(put_cases):
        p = ref_inline_put_counts(xs)
        lines.append(
            f"example : inlinePutCountsOf {lean_list(xs)} = "
            f"{{ puts_le3 := {p[0]}, puts_4_7 := {p[1]}, puts_8_16 := {p[2]}, "
            f"puts_17_32 := {p[3]}, puts_gt32 := {p[4]} }} := by decide"
        )
    for lim, ws in band_cases:
        b = ref_seal_band_counts(lim, ws)
        lines.append(
            f"example : sealBandCountsOf {lim} {lean_list(ws)} = "
            f"{{ bands_lit := {b[0]}, bands_inline := {b[1]}, bands_long := {b[2]} }} := by decide"
        )
    for ls in lit_cases:
        pr, tr = ref_mtf_pair_counts(ls)
        lines.append(f"example : countNear16Pairs {lean_list(ls)} = {pr} := by decide")
        lines.append(f"example : countNear7Triples {lean_list(ls)} = {tr} := by decide")
    for blks in w64_cases:
        exp = sum(1 for blk in blks if (ls := [x for x in blk if x > 1]) and all(x <= 16 for x in ls))
        bstr = "[" + ", ".join(lean_list(b) for b in blks) + "]"
        lines.append(f"example : countNear16Words {bstr} = {exp} := by decide")

    # Small packed concat check
    x, y = [65, 66, 67], [68, 69, 70, 71]
    assert ref_pack_le(x) + (256 ** len(x)) * ref_pack_le(y) == ref_pack_le(x + y)
    lines.append(
        f"example : packLE {lean_list(x)} + 256 ^ {len(x)} * packLE {lean_list(y)} = "
        f"packLE {lean_list(x + y)} := inline7_concat_eq _ _"
    )

    # Small MTF pair composition check across s1, s2 in 1..15
    L0 = list(range(32))
    for s1 in (1, 5, 15):
        for s2 in (1, 9, 15):
            L2 = ref_mtf_step(s2, ref_mtf_step(s1, L0))
            assert L2[16:] == L0[16:]
            lines.append(
                f"example : (List.range 32).map (pairIdx {s1} {s2}) = "
                f"{lean_list(L2)} := by decide"
            )

    code = "\n".join(lines) + "\n"
    env = dict(os.environ)
    env["PATH"] = f"{ELAN_BIN}:{env.get('PATH', '')}"
    with tempfile.NamedTemporaryFile("w", suffix=".lean", dir=LEAN_DIR, delete=False) as tf:
        tf.write(code)
        tf_path = Path(tf.name)
    try:
        proc = subprocess.run(
            ["lake", "env", "lean", tf_path.name],
            cwd=LEAN_DIR,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
    finally:
        tf_path.unlink(missing_ok=True)

    print(proc.stdout.strip())
    if proc.returncode != 0:
        print(proc.stderr.strip(), file=sys.stderr)
        return proc.returncode
    if "sorryAx" in proc.stdout or "sorryAx" in proc.stderr:
        print("ERROR: sorryAx detected!", file=sys.stderr)
        return 1
    print(f"OK: {len(put_cases)} put cases, {len(band_cases)} band cases, {len(lit_cases)} lit cases, 9 pair-rot cases verified against Lean 4.37.1 (zero sorryAx).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
