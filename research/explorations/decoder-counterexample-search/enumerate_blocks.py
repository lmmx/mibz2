#!/usr/bin/env python3
"""Enumerate the small-world block universe and compute baseline P_mibz2 costs.

Universe:
  1. Valid BWT blocks:
       - q=2, n=1..8 (all 510 strings)
       - q=3, n=1..7 (all 3,279 strings)
       - q=3, n=8 (symmetry-reduced orbits under S_3 letter relabeling: 1,094 orbits from 6,561 strings)
  2. Arbitrary/malformed columns L in Sigma^n with all orig_ptr in [0, n):
       - q=2, n=1..6 (all 126 columns, 504 (L, orig_ptr) pairs)
       - q=3, n=1..5 (all 363 columns, 1,647 (L, orig_ptr) pairs)

Also cross-verifies SmallDec's `run_mibz2_ofcol` and `run_mibz2_open` against
`LeanBwt.Cost` via `lake env lean` on a representative sample when Lean is available.
"""
from __future__ import annotations

import itertools
import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import small_dec as sd  # noqa: E402


def canon_sym(seq: tuple[int, ...]) -> tuple[int, ...]:
    """Canonical representative under alphabet relabeling (first-appearance order)."""
    mp: dict[int, int] = {}
    out: list[int] = []
    nxt = 0
    for x in seq:
        if x not in mp:
            mp[x] = nxt
            nxt += 1
        out.append(mp[x])
    return tuple(out)


def is_primitive(s: tuple[int, ...]) -> bool:
    n = len(s)
    return all(s[d:] + s[:d] != s for d in range(1, n))


def agg_costs(costs: list[sd.DecCost]) -> dict:
    if not costs:
        return {"count": 0}
    fields = [
        "huff_reads", "mtf_moves", "mtf_syms_mat", "mtf_max_runs",
        "bwt_reads", "dep_row_visits", "elim_steps", "self_close",
        "bot_wins", "top_wins", "equal", "zorich_batches",
        "words_built", "word_bytes_built", "surviving_word_bytes",
        "edges_wired", "bytes_written_indiv", "word_copies",
        "word_bytes_copied", "settle_bytes", "m_retained", "strips",
        "lit_rows", "non_lit_rows",
    ]
    out: dict = {"count": len(costs)}
    for f in fields:
        vals = [getattr(c, f) for c in costs]
        out[f] = {"sum": sum(vals), "min": min(vals), "max": max(vals)}
    dead_vals = [c.dead_tape_bytes for c in costs]
    out["dead_tape_bytes"] = {"sum": sum(dead_vals), "min": min(dead_vals), "max": max(dead_vals)}
    return out


