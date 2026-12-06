"""Apply registration.md's frozen decision rule to a bench-derived-wavefront bundle.

Usage: python3 score5.py DIR [PREFIX]
Reads DIR/{baseline,native}_run{1,2}_repeats.tsv (columns: suite, regime, repeat, arm, disc, tbl,
prop, pad, C, E, C+E; ms summed over the 116 held-out blocks). PREFIX (default empty) is prepended
to the file names, so local runs (`local_`) can be scored descriptively. Prints one line per cell
and run, then the cell used, then the verdict line.
"""
import csv
import statistics as st
import sys
from pathlib import Path

CTRL, V4D, W5 = "ctrl_open_fwd_4lane", "v4d_endpoint_direct7", "w5_wavefront_rle_u8"
PHASES = ("disc", "tbl", "prop", "E")


def load(path):
    d = {}
    for r in csv.reader(open(path), delimiter="\t"):
        if r[0] == "suite":
            continue
        reg, rep, arm = r[1], int(r[2]), r[3]
        d.setdefault(reg, {}).setdefault(arm, {})[rep] = {
            "disc": float(r[4]), "tbl": float(r[5]), "prop": float(r[6]),
            "C": float(r[8]), "E": float(r[9]), "CE": float(r[10]),
        }
    return d


def cell(d, reg):
    arms = d[reg]
    reps = sorted(arms[CTRL])
    ce = {a: [arms[a][i]["CE"] for i in reps] for a in (CTRL, V4D, W5)}
    spread = max(ce[CTRL]) / min(ce[CTRL])
    m = {a: st.median(v) for a, v in ce.items()}
    paired = sum(w < v for w, v in zip(ce[W5], ce[V4D]))
    ph = {a: {p: st.median(arms[a][i][p] for i in reps) for p in PHASES} for a in (CTRL, V4D, W5)}
    return {
        "valid": spread <= 1.25, "spread": spread, "m": m, "paired": paired, "n": len(reps),
        "a": m[W5] < m[V4D] and paired >= 5, "b": m[W5] <= m[CTRL], "ph": ph,
    }


def main():
    base = Path(sys.argv[1])
    pre = sys.argv[2] if len(sys.argv) > 2 else ""
    used = []
    for b in ("baseline", "native"):
        runs = {}
        for run in (1, 2):
            p = base / f"{pre}{b}_run{run}_repeats.tsv"
            if p.exists():
                runs[run] = load(p)
        for reg in ("WARM", "EVICT64"):
            chosen = None
            for run, d in sorted(runs.items()):
                if reg not in d:
                    continue
                c = cell(d, reg)
                m, ph = c["m"], c["ph"]
                print(
                    f"run{run} {b} {reg}: ctrl4 spread {c['spread']:.4f} {'VALID' if c['valid'] else 'VOID'}"
                    f" | C+E med ctrl4 {m[CTRL]:.2f} v4d {m[V4D]:.2f} w5 {m[W5]:.2f}"
                    f" | w5/v4d {m[W5] / m[V4D]:.4f} paired w5<v4d {c['paired']}/{c['n']}"
                    f" | w5/ctrl4 {m[W5] / m[CTRL]:.4f} v4d/ctrl4 {m[V4D] / m[CTRL]:.4f}"
                    f" | w5 disc {ph[W5]['disc']:.2f} tbl {ph[W5]['tbl']:.2f} prop {ph[W5]['prop']:.2f}"
                    f" E {ph[W5]['E']:.2f} (v4d E {ph[V4D]['E']:.2f}, ctrl4 E {ph[CTRL]['E']:.2f})"
                )
                if chosen is None and c["valid"]:
                    chosen = (run, c)
            if chosen is None:
                print(f"cell {b} {reg}: VOID")
            else:
                run, c = chosen
                print(f"cell {b} {reg}: run{run} a={'yes' if c['a'] else 'no'} b={'yes' if c['b'] else 'no'}")
                used.append(c)
    if len(used) < 2:
        verdict = f"UNDECIDED ({len(used)} valid cells)"
    elif all(c["a"] for c in used):
        verdict = "PASS" if all(c["b"] for c in used) else "RECORD"
    else:
        verdict = "STOP"
    lo = min((c["m"][W5] / c["m"][V4D] for c in used), default=float("nan"))
    hi = max((c["m"][W5] / c["m"][V4D] for c in used), default=float("nan"))
    lo4 = min((c["m"][W5] / c["m"][CTRL] for c in used), default=float("nan"))
    hi4 = max((c["m"][W5] / c["m"][CTRL] for c in used), default=float("nan"))
    print(
        f"OUTCOME {verdict}: valid cells {len(used)}/4; w5/v4d {lo:.3f}-{hi:.3f};"
        f" w5/ctrl_open_fwd_4lane {lo4:.3f}-{hi4:.3f}"
    )


main()
