#!/usr/bin/env python3
"""Verify LeanBwt.LawAwareMath abstract counts & laws on small BWT blocks via `lake env lean`."""
from __future__ import annotations

import os
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LEAN_DIR = ROOT / "research" / "lean-bwt"


def bwt_encode(text: bytes) -> tuple[list[int], int]:
    n = len(text)
    rots = [(text[k:] + text[:k], k) for k in range(n)]
    rots.sort(key=lambda x: x[0])
    L = [text[(k - 1) % n] for _, k in rots]
    orig_ptr = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return L, orig_ptr


def maximal_runs(L: list[int]) -> list[tuple[int, int]]:
    runs = []
    i = 0
    while i < len(L):
        j = i + 1
        while j < len(L) and L[j] == L[i]:
            j += 1
        runs.append((L[i], j - i))
        i = j
    return runs


def main() -> None:
    cases = [
        ("banana", b"banana"),
        ("abracadabra", b"abracadabra"),
        ("mississippi", b"mississippi"),
        ("periodic_abababab", b"abababab"),
        ("wikidata_mini", b'{"id":"Q42","type":"item"}'),
    ]
    lean_lines = [
        "import LeanBwt.LawAwareMath",
        "open LeanBwt.LawAwareMath",
        "",
        "-- Axiom audit on headline theorems",
        "#print axioms dualStreamStep_eq",
        "#print axioms u16LutPair_exact",
        "#print axioms affineMtfApply_eq_mtfMove",
        "#print axioms dualMtfStep_eq",
        "#print axioms wordIET_strictStep_symm",
        "#print axioms b2_left_end_hits_retained_on_top",
        "#print axioms prefixPass1_eq_serialPass1",
        "#print axioms spellLitPrefix_eq_spellStream",
        "#print axioms spellStream_lit_append",
        "#print axioms dictLookups_remaining_add_saved",
        "#print axioms clusteredAnchors_readout_eq",
        "#print axioms rle1Quartet_adj_eq",
        "",
    ]

    for name, text in cases:
        L, _ = bwt_encode(text)
        runs = maximal_runs(L)
        r_str = "[" + ", ".join(f"({a}, {w})" for a, w in runs) + "]"
        # Synthesize a small code stream mixing literals (<256) and non-literals (>=256)
        codes = [b if i % 3 != 0 else 256 + (b % 4) for i, b in enumerate(L)]
        c_str = "[" + ", ".join(str(c) for c in codes) + "]"
        l_str = "[" + ", ".join(str(b) for b in L) + "]"
        lean_lines.append(f"-- Case: {name} (n={len(L)}, r={len(runs)})")
        lean_lines.append("#eval do")
        lean_lines.append(f"  let rs : List (Nat × Nat) := {r_str}")
        lean_lines.append(f"  assert! (prefixPass1 2 0 rs) == (serialPass1 2 0 rs)")
        lean_lines.append(f"  assert! (prefixPass1 16 0 rs) == (serialPass1 16 0 rs)")
        lean_lines.append(f"  let cs : List Nat := {c_str}")
        lean_lines.append(f"  let dict : Nat → List Nat := fun c => [c % 256, (c + 1) % 256]")
        lean_lines.append(f"  assert! (spellLitPrefix dict cs) == (spellStream dict cs)")
        lean_lines.append(f"  assert! ((cs.filter fun c => decide (¬ c < 256)).length + dictLookupsSaved cs) == cs.length")
        lean_lines.append(f"  let ls : List Nat := {l_str}")
        lean_lines.append(f"  assert! (affineMtfApply ls 1) == (mtfMoveList ls 1)")
        lean_lines.append(f"  assert! (affineMtfApply ls (ls.length - 1)) == (mtfMoveList ls (ls.length - 1))")
        lean_lines.append(f"  assert! (unpackU16Pair (packU16Pair 17 9 11)) == (17, 9, 11)")
        lean_lines.append(f'  IO.println "PASS {name}"')
        lean_lines.append("")

    lean_lines.append('#eval IO.println "LEAN_LAW_AWARE_RUNTIME_OK"')
    script = "\n".join(lean_lines)

    env = os.environ.copy()
    elan_bin = str(Path.home() / ".elan" / "bin")
    env["PATH"] = elan_bin + os.pathsep + env.get("PATH", "")

    with tempfile.NamedTemporaryFile("w", suffix=".lean", delete=False) as tf:
        tf.write(script)
        tmp_path = tf.name
    try:
        res = subprocess.run(
            ["lake", "env", "lean", tmp_path],
            cwd=str(LEAN_DIR),
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        print(res.stdout)
        if res.stderr:
            print("STDERR:\n", res.stderr)
        if res.returncode != 0:
            raise SystemExit(res.returncode)
        if "sorryAx" in res.stdout or "sorryAx" in res.stderr:
            raise SystemExit("ERROR: sorryAx detected in axiom audit!")
        if "LEAN_LAW_AWARE_RUNTIME_OK" not in res.stdout:
            raise SystemExit("ERROR: missing LEAN_LAW_AWARE_RUNTIME_OK")
        print(f"Verified {len(cases)}/{len(cases)} small BWT blocks + 12 theorem axiom audits cleanly (zero sorryAx).")
    finally:
        Path(tmp_path).unlink(missing_ok=True)


if __name__ == "__main__":
    main()
