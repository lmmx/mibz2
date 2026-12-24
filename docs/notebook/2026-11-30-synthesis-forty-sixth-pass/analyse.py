"""Pinned crossover cliff across three releases' §5a bundles (synthesis pass 46).

Usage: python3 -I analyse.py DIR [DIR ...]  (each DIR an extracted crossover run: runs.jsonl,
commit.txt). Per bundle: the default arm's (`mibz2`) median wall and peak RSS by thread count,
the 7T/6T and 5T/4T medians, and the in-bundle paired `mibz2-workers-w` / `mibz2` ratio
(Plan::Workers(T), untrimmed: eager below LAZY_FROM_THREADS = 8) with a bootstrap 95% CI.
"""

import json, random, statistics as st, sys
from pathlib import Path


def boot(xs, n=4000, seed=1):
    r = random.Random(seed)
    m = [st.median(r.choices(xs, k=len(xs))) for _ in range(n)]
    m.sort()
    return m[int(0.025 * n)], m[int(0.975 * n)]


for d in map(Path, sys.argv[1:]):
    rows = [json.loads(l) for l in open(d / "runs.jsonl")]
    rows = [r for r in rows if r.get("termination") == "success" and r["corpus"] == "wikidata"]
    print(f"== {d.name} {open(d / 'commit.txt').read().strip()[:8]}")
    by = {}
    for r in rows:
        by.setdefault((r["threads"], r["arm"]), {})[r["round"]] = r
    med = {}
    for t in sorted({k[0] for k in by}):
        base = by.get((t, "mibz2"), {})
        if not base:
            continue
        w = st.median(r["wall"] for r in base.values())
        rss = st.median(r["rss_kb"] for r in base.values()) / 1024
        nw = sum(1 for x in base[next(iter(base))]["observed_threads"].split() if x[6:].isdigit())
        med[t] = (w, rss)
        ww = by.get((t, "mibz2-workers-w"), {})
        pr = [ww[k]["wall"] / base[k]["wall"] for k in base if k in ww]
        prr = [ww[k]["rss_kb"] / base[k]["rss_kb"] for k in base if k in ww]
        lo, hi = boot(pr)
        print(
            f"{t:>3}T workers {nw:>2}  wall {w:.4f}  rss {rss:6.1f} MB  "
            f"workers-w/mibz2 wall {st.median(pr):.3f} [{lo:.3f}, {hi:.3f}] rss {st.median(prr):.2f}"
        )
    for a, b in ((7, 6), (5, 4)):
        if a in med and b in med:
            print(f"  {a}T/{b}T: wall {med[a][0] / med[b][0]:.3f}  rss {med[a][1] / med[b][1]:.2f}")
