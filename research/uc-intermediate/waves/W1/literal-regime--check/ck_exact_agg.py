"""Aggregate ck_exact.py output. Usage: python3 ck_exact_agg.py FILE [FILE ...]"""
import collections
import json
import sys

for f in sys.argv[1:]:
    rows = [json.loads(l) for l in open(f) if l.strip()]
    nb = len(rows)
    agree = sum(all(r["agree"] for r in x["res"]) for x in rows)
    eqT = sum(bool(x["res"][0].get("eqT")) for x in rows)
    kinds = collections.Counter((r["probe"], str(r["plain"]), str(r["comp"])) for x in rows for r in x["res"])
    eq = sum(1 for x in rows for r in x["res"] if r.get("equal"))
    np_ = sum(len(x["res"]) for x in rows)
    Jun = sum(x["res"][0]["J"] for x in rows)
    print(f"{f}: blocks {nb}; all probes agree on {agree}/{nb}; unprobed composed output == T on {eqT}/{nb}; "
          f"probe runs {np_}; accepted-both with equal bytes {eq}; unprobed J {Jun:,}; max codes "
          f"{max(x['res'][0]['codes'] for x in rows)}")
    for k, v in sorted(kinds.items()):
        print(f"    {k[0]:9s} plain={k[1]:9s} composed={k[2]:9s} x{v}")
