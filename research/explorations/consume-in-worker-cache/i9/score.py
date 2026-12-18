#!/usr/bin/env python3
"""score.py SUMMARY.tsv: the frozen i9 rule (i9/README.md). Per consumer: KEEP if cb/baseline
< 0.915 on Wikidata x4 at 10 threads in both builds and no cell (either corpus, any thread
count, either build) is a regression beyond 1.085; else KILL for that consumer."""
import csv
import sys

rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
out = []
for c in ("hash", "nl", "tok"):
    mine = [r for r in rows if r["consumer"] == c]
    at10 = [r for r in mine if r["corpus"] == "wikidata-x4" and r["w"] == "10"]
    builds = {r["build"]: float(r["cb/base"]) for r in at10}
    win = len(builds) == 2 and all(v < 0.915 for v in builds.values())
    regress = [f"{r['build']}/{r['corpus']}/{r['w']}T {r['cb/base']}" for r in mine if float(r["cb/base"]) > 1.085]
    verdict = "KEEP" if win and not regress else "KILL"
    out.append(f"{c}: {verdict} (wikidata-x4 10T cb/base {builds}; regressions {regress or 'none'})")
print("\n".join(out))
