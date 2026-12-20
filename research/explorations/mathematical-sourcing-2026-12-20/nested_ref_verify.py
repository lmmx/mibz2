#!/usr/bin/env python3
"""Verify LeanBwt/NestedRef.lean identities against direct Python BWT reference counts."""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def bwt_encode(text: bytes) -> tuple[list[int], int]:
    n = len(text)
    rots = [(text[k:] + text[:k], k) for k in range(n)]
    rots.sort(key=lambda x: x[0])
    L = [text[(k - 1) % n] for _, k in rots]
    orig_ptr = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return L, orig_ptr


def lf_perm(L: list[int]) -> list[int]:
    n = len(L)
    psi = sorted(range(n), key=lambda i: (L[i], i))
    lf = [0] * n
    for f_pos, l_pos in enumerate(psi):
        lf[l_pos] = f_pos
    return lf


def first_return_and_words(perm: list[int], labels: list, S: set[int]):
    fr = {}
    rt = {}
    rw = {}
    for x in sorted(S):
        k = 1
        cur = perm[x]
        seq = [labels[x]]
        while cur not in S:
            seq.append(labels[cur])
            cur = perm[cur]
            k += 1
        fr[x] = cur
        rt[x] = k
        rw[x] = list(reversed(seq))
    return fr, rt, rw


def check_case(name: str, text: bytes, b1: set[int], b2: set[int]) -> tuple[bool, dict]:
    assert b2.issubset(b1) and len(b2) > 0
    L, _ = bwt_encode(text)
    n = len(L)
    lf = lf_perm(L)

    # Direct B2
    fr_d, rt_d, rw_d = first_return_and_words(lf, L, b2)

    # Level 1 on B1
    fr1, rt1, rw1 = first_return_and_words(lf, L, b1)
    # Assign compact token IDs for distinct level-1 return words
    word_to_id: dict[tuple[int, ...], int] = {}
    dict1: list[list[int]] = []
    tok1: dict[int, int] = {}
    for y in sorted(b1):
        key = tuple(rw1[y])
        if key not in word_to_id:
            word_to_id[key] = len(dict1)
            dict1.append(rw1[y])
        tok1[y] = word_to_id[key]

    # Level 2 on B2 via B1's first return (reference words!)
    fr2, rt2_refs, rw2_refs = first_return_and_words(fr1, tok1, b2)

    # Verify transitivity + exact expansion + reference-chasing conservation
    for x in sorted(b2):
        expanded = []
        for t in rw2_refs[x]:
            expanded.extend(dict1[t])
        assert fr2[x] == fr_d[x], f"{name}: fr mismatch at {x}"
        assert expanded == rw_d[x], f"{name}: expandRef mismatch at {x}"

    sum_ref_lens = sum(len(rw2_refs[x]) for x in b2)
    sum_expanded_bytes = sum(len(rw_d[x]) for x in b2)
    # Check if single-cycle on B1
    x0 = next(iter(b1))
    seen = set()
    cur = x0
    while cur not in seen:
        seen.add(cur)
        cur = fr1[cur]
    single_cyc = len(seen) == len(b1)
    if single_cyc:
        assert sum_ref_lens == len(b1), f"{name}: sum_ref_lens {sum_ref_lens} != |B1| {len(b1)}"
        assert sum_expanded_bytes == n, f"{name}: sum_bytes {sum_expanded_bytes} != n {n}"
    else:
        assert sum_ref_lens <= len(b1)

    return True, {
        "n": n,
        "m1": len(b1),
        "m2": len(b2),
        "g1": len(dict1),
        "sum_refs": sum_ref_lens,
        "sum_bytes": sum_expanded_bytes,
        "single_cyc": single_cyc,
    }


def main() -> None:
    cases = [
        ("banana", b"banana", {0, 1, 3, 4}, {0, 3}),
        ("mississippi", b"mississippi", {0, 1, 2, 5, 7, 9}, {0, 2, 7}),
        ("abracadabra", b"abracadabra", {0, 2, 4, 6, 8, 10}, {0, 4, 8}),
        ("periodic_abababab", b"abababab", {0, 2, 4, 6}, {0, 4}),
        ("wikidata_mini", b'{"id":"Q42","type":"item"}!', set(range(0, 27, 2)), set(range(0, 27, 6))),
    ]
    for name, text, b1, b2 in cases:
        ok, info = check_case(name, text, b1, b2)
        assert ok
        print(
            f"PASS {name:20s} n={info['n']:2d} m1={info['m1']:2d} m2={info['m2']:2d} "
            f"G1={info['g1']:2d} sum_refs={info['sum_refs']:2d} bytes={info['sum_bytes']:2d} "
            f"single_cyc={info['single_cyc']}"
        )

    # Also evaluate LeanBwt.NestedRef theorems directly with lake env lean if elan is ready
    lean_bin = Path.home() / ".elan" / "bin"
    if (lean_bin / "lake").exists() and (ROOT / "research/lean-bwt/.lake/build/lib/lean/LeanBwt/NestedRef.olean").exists():
        env = os.environ.copy()
        env["PATH"] = f"{lean_bin}:{env['PATH']}"
        lean_code = """
import LeanBwt.NestedRef
open LeanBwt

#check @nested_returnWord_exact
#check @sum_firstReturnTime_eq_card_of_singleCycle
#check @nestedRef_chases_eq_m1
#check @expandRef_append
#check @refWordIET_step_expand
#check @refWordIET_wordAt_expand

def main : IO Unit := do
  let dict1 : Nat → List Char := fun t => if t == 0 then ['a','b'] else ['c']
  let r1 : RefWord Nat := [0, 1]
  let r2 : RefWord Nat := [1, 0]
  assert! (expandRef dict1 (r1 ++ r2) == expandRef dict1 r1 ++ expandRef dict1 r2)
  assert! ((expandRef dict1 (r1 ++ r2)).length == 6)
  IO.println "LEAN_NESTEDREF_RUNTIME_OK"
"""
        with tempfile.NamedTemporaryFile("w", suffix=".lean", delete=False) as tf:
            tf.write(lean_code)
            tf_path = Path(tf.name)
        try:
            proc = subprocess.run(
                ["lake", "env", "lean", "--run", str(tf_path)],
                cwd=ROOT / "research/lean-bwt",
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            if proc.returncode != 0:
                print("Lean check stderr:", proc.stderr, file=sys.stderr)
                sys.exit(proc.returncode)
            print(proc.stdout.strip())
        finally:
            tf_path.unlink(missing_ok=True)
    else:
        print("(Note: NestedRef.olean not built yet; skipping Lean runtime snippet)")


if __name__ == "__main__":
    main()
