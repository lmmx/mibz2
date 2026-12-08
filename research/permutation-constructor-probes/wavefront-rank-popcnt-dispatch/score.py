"""Score registration.md's R1/R2 from the five raw `benchwf` TSVs in DIR (data/vm/)."""
from __future__ import annotations

import csv
import json
import statistics
import sys
from pathlib import Path

BUILDS = ("A_base", "B_popcnt", "C_native", "D_bytecum", "E_bytecum_native")
REGIMES = ("WARM", "EVICT64")
CTRL = "ctrl_open_fwd_4lane"
V4D = "v4d_endpoint_direct7"
WF1 = "wf1_wavefront_fused"
REPEATS = 7


def cells(tsv: Path) -> dict:
    d: dict = {}
    with open(tsv) as fh:
        for row in csv.DictReader(fh, delimiter="\t"):
            d.setdefault(row["regime"], {}).setdefault(row["arm"], {})[int(row["repeat"])] = float(
                row["CE_ms"])
    return d


def main(res: Path) -> dict:
    data = {b: cells(res / f"heldout_{b}.tsv") for b in BUILDS}
    out: dict = {"registration": "7b9619475d", "regimes": {}}
    r2_all = True
    for reg in REGIMES:
        med, spread, series = {}, {}, {}
        for b in BUILDS:
            arms = data[b][reg]
            reps = sorted(arms[CTRL])
            assert len(reps) == REPEATS, (b, reg, len(reps))
            series[b] = {a: [arms[a][i] for i in reps] for a in (CTRL, V4D, WF1)}
            med[b] = {a: statistics.median(v) for a, v in series[b].items()}
            spread[b] = max(series[b][CTRL]) / min(series[b][CTRL])
        valid = all(s <= 1.25 for s in spread.values())
        wf = {b: med[b][WF1] for b in BUILDS}
        gap = wf["A_base"] - wf["C_native"]
        drift = abs(med["A_base"][CTRL] - med["C_native"][CTRL])
        has_gap = gap > 2 * drift
        recovered = (wf["A_base"] - wf["B_popcnt"]) / gap if gap else float("nan")
        r1 = ("POPCOUNT-ACCOUNTS" if recovered >= 0.5 else "POPCOUNT-DOES-NOT-ACCOUNT") if has_gap \
            else "NO-GAP-ON-THIS-MACHINE"
        paired_d = sum(x < y for x, y in zip(series["D_bytecum"][WF1], series["A_base"][WF1]))
        d_ratio = wf["D_bytecum"] / wf["A_base"]
        e_ratio = wf["E_bytecum_native"] / wf["C_native"]
        r2 = d_ratio <= 0.97 and paired_d >= 5 and e_ratio <= 1.02
        r2_all = r2_all and r2 and valid
        out["regimes"][reg] = {
            "valid": valid,
            "ctrl_spread": spread,
            "median_ms": med,
            "wf1_gap_A_minus_C": gap,
            "ctrl_drift_A_vs_C": drift,
            "popcnt_share_of_gap": recovered,
            "R1": r1,
            "D_over_A": d_ratio,
            "D_paired_lower": paired_d,
            "E_over_C": e_ratio,
            "R2_pass": r2,
            "wf1_over_v4d": {b: med[b][WF1] / med[b][V4D] for b in BUILDS},
            "wf1_over_ctrl": {b: med[b][WF1] / med[b][CTRL] for b in BUILDS},
        }
    out["R2"] = "PASS" if r2_all else "STOP"
    return out


if __name__ == "__main__":
    res = Path(sys.argv[1])
    o = main(res)
    print(json.dumps(o, indent=1, sort_keys=True))
    for reg, v in o["regimes"].items():
        print(f"{reg}: valid={v['valid']} wf1 A/B/C/D/E = "
              + " / ".join(f"{v['median_ms'][b][WF1]:.1f}" for b in BUILDS)
              + f"; gap {v['wf1_gap_A_minus_C']:.1f} ms (ctrl drift {v['ctrl_drift_A_vs_C']:.1f});"
              f" popcnt share {v['popcnt_share_of_gap']:.2f} -> {v['R1']};"
              f" D/A {v['D_over_A']:.3f} ({v['D_paired_lower']}/7), E/C {v['E_over_C']:.3f}")
    print("R2:", o["R2"])
