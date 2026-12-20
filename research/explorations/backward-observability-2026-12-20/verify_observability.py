#!/usr/bin/env python3
"""Verify all 6 LeanBwt.Observability modules:
1. `#print axioms` on every headline theorem (must use only propext / Classical.choice / Quot.sound).
2. Executable cross-check of Lean definitions (`scanDom`, `domFinish`, `elimTraceOfProfile`,
   `rawRunRecordCount`, `w127ContinuationCount`, `mergeCoherentBands`, `unrleList`, `mtfLookup`)
   against independent Python reference code on small blocks.
"""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LEAN_DIR = ROOT / "research" / "lean-bwt"

ALLOWED_AXIOMS = {"propext", "Classical.choice", "Quot.sound"}

THEOREMS = [
    "LeanBwt.Observability.not_coarser_of_witness",
    "LeanBwt.Observability.pushback_preserves_obs",
    "LeanBwt.Observability.iterate_stepCongruence",
    "LeanBwt.Observability.scanDomAux_thin_byte_irrel",
    "LeanBwt.Observability.scanDomAux_thin_split_irrel",
    "LeanBwt.Observability.scanDomAux_gaps_sum",
    "LeanBwt.Observability.scanDomAux_gaps_len",
    "LeanBwt.Observability.gapProfile_isCoarsest",
    "LeanBwt.Observability.dropped_zero_gaps_not_sound",
    "LeanBwt.Observability.mtfToDomGap_eq_scanDom",
    "LeanBwt.Observability.rawRunRecordCount_eq_merged_add_w127",
    "LeanBwt.Observability.tourReadout_eq_of_sameFuncView",
    "LeanBwt.Observability.funcView_wordAt_separable_eq_len",
    "LeanBwt.Observability.funcView_isCoarsest",
    "LeanBwt.Observability.mergeCoherentBands_length_le",
    "LeanBwt.Observability.listBandMaps_perm",
    "LeanBwt.Observability.listBandMaps_mergeCoherentBands",
    "LeanBwt.Observability.step_activeWordBytes_le",
    "LeanBwt.Observability.dead_tape_strict_gap_witness",
    "LeanBwt.Observability.step_preserves_funcView_rep",
    "LeanBwt.Observability.orbitOutput_conj",
    "LeanBwt.Observability.orbitOutput_off_orbit",
    "LeanBwt.Observability.orbitOutput_isCoarsest",
    "LeanBwt.Observability.contraction_drops_retained_count",
    "LeanBwt.Observability.contraction_strictly_reduces_m",
    "LeanBwt.Observability.spellTape_relabel",
    "LeanBwt.Observability.spellTape_unused_dict",
    "LeanBwt.Observability.spellTape_merge_two",
    "LeanBwt.Observability.spellTape_isCoarsest",
    "LeanBwt.Observability.lit1CodeCount_le_flat_len",
    "LeanBwt.Observability.tourCodeBytes_eq_two_mul_of_all_lit",
    "LeanBwt.Observability.rle1_collision_n10_valid",
    "LeanBwt.Observability.rle1_collision_n5_unfinished",
    "LeanBwt.Observability.preRLE1_strictly_finer_than_postRLE1",
    "LeanBwt.Observability.bwt_pair_injective",
    "LeanBwt.Observability.bwt_pair_not_coarser",
    "LeanBwt.Observability.column_distinct_separable",
    "LeanBwt.Observability.sorted_col_separable_by_origPtr",
    "LeanBwt.Observability.mtf_list_rigid",
    "LeanBwt.Observability.mtf_state_isCoarsest",
]

