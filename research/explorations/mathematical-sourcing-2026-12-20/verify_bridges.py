#!/usr/bin/env python3
"""Verify LeanBwt/MathBridges.lean identities against direct Python BWT reference counts."""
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


def lf_and_psi(L: list[int]) -> tuple[list[int], list[int], list[int]]:
    n = len(L)
    psi = sorted(range(n), key=lambda i: (L[i], i))
    lf = [0] * n
    for f_pos, l_pos in enumerate(psi):
        lf[l_pos] = f_pos
    F = [L[p] for p in psi]
    return lf, psi, F


def descents(seq: list[int]) -> int:
    return sum(1 for i in range(len(seq) - 1) if seq[i + 1] < seq[i])


def trans_pieces(seq: list[int]) -> int:
    if not seq:
        return 0
    return 1 + sum(1 for i in range(len(seq) - 1) if seq[i + 1] != seq[i] + 1)


def cyclic_breaks(L: list[int]) -> int:
    n = len(L)
    if n == 0:
        return 0
    return sum(1 for i in range(n) if L[i] != L[(i + 1) % n])


def check_text(name: str, text: bytes) -> None:
    L, _ = bwt_encode(text)
    n = len(L)
    lf, psi, F = lf_and_psi(L)

    # 1. Optimal-transport identity: F[lf[x]] == L[x] and L[psi[p]] == F[p]
    for x in range(n):
        assert F[lf[x]] == L[x], f"{name}: F[lf[{x}]] != L[{x}]"
        assert L[psi[x]] == F[x], f"{name}: L[psi[{x}]] != F[{x}]"

    # 2. PGM / descent lower bound: 1 + descents(seq) <= transPieces(seq) <= len(seq)
    for label, seq in [("psi", psi), ("lf", lf)]:
        d = descents(seq)
        tp = trans_pieces(seq)
        assert 1 + d <= tp <= len(seq), f"{name}/{label}: {1+d} <= {tp} <= {len(seq)} failed"

    # 3. SL(2,Z) horizontal-shear invariance: cyclicBreaks(shift k L) == cyclicBreaks(L)
    cb0 = cyclic_breaks(L)
    for k in range(n + 1):
        shifted = [L[(i + k) % n] for i in range(n)]
        assert cyclic_breaks(shifted) == cb0, f"{name}: shift {k} changed cyclicBreaks"

    print(
        f"PASS {name:18s} n={n:2d} des(psi)={descents(psi):2d} pieces(psi)={trans_pieces(psi):2d} "
        f"des(lf)={descents(lf):2d} cyclicBreaks={cb0:2d}"
    )


def main() -> None:
    for name, text in [
        ("banana", b"banana"),
        ("mississippi", b"mississippi"),
        ("abracadabra", b"abracadabra"),
        ("all_equal", b"aaaaaa"),
        ("wikidata_mini", b'{"id":"Q42","type":"item"}!'),
    ]:
        check_text(name, text)

    # Also verify edge-class conservation and packedEdgeBytes monotonicity
    lens = [1, 1, 2, 16, 17, 64, 65, 200]
    lit1 = sum(1 for w in lens if w <= 1)
    inl = sum(1 for w in lens if 2 <= w <= 16)
    l17_64 = sum(1 for w in lens if 17 <= w <= 64)
    lgt64 = sum(1 for w in lens if w > 64)
    assert lit1 + inl + l17_64 + lgt64 == len(lens)
    assert l17_64 + lgt64 == sum(1 for w in lens if w > 16)
    assert (1000 * 17 + 7) // 8 <= (1000 * 18 + 7) // 8
    # Bridge I F-bucket coordinate factorization check
    F_sample = [0, 0, 1, 1, 1, 5, 5, 9]
    for x, fx in enumerate(F_sample):
        b_start = sum(1 for v in F_sample if v < fx)
        b_cnt = sum(1 for v in F_sample if v == fx)
        b_off = sum(1 for j, v in enumerate(F_sample) if v == fx and j < x)
        assert b_start + b_off == x and b_off < b_cnt < 32768
    print("PASS edge_class_packed_bytes_and_bridgeI_fbucket")

    lean_bin = Path.home() / ".elan" / "bin"
    if (lean_bin / "lake").exists() and (ROOT / "research/lean-bwt/.lake/build/lib/lean/LeanBwt/MathBridges.olean").exists():
        env = os.environ.copy()
        env["PATH"] = f"{lean_bin}:{env['PATH']}"
        lean_code = """
import LeanBwt.MathBridges
open LeanBwt

#check @lf_preserves_F
#check @literal_returnWord_eq_F
#check @first_emitted_byte_eq_F
#check @returnWord_head_eq_F
#check @descents_le_transBreaks
#check @descents_add_one_le_transPieces
#check @transPieces_le_length
#check @cyclicBreaks_shift
#check @countEdgeClasses_sum
#check @countEdgeClasses_long_eq
#check @packedEdgeBytes_mono_bits
#check @monotone_FCol
#check @bucketOffset_lt_bucketCount
#check @bucketStart_add_bucketOffset
#check @bucketOffset_lt_pow15
#check @bridgeI_lfm_exact

def main : IO Unit := do
  let seq := [3, 4, 1, 2, 5, 0]
  assert! (descents seq == 2)
  assert! (transPieces seq == 4)
  assert! (1 + descents seq ≤ transPieces seq)
  let c := countEdgeClasses [1, 1, 2, 16, 17, 64, 65, 200]
  assert! (c.lit1 == 2 && c.inl2_16 == 2 && c.long17_64 == 2 && c.longGt64 == 2)
  assert! (packedEdgeBytes 1000 17 ≤ packedEdgeBytes 1000 18)
  let F : Fin 8 → Nat := fun i => #[0, 0, 1, 1, 1, 5, 5, 9][i.val]!
  for x in List.finRange 8 do
    assert! (bucketStart F (F x) + bucketOffset F x == x.val)
    assert! (bucketOffset F x < bucketCount F (F x))
  IO.println "LEAN_MATHBRIDGES_RUNTIME_OK"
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
        print("(Note: MathBridges.olean not built yet; skipping Lean runtime snippet)")


if __name__ == "__main__":
    main()