def verify_against_lean_cost(samples: list[tuple[str, tuple[int, ...], int, int]]) -> dict:
    """Check SmallDec's `run_mibz2_ofcol` directly against LeanBwt.Cost via `lake env lean`."""
    lean_dir = HERE.parents[2] / "research" / "lean-bwt"
    lines = [
        "import LeanBwt.Cost",
        "open LeanBwt",
        "",
        "private theorem perm_of_mergeSort_eq {l₁ l₂ : List ℕ}",
        "    (h : l₁.mergeSort (· ≤ ·) = l₂.mergeSort (· ≤ ·)) : l₁.Perm l₂ :=",
        "  (List.mergeSort_perm l₁ (· ≤ ·)).symm.trans (h ▸ List.mergeSort_perm l₂ (· ≤ ·))",
        "",
        "private def mkIET (top bot : List ℕ) (ws : List (ℕ × ℕ)) (wds : List (ℕ × List ℕ)) : WordIET ℕ ℕ :=",
        "  { top := top, bot := bot, width := fun i => (ws.lookup i).getD 0, word := fun i => (wds.lookup i).getD [] }",
        "",
        "private def checkWF (S : WordIET ℕ ℕ) : Option (PLift S.WellFormed) :=",
        "  if h1 : S.top.Nodup then",
        "    if h2 : S.bot.Nodup then",
        "      if h3 : S.top.mergeSort (· ≤ ·) = S.bot.mergeSort (· ≤ ·) then",
        "        if h4 : ∀ a ∈ S.top, 0 < S.width a then",
        "          some ⟨⟨h1, h2, perm_of_mergeSort_eq h3, h4⟩⟩",
        "        else none",
        "      else none",
        "    else none",
        "  else none",
        "",
        "private def runCase (tag : String) (S : WordIET ℕ ℕ) (target : ℕ) : IO Unit := do",
        "  match checkWF S with",
        "  | some ⟨hwf⟩ =>",
        "    let res := elimToWidth target S hwf",
        "    let c := res.2",
        "    let zb := zorichBatches c.kinds",
        '    IO.println s!"{tag}|{c.steps}|{c.selfClose}|{c.botWins}|{c.topWins}|{c.equal}|{zb}|{res.1.totalWidth}|{c.removedPerStep}"',
        "  | none => throw (IO.userError s!\"wf failed for {tag}\")",
        "",
        "def main : IO Unit := do",
    ]
    expected = []
    for name, L, op, target in samples:
        res_ref = sd.decode_spec(L, op)
        res_of, c = sd.run_mibz2_ofcol(L, op, target=target)
        assert res_of == res_ref, f"{name}: decode mismatch"
        top, bot, width, word = sd.build_ofcolumn_iet(L)
        ws = ", ".join(f"({k}, {v})" for k, v in sorted(width.items()))
        wds = ", ".join(f"({k}, [{', '.join(str(b) for b in v)}])" for k, v in sorted(word.items()))
        lines.append(f'  runCase "{name}" (mkIET {top} {bot} [{ws}] [{wds}]) {target}')
        expected.append((
            name, c.elim_steps, c.self_close, c.bot_wins, c.top_wins, c.equal,
            c.zorich_batches, c.m_retained, c.removed_per_step,
        ))
    lines.append("")
    lines.append("#eval main")
    code = "\n".join(lines) + "\n"
    try:
        proc = subprocess.run(
            ["lake", "env", "lean", "--stdin"],
            cwd=lean_dir,
            input=code,
            text=True,
            capture_output=True,
            timeout=120,
        )
    except FileNotFoundError:
        return {"status": "SKIPPED_NO_LAKE", "checked": 0}
    if proc.returncode != 0:
        return {"status": "ERROR", "stderr": proc.stderr[:800], "checked": 0}
    got_lines = [ln.strip() for ln in proc.stdout.splitlines() if "|" in ln]
    mismatches = []
    for exp, gl in zip(expected, got_lines):
        name, steps, sc, bw, tw, eq, zb, m, rem = exp
        parts = gl.split("|")
        exp_rem = "[" + ", ".join(str(x) for x in rem) + "]"
        got = (parts[0], int(parts[1]), int(parts[2]), int(parts[3]), int(parts[4]), int(parts[5]), int(parts[6]), int(parts[7]), parts[8])
        if got != (name, steps, sc, bw, tw, eq, zb, m, exp_rem):
            mismatches.append({"expected": exp, "got": got})
    return {
        "status": "OK" if not mismatches and len(got_lines) == len(expected) else "MISMATCH",
        "checked": len(got_lines),
        "mismatches": mismatches,
    }


