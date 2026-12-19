#!/usr/bin/env python3
"""Score bench-v6-in-context-i9's stage counters (diagnosis, never acceptance).

Each arm's counters sit in RUN/stage/<arm>/ in the layout #3718's scorer reads
(research/explorations/stage-counters-i9/score.py), which scores them unchanged except for
two things: the two induction sub-stages this recipe adds (elim_construct, elimination) join
its stage order, and Top-Down Level 1 uses the single-active-thread slot count of its own
readback (readback/rescore_smt.py, #3718). Writes each arm's report beside its counters and
prints one comparison: per build and stage, median cycles, instructions, IPC and Level 1 for
every arm, and each arm's cycle change against base.

    python3 stage_score.py RUN_DIR > stages.md
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SC = HERE.parents[1] / "stage-counters-i9"
sys.path.insert(0, str(SC))
sys.path.insert(0, str(SC / "readback"))
import score  # noqa: E402

STAGES = ["elimination", "elim_construct"]


def corrected_l1(td_mode, evs):
    if td_mode != "sysfs_skl":
        return FROZEN_L1(td_mode, evs)
    res = {"retiring_pct": None, "bad_spec_pct": None, "fe_bound_pct": None, "be_bound_pct": None}
    sa = evs.get("td_l1a:topdown_total_slots", 0.0)
    sb = evs.get("td_l1b:topdown_total_slots", 0.0)
    if sa > 0 and sb > 0:
        ret = evs.get("td_l1a:topdown_slots_retired", 0.0) / (2.0 * sa)
        fe = evs.get("td_l1a:topdown_fetch_bubbles", 0.0) / (2.0 * sa)
        iss = evs.get("td_l1b:topdown_slots_issued", 0.0) / (2.0 * sb)
        rec = evs.get("td_l1b:topdown_recovery_bubbles", 0.0) / sb
        bs = iss - ret + rec
        res.update(retiring_pct=100 * ret, fe_bound_pct=100 * fe, bad_spec_pct=100 * bs,
                   be_bound_pct=100 * (1 - ret - fe - bs))
    return res


FROZEN_L1 = score.compute_topdown_l1
score.compute_topdown_l1 = corrected_l1
i = score.STAGE_ORDER.index("induction") + 1
score.STAGE_ORDER[i:i] = [s for s in STAGES if s not in score.STAGE_ORDER]


def fnum(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


def main(run: Path) -> None:
    arms = sorted(p.name for p in (run / "stage").iterdir() if p.is_dir())
    arms = ["base"] + [a for a in arms if a != "base"]
    rows: dict[tuple[str, str, str], dict[str, str]] = {}
    for arm in arms:
        md, tsv, _ = score.score_run(run / "stage" / arm)
        (run / "stage" / arm / "report.md").write_text(md)
        (run / "stage" / arm / "summary.tsv").write_text("\n".join(tsv) + "\n")
        head = tsv[0].split("\t")
        for line in tsv[1:]:
            r = dict(zip(head, line.split("\t")))
            if r.get("role_group") == "all":
                rows[(arm, r["build"], r["stage"])] = r
    builds = sorted({b for (_, b, _) in rows})
    print("# bench-v6-in-context-i9: stage counters at 1T (diagnosis)\n")
    for b in builds:
        print(f"## Build `{b}`\n")
        unit_name = "cycles (M)" if any(fnum(r.get("cycles_med")) for (_, bb, _), r in rows.items() if bb == b) else "wall (ms)"
        print("| stage | " + " | ".join(f"{a} {unit_name}" for a in arms) + " | "
              + " | ".join(f"{a} - base" for a in arms[1:]) + " | "
              + " | ".join(f"{a} insns (M) / IPC / Ret-BS-FE-BE %" for a in arms) + " |")
        print("|---|" + "---:|" * (2 * len(arms) - 1) + "---|" * len(arms))
        totals = {a: 0.0 for a in arms}
        for s in score.STAGE_ORDER:
            cells = [rows.get((a, b, s), {}) for a in arms]
            cyc = [fnum(c.get("cycles_med")) or fnum(c.get("wall_ms_med")) for c in cells]
            if all(v is None for v in cyc):
                continue
            for a, v in zip(arms, cyc):
                totals[a] += v or 0.0
            unit = 1e6 if fnum(cells[0].get("cycles_med")) else 1.0
            diff = [f"{((v or 0) - (cyc[0] or 0)) / unit:+.2f}" for v in cyc[1:]]
            desc = []
            for c in cells:
                ins = fnum(c.get("insns_med"))
                td = "-".join(f"{fnum(c.get(k)) or 0:.0f}" for k in ("retiring_pct", "bad_spec_pct", "fe_bound_pct", "be_bound_pct"))
                desc.append(f"{(ins or 0) / 1e6:.1f} / {c.get('ipc_med', '-')} / {td}")
            print(f"| `{s}` | " + " | ".join(f"{(v or 0) / unit:.2f}" for v in cyc)
                  + " | " + " | ".join(diff) + " | " + " | ".join(desc) + " |")
        u = 1e6 if totals["base"] > 1e5 else 1.0
        print("| **sum** | " + " | ".join(f"{totals[a] / u:.2f}" for a in arms) + " | "
              + " | ".join(f"{(totals[a] - totals['base']) / u:+.2f}" for a in arms[1:]) + " |" + " |" * len(arms) + "\n")
        attribution(arms, b, rows)


def stage_value(rows, arm, b, s):
    c = rows.get((arm, b, s), {})
    v = fnum(c.get("cycles_med"))
    return v if v is not None else fnum(c.get("wall_ms_med"))


KERNEL_CUT = {"default": 0.7303, "jcc32": 0.7113}  # i9 kernel bench, #3733


def attribution(arms, b, rows):
    """The README's explanation terms: E = base elimination, C = construction, O = all else."""
    stages = [s for s in score.STAGE_ORDER if stage_value(rows, "base", b, s) is not None]
    tot = {a: sum(stage_value(rows, a, b, s) or 0.0 for s in stages) for a in arms}
    E, T = stage_value(rows, "base", b, "elimination"), tot["base"]
    if not E or not T:
        return
    cut = KERNEL_CUT.get(b, 0.72)
    print(f"Attribution (`{b}`): E/T = {E / T:.2%}; kernel-bench projection of the whole-decode "
          f"change = (kernel cut {cut:.4f} - 1) x E/T = {(cut - 1) * E / T:+.2%}.\n")
    print("| arm | dE/E | dC/abs(dE) | dO/abs(dE) | largest other rise | dT/T | holds |")
    print("|---|--:|--:|--:|---|--:|---|")
    for a in arms[1:]:
        dE = (stage_value(rows, a, b, "elimination") or 0.0) - E
        dC = (stage_value(rows, a, b, "elim_construct") or 0.0) - (stage_value(rows, "base", b, "elim_construct") or 0.0)
        others = {s: (stage_value(rows, a, b, s) or 0.0) - (stage_value(rows, "base", b, s) or 0.0)
                  for s in stages if s not in STAGES}
        dO = sum(others.values())
        top = max(others, key=others.get)
        held = []
        if E / T < 0.04:
            held.append("(1) small share")
        if dE and dO / abs(dE) > 0.5:
            held.append("(2) overlap")
        if (E + dE) / E > 0.86:
            held.append("(3) context")
        if dE and dC / abs(dE) > 0.5:
            held.append("(4) port-added work")
        print(f"| {a} | {dE / E:+.2%} | {dC / abs(dE) if dE else float('nan'):+.2f} | "
              f"{dO / abs(dE) if dE else float('nan'):+.2f} | `{top}` {others[top] / (1e6 if T > 1e5 else 1):+.2f} | "
              f"{(tot[a] - T) / T:+.2%} | {', '.join(held) or 'none'} |")
    print()


if __name__ == "__main__":
    main(Path(sys.argv[1]))
