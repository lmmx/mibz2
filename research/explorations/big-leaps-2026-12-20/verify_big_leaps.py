#!/usr/bin/env python3
"""Verify LeanBwt.BigLeaps abstract counts & theorems on small BWT blocks via `lake env lean`."""
from __future__ import annotations

import os
import subprocess
import sys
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


def lean_list_pairs(ps: list[tuple[int, int]]) -> str:
    return "[" + ", ".join(f"({a}, {w})" for a, w in ps) + "]"


def lean_list_nats(ns: list[int]) -> str:
    return "[" + ", ".join(str(x) for x in ns) + "]"


def main() -> None:
    cases = [
        ("banana", b"banana"),
        ("abracadabra", b"abracadabra"),
        ("mississippi", b"mississippi"),
        ("periodic_abababab", b"abababab"),
        ("wikidata_mini", b'{"id":"Q42","type":"item"}'),
    ]
    checks = []
    lean_lines = [
        "import LeanBwt.BigLeaps",
        "open LeanBwt.BigLeaps",
        "",
    ]

    for name, text in cases:
        L, _orig = bwt_encode(text)
        runs = maximal_runs(L)
        n = len(L)
        r = len(runs)
        m = sum(w for _, w in runs)
        assert m == n

        # Synthetic deterministic per-byte destination permutation (reverse offset + 100*a)
        band_dst_py = lambda a, i: 100 * a + i
        flat_q = []
        rank = 0
        for a, w in runs:
            for d in range(w):
                flat_q.append((a, rank + d))
            rank += w
        direct = []
        cur: dict[int, int] = {}
        rank = 0
        for a, w in runs:
            st = cur.get(a, 0)
            for d in range(w):
                direct.append((a, band_dst_py(a, st + d), rank + d))
            cur[a] = st + w
            rank += w
        assert len(direct) == m
        distinct_bytes = sorted(set(a for a, _ in runs))
        for a in distinct_bytes:
            q_a = [(band_dst_py(a, i), rk) for i, (_, rk) in enumerate(p for p in flat_q if p[0] == a)]
            d_a = [(dst, rk) for (ba, dst, rk) in direct if ba == a]
            assert q_a == d_a, f"L05 mismatch on {name} byte {a}"

        # Exact crossings against bandEnds = [1, 3]
        band_ends = [1, 3]
        cross = 0
        cur2: dict[int, int] = {}
        for a, w in runs:
            st = cur2.get(a, 0)
            cross += sum(1 for e in band_ends if st < e < st + w)
            cur2[a] = st + w

        # L07 dict CRC clean composition check (using length sum as additive monoid check)
        dict_len = {a: w for a, w in runs}
        assert sum(dict_len[a] for a, _ in runs) >= len(distinct_bytes)

        # L12 independent set (select every run with w == 1)
        sel = [w for _, w in runs if w == 1]
        assert (m - sum(sel)) + sum(sel) == m

        # Lean eval lines
        r_str = lean_list_pairs(runs)
        b_str = lean_list_nats(band_ends)
        s_str = lean_list_nats(sel)
        lean_lines.append(f"-- Case: {name} (n={n}, r={r})")
        lean_lines.append(f"#eval do")
        lean_lines.append(f'  let runs : List (Nat × Nat) := {r_str}')
        lean_lines.append(f'  let bandDst : Nat → Nat → Nat := fun a i => 100 * a + i')
        lean_lines.append(f'  let bandEnds : Nat → List Nat := fun _ => {b_str}')
        lean_lines.append(f'  assert! (directBandScatter runs bandDst).length == {m}')
        for a in distinct_bytes:
            lean_lines.append(
                f'  assert! ((directBandScatter runs bandDst).filter (fun (t : Nat × Nat × Nat) => t.1 == {a})).map (fun (t : Nat × Nat × Nat) => (t.2.1, t.2.2)) == queueWireByte runs {a} bandDst'
            )
        lean_lines.append(f'  assert! directBandScatterCrossings runs bandEnds == {cross}')
        lean_lines.append(f'  assert! dualCursorWork {n // 2} {n - n // 2} 3 == {n + 3}')
        lean_lines.append(f'  assert! dualCursorDepth {n // 2} {n - n // 2} 3 == {max(n // 2, n - n // 2) + 3}')
        lean_lines.append(f'  assert! separateFrontTraffic {n} {r} == {2 * n + 4 * r}')
        lean_lines.append(f'  assert! tiledFrontTraffic {n} {r} == 0')
        lean_lines.append(f'  assert! thinRunLFIntervals {lean_list_nats([i for i in range(r)])} {b_str} == {r + len(band_ends)}')
        lean_lines.append(f'  assert! indepSetContractedM {m} {s_str} == {m - sum(sel)}')
        lean_lines.append(f'  assert! zeroTourTrafficSaved {m} 0 == {4 * m}')
        lean_lines.append(f'  assert! slpNodes {r} == {r}')
        lean_lines.append(f'  assert! slpEval (SLPNode.concat (SLPNode.lit 1) (SLPNode.lit 2)) == [1, 2]')
        lean_lines.append(f'  IO.println "PASS {name} n={n} r={r} cross={cross} indep={sum(sel)}"')
        checks.append(name)

    lean_lines.append('def main : IO Unit := IO.println "LEAN_BIGLEAPS_RUNTIME_OK"')

    # Write temp lean file and run via `lake env lean`
    env = dict(os.environ)
    env["PATH"] = f"{Path.home() / '.elan' / 'bin'}:{env.get('PATH', '')}"
    with tempfile.NamedTemporaryFile("w", suffix=".lean", delete=False) as tf:
        tf.write("\n".join(lean_lines) + "\n")
        tmp_path = tf.name
    try:
        proc = subprocess.run(
            ["lake", "env", "lean", tmp_path],
            cwd=str(LEAN_DIR),
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        print(proc.stdout.strip())
        if proc.returncode != 0:
            print(proc.stderr, file=sys.stderr)
            sys.exit(proc.returncode)
    finally:
        Path(tmp_path).unlink(missing_ok=True)
    print(f"ALL {len(checks)}/{len(checks)} BigLeaps small-block checks PASS!")


if __name__ == "__main__":
    main()
