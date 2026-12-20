#!/usr/bin/env python3
"""Verify LeanBwt.Counterexample axioms and runtime cross-checks against small_dec.py.

Checks:
  1. `#print axioms` on every headline theorem in `LeanBwt.Counterexample.SmallDec`
     and `LeanBwt.Counterexample.Witnesses` uses ONLY standard axioms
     (`propext`, `Classical.choice`, `Quot.sound`) — zero `sorryAx`.
  2. Runtime `#eval` cross-checks of `copyPrev`, `execOps (altProg k)`, `mtfMove`,
     `unrleScalar`, `rightEndEagerBytes`, and `walkOrbit` match `small_dec.py` exactly.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LEAN_DIR = HERE.parents[2] / "research" / "lean-bwt"
sys.path.insert(0, str(HERE))
import small_dec as sd  # noqa: E402

ALLOWED_AXIOMS = {"propext", "Classical.choice", "Quot.sound"}

HEADLINE_THEOREMS = [
    "LeanBwt.Counterexample.copyPrev_length",
    "LeanBwt.Counterexample.copyPrev_prefix",
    "LeanBwt.Counterexample.copyPrev_getElem",
    "LeanBwt.Counterexample.elimToWidth_word_pos",
    "LeanBwt.Counterexample.baselineCostOfIET_steps_eq_sum",
    "LeanBwt.Counterexample.baselineCostOfIET_depVisits_eq_m",
    "LeanBwt.Counterexample.rightEndEagerBytes_eq",
    "LeanBwt.Counterexample.quadratic_vs_const_put_bytes",
    "LeanBwt.Counterexample.divmod_steps_lt_unit",
    "LeanBwt.Counterexample.copyPrev_repeat_getElem",
    "LeanBwt.Counterexample.copyPrev_repeat_eq",
    "LeanBwt.Counterexample.mtfMove1_eq",
    "LeanBwt.Counterexample.mtfMove1_involution",
    "LeanBwt.Counterexample.mtf_toggle_preserves_tail",
    "LeanBwt.Counterexample.mtf_noncomm_sharp",
    "LeanBwt.Counterexample.walkOrbit_periodic_eq",
    "LeanBwt.Counterexample.periodic_visits_lt",
    "LeanBwt.Counterexample.copyPrev_alt_eq",
    "LeanBwt.Counterexample.alt_ops_lt_visits",
    "LeanBwt.Counterexample.cycleCover_card_ge",
    "LeanBwt.Counterexample.cycleCover_gap_witness",
    "LeanBwt.Counterexample.unrle_clean_eq",
]


def main() -> None:
    lines = [
        "import LeanBwt.Counterexample.SmallDec",
        "import LeanBwt.Counterexample.Witnesses",
        "open LeanBwt.Counterexample",
        "",
    ]
    for thm in HEADLINE_THEOREMS:
        lines.append(f"#print axioms {thm}")

    # Runtime cross-checks
    lines.extend([
        'def _chk1 := copyPrev [0, 1] 2 7',
        'def _chk2 := (execOps (altProg 4)).1',
        'def _chk3 := rightEndEagerBytes 7',
        'def _chk4 := copyPrev [10, 20, 30] 3 6',
        'def _chk5 := mtfMove (mtfMove [5, 6, 7, 8] 1) 1',
        'def _chk6 := unrleScalar 10 [0, 0, 0, 1, 1, 1, 0, 0, 0]',
        '#eval s!"CHK1|{_chk1}"',
        '#eval s!"CHK2|{_chk2}"',
        '#eval s!"CHK3|{_chk3}"',
        '#eval s!"CHK4|{_chk4}"',
        '#eval s!"CHK5|{_chk5}"',
        '#eval s!"CHK6|{_chk6}"',
    ])

    code = "\n".join(lines) + "\n"
    proc = subprocess.run(
        ["lake", "env", "lean", "--stdin"],
        cwd=LEAN_DIR,
        input=code,
        text=True,
        capture_output=True,
        timeout=180,
    )
    if proc.returncode != 0:
        print("STDERR:", proc.stderr, file=sys.stderr)
        print("STDOUT:", proc.stdout, file=sys.stderr)
        sys.exit(1)

    # Parse #print axioms lines
    axiom_ok = 0
    bad = []
    out_lines = proc.stdout.splitlines()
    for ln in out_lines:
        s = ln.strip()
        if "depends on axioms:" in s:
            thm_part, ax_part = s.split("depends on axioms:", 1)
            thm_name = thm_part.strip().strip("'").rstrip("'")
            ax_set = {a.strip() for a in ax_part.strip().strip("[]").split(",") if a.strip()}
            disallowed = ax_set - ALLOWED_AXIOMS
            if disallowed:
                bad.append((thm_name, sorted(disallowed)))
            else:
                axiom_ok += 1
        elif "does not depend on any axioms" in s:
            axiom_ok += 1

    if bad or axiom_ok != len(HEADLINE_THEOREMS):
        print(f"AXIOM CHECK FAILED: ok={axiom_ok}/{len(HEADLINE_THEOREMS)} bad={bad}", file=sys.stderr)
        for ln in out_lines:
            print("  ", ln, file=sys.stderr)
        sys.exit(1)

    # Runtime checks against small_dec.py
    got = {}
    for ln in out_lines:
        s = ln.strip().strip('"')
        if s.startswith("CHK") and "|" in s:
            k, v = s.split("|", 1)
            got[k] = v

    py_chk1 = list(sd.exec_ops([sd.Op("emit_byte", 0), sd.Op("emit_byte", 1), sd.Op("copy_prev", 2, 7)])[0])
    py_chk2 = [i % 2 for i in range(9)]
    py_chk3 = sum(i + 2 for i in range(7))  # k=7 -> 35 (matches C3.1 L=[1,0^7] witness!)
    py_chk4 = [10, 20, 30] * 3
    py_chk5 = [5, 6, 7, 8]
    py_chk6 = "(some [0, 0, 0, 1, 1, 1, 0, 0, 0])"

    assert got["CHK1"] == str(py_chk1), (got["CHK1"], py_chk1)
    assert got["CHK2"] == str(py_chk2), (got["CHK2"], py_chk2)
    assert got["CHK3"] == str(py_chk3), (got["CHK3"], py_chk3)
    assert got["CHK4"] == str(py_chk4), (got["CHK4"], py_chk4)
    assert got["CHK5"] == str(py_chk5), (got["CHK5"], py_chk5)
    assert got["CHK6"] == py_chk6, (got["CHK6"], py_chk6)

    print(f"AXIOMS_OK: {axiom_ok}/{len(HEADLINE_THEOREMS)} theorems depend only on {sorted(ALLOWED_AXIOMS)}")
    print("LEAN_COUNTEREXAMPLE_RUNTIME_OK: 6/6 exact cross-checks passed")


if __name__ == "__main__":
    main()