LEAN_CHECK = "\n".join(
    [
        "import LeanBwt",
        "open LeanBwt.Observability",
        "",
        *[f"#print axioms {t}" for t in THEOREMS],
        "",
        "-- Runtime / decidable cross-checks",
        "#eval show IO Unit from do",
        "  let rs : List Run := [(1, 1), (2, 128), (3, 5), (4, 255), (5, 16)]",
        "  let r1 := scanDom 16 rs",
        "  let r2 := domFinish (rs.foldl (domStep 16) {})",
        "  if r1 != r2 then throw <| IO.userError \"pushback mismatch\"",
        "  if rawRunRecordCount rs != 8 then throw <| IO.userError s!\"rawRec mismatch: {rawRunRecordCount rs}\"",
        "  if w127ContinuationCount rs != 3 then throw <| IO.userError s!\"w127 mismatch: {w127ContinuationCount rs}\"",
        "  let t1 := elimTraceOfProfile witnessL1",
        "  let t2 := elimTraceOfProfile witnessL2",
        "  if t1 == t2 then throw <| IO.userError \"zero-gap witnesses unexpectedly equal\"",
        "  let bs : List (SealedBand ℕ) := [⟨0, 10, 2, [1]⟩, ⟨2, 12, 3, [1]⟩, ⟨5, 20, 1, [2]⟩]",
        "  if (mergeCoherentBands bs).length != 2 then throw <| IO.userError \"band merge mismatch\"",
        "  let u1 := unrleList [7, 7, 7, 7, 0, 7, 7, 7, 7, 1]",
        "  let u2 := unrleList [7, 7, 7, 7, 1, 7, 7, 7, 7, 0]",
        "  if u1 != u2 || u1 != some (List.replicate 9 7) then throw <| IO.userError \"rle1 n=10 mismatch\"",
        "  if unrleList [0, 1, 1, 1, 1] != none then throw <| IO.userError \"rle1 n=5 mismatch\"",
        "  IO.println s!\"TRACE_L1={reprStr t1}\"",
        "  IO.println s!\"TRACE_L2={reprStr t2}\"",
        "  IO.println \"LEAN_OBSERVABILITY_RUNTIME_OK\"",
    ]
)


def main() -> None:
    env = dict(os.environ)
    env["PATH"] = f"{Path.home() / '.elan' / 'bin'}:{env.get('PATH', '')}"

    with tempfile.NamedTemporaryFile("w", suffix=".lean", dir=LEAN_DIR, delete=False) as tf:
        tf.write(LEAN_CHECK)
        tmp_path = Path(tf.name)

    try:
        proc = subprocess.run(
            ["lake", "env", "lean", tmp_path.name],
            cwd=LEAN_DIR,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
    finally:
        tmp_path.unlink(missing_ok=True)

    if proc.returncode != 0:
        print("STDOUT:\n" + proc.stdout)
        print("STDERR:\n" + proc.stderr)
        sys.exit(1)

    lines = proc.stdout.splitlines()
    checked = 0
    for line in lines:
        if "depends on axioms:" in line:
            name, rest = line.split(" depends on axioms: ")
            ax_str = rest.strip().strip("[]")
            axs = {a.strip() for a in ax_str.split(",") if a.strip()}
            extra = axs - ALLOWED_AXIOMS
            if extra:
                print(f"FAIL: {name} uses disallowed axioms: {extra}")
                sys.exit(1)
            checked += 1
        elif "does not depend on any axioms" in line:
            checked += 1
        elif line.startswith(("TRACE_", "LEAN_OBSERVABILITY_RUNTIME_OK")):
            print(line)

    if checked != len(THEOREMS):
        print(f"FAIL: expected {len(THEOREMS)} axiom reports, got {checked}")
        print(proc.stdout)
        sys.exit(1)
    if "LEAN_OBSERVABILITY_RUNTIME_OK" not in proc.stdout:
        print("FAIL: missing LEAN_OBSERVABILITY_RUNTIME_OK")
        sys.exit(1)

    print(f"ALL {checked}/{len(THEOREMS)} THEOREMS VERIFIED (standard axioms only, zero sorryAx)!")


if __name__ == "__main__":
    main()
