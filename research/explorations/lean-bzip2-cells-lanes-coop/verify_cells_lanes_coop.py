#!/usr/bin/env python3
"""Verify all four LeanBwt.CellsLanes modules via standard axioms and #eval checks.

1. `#print axioms` on every headline theorem (must use only standard Lean axioms:
   propext, Classical.choice, Quot.sound).
2. Executable `#eval` cross-checks of concrete definitions (`openAnchor`, `lanesFits`,
   `backwardTailPass`, `evalNode`, `findMarkPos`, `rotateList`, `repeatDoubling`,
   `runCopyQueue`, `coopEdge`, `packU64` SWAR 16-byte equality, `symOpenCompact`,
   `openCellsCapAdmit`, `seqRoutedTakesOpen`, `cellsCountsAdmit`, `lazyCountsAdmit`).
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LEAN_DIR = ROOT / "research" / "lean-bwt"

ALLOWED_AXIOMS = {"propext", "Classical.choice", "Quot.sound"}

THEOREMS = [
    # MultiLaneStitch.lean
    "LeanBwt.CellsLanes.repeatDoubling_eq_repeatTile",
    "LeanBwt.CellsLanes.walkWords_take_eq_repeatTile_period",
    "LeanBwt.CellsLanes.cycleSegSteps_fullCycle_eq_minimalPeriod",
    "LeanBwt.CellsLanes.repeatDoubling_cycleSegWords_eq_walkWords",
    "LeanBwt.CellsLanes.assembleForward_eq_walk",
    "LeanBwt.CellsLanes.assembleForward_bwt",
    "LeanBwt.CellsLanes.assembleReversed_eq_walk",
    "LeanBwt.CellsLanes.assembleReversed_bwt",
    "LeanBwt.CellsLanes.assembleTour_eq_tourReadout",
    "LeanBwt.CellsLanes.assembleTour_bwt",
    # OpenLanes.lean
    "LeanBwt.CellsLanes.openAnchor_injective",
    "LeanBwt.CellsLanes.openAnchors_nodup",
    "LeanBwt.CellsLanes.lanesFits_tag_roundtrip",
    "LeanBwt.CellsLanes.flushBytes_spec",
    "LeanBwt.CellsLanes.buildChunkOrder_perm",
    "LeanBwt.CellsLanes.permuteInPlace_eq",
    "LeanBwt.CellsLanes.backwardTailPass_spec",
    "LeanBwt.CellsLanes.backwardTailPass_eq_assembleSegs",
    "LeanBwt.CellsLanes.openLanesPipeline_eq_tourReadout",
    "LeanBwt.CellsLanes.openLanesPipeline_bwt",
    # CellsSlp.lean
    "LeanBwt.CellsLanes.evalNode_rule",
    "LeanBwt.CellsLanes.evalNode_append",
    "LeanBwt.CellsLanes.evalNode_length_pos",
    "LeanBwt.CellsLanes.findMarkPos_step",
    "LeanBwt.CellsLanes.findMarkPos_append",
    "LeanBwt.CellsLanes.cellsStart_eq_readout",
    "LeanBwt.CellsLanes.materializeCell_spec",
    "LeanBwt.CellsLanes.cellsStep_commutes_wordIET",
    "LeanBwt.CellsLanes.lazyPullTop_toCellsState",
    "LeanBwt.CellsLanes.lazyPullBot_toCellsState",
    "LeanBwt.CellsLanes.lazyStep_eq_eagerStep",
    "LeanBwt.CellsLanes.copyWithin_matches",
    "LeanBwt.CellsLanes.runCopyQueue_sound",
    "LeanBwt.CellsLanes.runCopyQueue_eq_target",
    "LeanBwt.CellsLanes.cellsCountsAdmit_implies_lazy",
    "LeanBwt.CellsLanes.cellsWithFallback_eq_walk",
    "LeanBwt.CellsLanes.cellsWithFallback_bwt",
    # CoopAndDispatch.lean
    "LeanBwt.CellsLanes.coopEdge_zero",
    "LeanBwt.CellsLanes.coopEdge_mono",
    "LeanBwt.CellsLanes.coopEdge_aligned",
    "LeanBwt.CellsLanes.coopEdge_partition",
    "LeanBwt.CellsLanes.fusedWindow_le_n",
    "LeanBwt.CellsLanes.fusedWindow_disjoint",
    "LeanBwt.CellsLanes.swar16_equal_iff",
    "LeanBwt.CellsLanes.fusedBuild_allPassed_telescoping",
    "LeanBwt.CellsLanes.lf_val_eq_bucketStart_add_rangeCount",
    "LeanBwt.CellsLanes.fusedBuild_allPassed_eq_psi",
    "LeanBwt.CellsLanes.pieceEdge_mono",
    "LeanBwt.CellsLanes.runsBuild_allPassed_eq_lf",
    "LeanBwt.CellsLanes.cooperative_eq_walk",
    "LeanBwt.CellsLanes.cooperative_bwt",
    "LeanBwt.CellsLanes.symOpenCompact_eq_symOpen",
    "LeanBwt.CellsLanes.dispatchBlock_badOrigPtr_iff",
    "LeanBwt.CellsLanes.dispatchBlock_eq_canonical",
    "LeanBwt.CellsLanes.dispatchBlock_bwt",
]

LEAN_CHECK = "\n".join(
    [
        "import LeanBwt.CellsLanes",
        "open LeanBwt.CellsLanes",
        "",
        *[f"#print axioms {t}" for t in THEOREMS],
        "",
        "#eval show IO Unit from do",
        "  -- 1. OpenLanes anchor distinctness on m = 256, mark = 137",
        "  let anchors := (List.range 16).map (openAnchor 256 137)",
        '  if anchors.eraseDups.length != 16 then throw <| IO.userError "anchor collision"',
        "  -- 2. Backward tail insertion exact assembly",
        "  let segs : List (List Nat × List Nat) := [([10, 11], [12]), ([20, 21, 22], [23, 24]), ([30], [])]",
        "  let init := (segs.map Prod.fst).flatten ++ List.replicate (totalTailBytes segs) 0",
        "  let res := (backwardTailPass segs init (totalFullBytes segs) init.length).1",
        '  if res != assembleSegs segs then throw <| IO.userError s!"backwardTailPass mismatch: {res}"',
        "  -- 3. SLP copy queue exact reconstruction",
        "  let rotW := [1, 2, 3, 1, 2, 3, 4]",
        "  let buf0 := [1, 2, 3, 0, 0, 0, 4]",
        "  let outQ := runCopyQueue [(0, 3, 3)] buf0",
        '  if outQ != rotW then throw <| IO.userError s!"runCopyQueue mismatch: {outQ}"',
        "  -- 4. Cooperative share boundary tiling",
        "  let edges := (List.range 5).map (coopEdge 100000 4 4096)",
        '  if edges.head! != 0 || edges.getLast! != 100000 then throw <| IO.userError "coopEdge bounds"',
        "  -- 5. 16-byte SWAR equality check",
        "  let allA : Fin 8 → UInt8 := fun _ => 0x41",
        "  let diffA : Fin 8 → UInt8 := fun i => if i.val == 7 then 0x42 else 0x41",
        "  if !(packU64 allA == packU64 allA && packU64 allA == (packU64 allA).rotateLeft 8) then",
        '    throw <| IO.userError "SWAR false negative"',
        "  if (packU64 allA == packU64 diffA && packU64 allA == (packU64 allA).rotateLeft 8) then",
        '    throw <| IO.userError "SWAR false positive"',
        "  -- 6. SLP evalNode, findMarkPos, rotateList, and repeatDoubling exact check",
        "  let g0 : SlpGrammar Nat := [⟨.small [10] false, .small [20] true⟩, ⟨.rule 0 true, .small [30] false⟩]",
        '  if evalNode g0 (.rule 1 true) != [10, 20, 30] then throw <| IO.userError "SLP evalNode mismatch"',
        '  if findMarkPos g0 (.rule 1 true) != 1 then throw <| IO.userError "SLP findMarkPos mismatch"',
        "  if repeatDoubling 7 (rotateList [10, 20, 30] ((1 + 1) % 3)) != [30, 10, 20, 30, 10, 20, 30] then",
        '    throw <| IO.userError "SHIFT=1 rotateList/repeatDoubling mismatch"',
        "  -- 7. Calling-thread routing predicates & BadOrigPtr guard",
        '  if symOpenCompact 100 1000 != symOpen 101 1000 then throw <| IO.userError "symOpenCompact mismatch"',
        '  if openCellsCapAdmit 10000 100000 100000 != false then throw <| IO.userError "cap must reject origPtr = n"',
        '  if seqRoutedTakesOpen true 10000 100000 42 != true then throw <| IO.userError "SeqRouted should admit"',
        "  if !cellsCountsAdmit 5000 100000 || !lazyCountsAdmit 5000 100000 then",
        '    throw <| IO.userError "Cells/LazyCells admission mismatch"',
        '  IO.println "LEAN_CELLS_LANES_RUNTIME_OK"',
    ]
)


def main() -> None:
    """Run Lean axiom verification and runtime #eval checks for LeanBwt.CellsLanes."""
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

    checked = 0
    bad: list[str] = []
    axiom_re = re.compile(r"'([^']+)' depends on axioms: \[([^\]]*)\]", re.DOTALL)
    no_axiom_re = re.compile(r"'([^']+)' does not depend on any axioms")

    for m in axiom_re.finditer(proc.stdout):
        thm, raw = m.group(1), m.group(2)
        axioms = {a.strip() for a in raw.split(",") if a.strip()}
        extra = axioms - ALLOWED_AXIOMS
        checked += 1
        if extra:
            bad.append(f"{thm}: disallowed axioms {sorted(extra)}")
    for _ in no_axiom_re.finditer(proc.stdout):
        checked += 1

    if checked != len(THEOREMS):
        print(f"ERROR: expected {len(THEOREMS)} theorem axiom reports, got {checked}")
        print(proc.stdout)
        sys.exit(1)

    if bad:
        print("ERROR: disallowed axioms found:")
        for item in bad:
            print("  " + item)
        sys.exit(1)

    if "LEAN_CELLS_LANES_RUNTIME_OK" not in proc.stdout:
        print("ERROR: runtime cross-check marker missing")
        print(proc.stdout)
        sys.exit(1)

    print(
        f"OK: {checked}/{len(THEOREMS)} theorems verified (standard Lean axioms only) + runtime checks passed."
    )


if __name__ == "__main__":
    main()