def main() -> None:
    results_dir = HERE / "results"
    results_dir.mkdir(parents=True, exist_ok=True)

    summary: dict = {"valid_bwt": {}, "arbitrary_columns": {}, "lean_cost_check": {}}

    # 1. Valid BWT blocks: q=2, n=1..8
    for q, max_n, sym_reduce_n in [(2, 8, None), (3, 8, 8)]:
        for n in range(1, max_n + 1):
            key = f"q{q}_n{n}"
            seen_orbits: set[tuple[int, ...]] = set()
            ofcol_costs: list[sd.DecCost] = []
            open1_costs: list[sd.DecCost] = []
            n_total = q ** n
            n_prim = 0
            n_per = 0
            n_single_cyc = 0
            n_multi_cyc = 0
            for text in itertools.product(range(q), repeat=n):
                if sym_reduce_n is not None and n >= sym_reduce_n:
                    ct = canon_sym(text)
                    if ct in seen_orbits:
                        continue
                    seen_orbits.add(ct)
                L, op = sd.bwt_encode(text)
                ref = sd.decode_spec(L, op)
                r_of, c_of = sd.run_mibz2_ofcol(L, op, target=1)
                r_op, c_op = sd.run_mibz2_open(L, op, limit=1)
                assert r_of == ref and r_op == ref, f"Mismatch {key} {text}"
                ofcol_costs.append(c_of)
                open1_costs.append(c_op)
                if is_primitive(text):
                    n_prim += 1
                else:
                    n_per += 1
                if sd.is_single_cycle(sd.psi_map(L)):
                    n_single_cyc += 1
                else:
                    n_multi_cyc += 1
            summary["valid_bwt"][key] = {
                "q": q,
                "n": n,
                "total_strings": n_total,
                "enumerated": len(ofcol_costs),
                "sym_reduced": bool(sym_reduce_n is not None and n >= sym_reduce_n),
                "primitive": n_prim,
                "periodic": n_per,
                "single_cycle_psi": n_single_cyc,
                "multi_cycle_psi": n_multi_cyc,
                "mibz2_ofcol_t1": agg_costs(ofcol_costs),
                "mibz2_open_lim1": agg_costs(open1_costs),
            }
            print(
                f"valid {key}: enum={len(ofcol_costs):>4d}/{n_total:<4d} "
                f"prim={n_prim:>4d} per={n_per:>3d} | "
                f"open1 sum_m={summary['valid_bwt'][key]['mibz2_open_lim1']['m_retained']['sum']:>6d} "
                f"sum_dep={summary['valid_bwt'][key]['mibz2_open_lim1']['dep_row_visits']['sum']:>6d} "
                f"sum_puts={summary['valid_bwt'][key]['mibz2_open_lim1']['words_built']['sum']:>5d} "
                f"dead_B={summary['valid_bwt'][key]['mibz2_open_lim1']['dead_tape_bytes']['sum']:>5d}"
            )

    # 2. Arbitrary / malformed columns L in Sigma^n with all orig_ptr in [0, n)
    for q, max_n in [(2, 6), (3, 5)]:
        for n in range(1, max_n + 1):
            key = f"q{q}_n{n}"
            open1_costs = []
            n_multi = 0
            n_err = 0
            n_pairs = 0
            for L in itertools.product(range(q), repeat=n):
                sc = sd.is_single_cycle(sd.psi_map(L))
                for op in range(n):
                    ref = sd.decode_spec(L, op)
                    r_op, c_op = sd.run_mibz2_open(L, op, limit=1)
                    assert r_op == ref, f"Mismatch arb {key} L={L} op={op}: {r_op} != {ref}"
                    open1_costs.append(c_op)
                    n_pairs += 1
                    if not sc:
                        n_multi += 1
                    if ref[0] != "OK":
                        n_err += 1
            summary["arbitrary_columns"][key] = {
                "q": q,
                "n": n,
                "columns": q ** n,
                "pairs": n_pairs,
                "multi_cycle_pairs": n_multi,
                "rle1_error_pairs": n_err,
                "mibz2_open_lim1": agg_costs(open1_costs),
            }
            print(
                f"arb   {key}: cols={q**n:>3d} pairs={n_pairs:>4d} "
                f"multi={n_multi:>4d} rle1_err={n_err:>3d}"
            )

    # 3. Direct cross-check against LeanBwt.Cost (all 4 StepKinds exercised)
    lean_samples = [
        ("q2_n8_p1", (0, 0, 1, 0, 1, 1, 0, 0), 0, 1),
        ("q2_n8_p2", (0, 0, 1, 1, 0, 0, 1, 0), 0, 1),
        ("q2_n8_per", (1, 1, 1, 1, 0, 0, 0, 0), 0, 2),
        ("q3_n7_bwt", sd.bwt_encode((0, 1, 2, 0, 2, 1, 0))[0], 0, 1),
        ("q3_n8_bwt", sd.bwt_encode((0, 0, 1, 2, 0, 1, 2, 1))[0], 0, 2),
        ("q2_n6_bwt", sd.bwt_encode((0, 0, 1, 0, 1, 1))[0], 0, 1),
    ]
    summary["lean_cost_check"] = verify_against_lean_cost(lean_samples)
    print("Lean Cost.lean cross-check:", summary["lean_cost_check"])

    out_path = results_dir / "small-world-baseline.json"
    out_path.write_text(json.dumps(summary, indent=2) + "\n")
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
