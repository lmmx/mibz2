"""Instance-a duplicate check for seed pick seed-sys-chase-huff-coschedule (covered by climb instance b).

The pick (next Open block's Huffman decode inside block i's 12-lane chase) is constructed, priced and checked by
instance b in synth/C/b-seed-sys-chase-huff-coschedule.md (pool-b b4 = C1 full-rate co-schedule, b10 = C2 drain-only
fill, b5 = C3 MTF partner) and its --2--check.md. This script invents and prices nothing. It re-runs b's deterministic
witness scripts for the numbers that bind the pick, unchanged except that every output goes to OUTDIR (default: a
fresh temporary directory), so b's committed out/*.json are never written, and asserts that each regenerated JSON
equals the committed one:

  cosched_counts.py   exact replay of the shipped anchor/lane schedule on the 16 captures; pairing (0.4 s)
  cosched_bound.py    b's window model, x1-b325, L3 61, run boundaries: C1's bound rows (about 6 min)
  drainchk_price.py   the checker's ledger for C2 and the model-free drain-filler cap (0.1 s)

It then recomputes, from the regenerated rows only, the arithmetic b states for the binding bound (C1 ceiling at the
28-uop register-forced spill floor, the infeasible spill-free row, the fused/sequential ratio the bar needs, the
corrected idle-issue-slot count, and the drain-filler cap) and prints DUPLICATE CHECK PASS or FAIL.

Usage: python3 chase_huff_dup_check.py [OUTDIR] [--skip-model]     (Python 3 + numpy, build-free)
"""
import contextlib
import io
import json
import sys
import tempfile
import time
from pathlib import Path

SCR = Path(__file__).resolve().parent

# x1 constants quoted by b (b-seed-sys-chase-huff-coschedule.md sections 0, 3, 5; INV1/huffman.md:106)
GHZ = 4.881
BATCHES_X1 = 2.80e6          # 11.1M batch lookups / 4 (INV1/huffman.md:106)
M_X1 = 26_567_581            # useful hops x1
CHASE_X1 = 29.2              # corrected chase price, map/prices.md:120-124
UOPS_PER_USEFUL_HOP = 8.14   # b's window model (section 0)
STALE_IDLE_SLOTS_X1 = 597e6  # the seed's figure at the stale 42.644 chase price
BAR = 10.58
FLOORS_C1 = 0.75 + 0.2 + 0.4  # SymBuf L3 re-read floor, pairing loss, unpaired worker ends (b section 5 C1)


