"""Compare re-run census JSON against the checkpoint's recorded JSON (per-block and summary)."""
import json, sys
a = json.load(open(sys.argv[1])); b = json.load(open(sys.argv[2]))
ra = {x["ord"]: x for x in a["records"]}; rb = {x["ord"]: x for x in b["records"]}
common = sorted(set(ra) & set(rb)); diffs = 0
for o in common:
    for k, v in ra[o].items():
        if k == "elim":
            for order, d in v.items():
                for kk, vv in d.items():
                    if rb[o].get("elim", {}).get(order, {}).get(kk) != vv:
                        diffs += 1; print("DIFF", o, order, kk, vv, rb[o].get("elim", {}).get(order, {}).get(kk))
        elif rb[o].get(k) != v:
            diffs += 1; print("DIFF", o, k, v, rb[o].get(k))
print("blocks compared", common, "field diffs", diffs)
for k in a:
    if k in ("records", "elapsed_s"): continue
    if a[k] != b.get(k): print("SUMMARY DIFF", k, a[k], b.get(k))
