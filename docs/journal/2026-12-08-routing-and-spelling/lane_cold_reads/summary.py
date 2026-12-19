"""Pool the per-block census rows (lane_cold_read_census.py) by corpus. Figures are per run (r)
unless marked per step; sums are over blocks, so each ratio is a pooled one."""
import collections, glob, json, os, sys

here = os.path.dirname(os.path.abspath(__file__))
for corpus in ("wikidata", "prose"):
    rows = [json.loads(open(f).read()) for f in sorted(glob.glob(os.path.join(here, f"{corpus}_*.jsonl")))]
    R = sum(d["r"] for d in rows)
    print(f"## {corpus}: {len(rows)} blocks, r = {R:,}; sweep steps equal the record's on every block: "
          f"{all(d['policies'][0]['steps'] == d['policies'][0]['record_steps'] for d in rows)}; "
          f"steps - paid = r2 - 1 on every block and policy: {all(p['floor_ok'] for d in rows for p in d['policies'])}")
    print()
    print("| policy | steps/r | busy | segment changes/step | segment changes/r | wake tests/r | priced (wake tests) | "
          "cold/step k=1 | k=4 | k=16 | non-compulsory cold/r k=1 | k=4 | k=16 | of which foreign k=16 | at segment changes k=16 | core-window cold/r k=16 |")
    print("|---|" + "---:|" * 15)
    for i, name in enumerate(p["policy"] for p in rows[0]["policies"]):
        P = [(d["policies"][i], d["r"]) for d in rows]
        S = sum(p["steps"] for p, _ in P)
        T = sum(p["ticks"] for p, _ in P)
        L = 1 if name in ("sweep", "ff1") else int(name[1:])
        tot = lambda key: sum(p[key] * r for p, r in P)
        kk = lambda k, key: sum(p[f"k{k}"][key] for p, _ in P)
        kr = lambda k, key: sum(p[f"k{k}"][key] * r for p, r in P)
        cold = {k: kk(k, "first") + kk(k, "own") + kk(k, "foreign") for k in (1, 4, 16)}
        nonc = {k: kk(k, "own") + kk(k, "foreign") for k in (1, 4, 16)}
        wake = tot("wake_tests_per_run") / R if name != "sweep" else 0
        price = tot("priced_wake_instr_per_run") / R if name != "sweep" else tot("priced_instr_per_run") / R
        print(f"| {name} | {S/R:.3f} | {S/(L*T):.3f} | {tot('segment_changes_per_run')/S:.3f} | {tot('segment_changes_per_run')/R:.3f} | "
              f"{wake:.2f} | {price:.0f} | {cold[1]/S:.2f} | {cold[4]/S:.2f} | {cold[16]/S:.2f} | "
              f"{nonc[1]/R:.2f} | {nonc[4]/R:.2f} | {nonc[16]/R:.2f} | {kk(16, 'foreign')/R:.2f} | "
              f"{kr(16, 'cold_at_segment_change_per_run')/R:.2f} | {kr(16, 'core_noncompulsory_per_run')/R:.2f} |")
    print()