def rerun(script, replace_from, replace_to, outdir):
    """Execute b's script source with one output path rewritten; return (seconds, captured stdout)."""
    src = (SCR / script).read_text()
    assert src.count(replace_from) == 1, (script, replace_from)
    src = src.replace(replace_from, replace_to)
    g = {"__file__": str(SCR / script), "__name__": "__main__", "OUTDIR": outdir}
    buf = io.StringIO()
    t = time.time()
    old_argv = sys.argv
    sys.argv = [str(SCR / script)]
    try:
        with contextlib.redirect_stdout(buf):
            exec(compile(src, str(SCR / script), "exec"), g)
    finally:
        sys.argv = old_argv
    (outdir / f"{script[:-3]}.stdout.txt").write_text(buf.getvalue())
    return time.time() - t


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    skip_model = "--skip-model" in sys.argv
    out = Path(args[0]) if args else Path(tempfile.mkdtemp(prefix="chase_huff_dup_"))
    out.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(SCR))
    jobs = [("cosched_counts.py", 'HERE / "out/cosched_counts.json"', 'OUTDIR / "cosched_counts.json"'),
            ("drainchk_price.py", '(O / "drainchk_price.json")', '(OUTDIR / "drainchk_price.json")')]
    if not skip_model:
        jobs.append(("cosched_bound.py", 'HERE / "out/cosched_bound.json"', 'OUTDIR / "cosched_bound.json"'))
    same, secs = {}, {}
    for script, a, b in jobs:
        secs[script] = rerun(script, a, b, out)
        name = script.replace(".py", ".json")
        same[name] = json.loads((SCR / "out" / name).read_text()) == json.loads((out / name).read_text())
    print(f"outdir {out} | " + ", ".join(f"{k} {v:.1f} s" for k, v in secs.items()))
    print(f"regenerated JSON equals committed: {same}")

    # --- counts (exact replay) ---
    cc = json.loads((out / "cosched_counts.json").read_text())
    pooled = {}
    for tag in ("x1", "dev"):
        sel = [r for r in cc["chase"] if r["block"].startswith(tag)]
        mm = sum(r["m"] for r in sel)
        pooled[tag] = dict(exec_over_m=sum(r["exec_over_m"] * r["m"] for r in sel) / mm,
                           drain_share=sum(r["drain_quanta"] for r in sel) / sum(r["quanta"] for r in sel))
    pr = cc["pairing"]["corrected_29.2"]
    print(f"[counts] exec/m x1 {pooled['x1']['exec_over_m']:.3f} dev {pooled['dev']['exec_over_m']:.3f}; "
          f"drain share of quanta x1 {pooled['x1']['drain_share']:.4f} dev {pooled['dev']['drain_share']:.4f}; "
          f"pairing perfect {pr['perfect_pairing']:.2f} adjacent-Open {pr['adjacent_open']:.2f} "
          f"random {pr['random_pairs']:.2f}; Open followed by tiny {cc['pairing']['stream_open_followed_by_tiny']:.3f}")

    # --- corrected idle issue slots (the seed's premise) ---
    cyc_per_useful = 1.10 * GHZ / 1.0  # 1.10 ns a useful hop at 4.881 GHz
    idle = 4 * 5.36 - UOPS_PER_USEFUL_HOP
    print(f"[slots] corrected chase {cyc_per_useful:.2f} cycles a useful hop; idle issue slots "
          f"4 x 5.36 - {UOPS_PER_USEFUL_HOP} = {idle:.2f} a useful hop = {idle * M_X1 / 1e6:.0f}M x1 "
          f"(seed's stale figure {STALE_IDLE_SLOTS_X1 / 1e6:.0f}M)")

    ok = all(same.values())
    # --- C1 bound arithmetic from the regenerated (or committed) window-model rows ---
    rows = json.loads(((out if not skip_model else SCR / "out") / "cosched_bound.json").read_text())
    by = {(r["spill_per_switch"], r["group"]): r for r in rows}
    s0, s24, s48 = (by[(k, 1)]["saving_per_batch"] for k in (0, 24, 48))
    s28 = s24 - (28 - 24) / (48 - 24) * (s24 - s48)
    ms = lambda cyc: BATCHES_X1 * cyc / (GHZ * 1e9) * 1e3  # noqa: E731
    seq = by[(0, 1)]["chase_alone"] + by[(0, 1)]["huff_alone"]
    need_cyc = (BAR + FLOORS_C1) * 1e-3 * GHZ * 1e9 / BATCHES_X1
    need_ratio = 1 - need_cyc * by[(0, 1)]["batches"] / seq
    best_feasible_ratio = by[(24, 1)]["fused"] / seq
    spill_free_ratio = by[(0, 1)]["fused"] / seq
    c1_ceiling = ms(s28) - FLOORS_C1
    c1_spill_free = ms(s0) - FLOORS_C1
    print(f"[C1] saving a batch spill 0/24/48: {s0:.2f}/{s24:.2f}/{s48:.2f} cycles; at the 28-uop floor {s28:.2f} "
          f"-> {ms(s28):.2f} ms x1 gross, ceiling {c1_ceiling:.2f} after floors {FLOORS_C1:.2f}; "
          f"spill-free (infeasible: 15 GPRs held by the chase) {c1_spill_free:.2f}")
    print(f"[C1] fused/sequential needed for the bar <= {need_ratio:.3f}; model best feasible (spill 24) "
          f"{best_feasible_ratio:.3f}, spill-free {spill_free_ratio:.3f}")
    ok = ok and c1_ceiling < BAR and c1_spill_free < BAR and spill_free_ratio > need_ratio
    ok = ok and abs(c1_ceiling - 7.8) < 0.05 and abs(need_ratio - 0.780) < 0.002

    # --- C2 / any drain filler (model-free cap, checker) ---
    dp = json.loads((out / "drainchk_price.json").read_text())
    cap = pooled["x1"]["drain_share"] * CHASE_X1
    print(f"[C2] drain-filler cap {pooled['x1']['drain_share']:.4f} x {CHASE_X1} = {cap:.3f} ms x1 "
          f"(checker {dp['T_drain_generous']['ms']}; after floors {dp['ceiling_any_filler_bound']['ms']}; "
          f"critical path {dp['T_drain_critical_path']['ms']}); body ceiling {dp['ceiling']['ms']}, "
          f"realistic {dp['realistic']['ms']} (best {dp['realistic_best']['ms']}, worst {dp['realistic_worst']['ms']}); "
          f"held out cap {dp['heldout_T_drain_generous']['ms']} vs bar {dp['heldout_bar']['ms']}")
    ok = ok and abs(cap - dp["T_drain_generous"]["ms"]) < 0.01 and dp["ceiling_any_filler_bound"]["ms"] < BAR
    ok = ok and dp["heldout_T_drain_generous"]["ms"] < dp["heldout_bar"]["ms"]
    print("DUPLICATE CHECK", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
