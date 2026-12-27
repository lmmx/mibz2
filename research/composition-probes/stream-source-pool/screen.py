#!/usr/bin/env python3
"""Paired screen: screen.py EXE OUT.tsv ROUNDS THREADS NAME=FILE... (arms rotated each round)."""
import math, subprocess, sys
exe, out, rounds, threads = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
arms = ["serial", "pool", "mem"]
T95 = {8: 2.365, 10: 2.262, 12: 2.201, 15: 2.145, 16: 2.131, 20: 2.093}
def run(arm, f):
    p = subprocess.run([exe, arm, f, threads], capture_output=True, text=True, check=True).stdout.split("\t")
    return float(p[2]), float(p[3]), int(p[4]), int(p[5])
with open(out, "a") as o:
    for spec in sys.argv[5:]:
        name, f = spec.split("=", 1)
        rows = {a: [] for a in arms}
        for a in arms: run(a, f)
        for i in range(rounds):
            for a in arms[i % 3:] + arms[:i % 3]:
                r = run(a, f); rows[a].append(r)
                print(name, threads, i, a, *r, sep="\t", file=o)
        assert len({r[3] for a in arms for r in rows[a]}) == 1
        for num, den in (("pool", "serial"), ("pool", "mem")):
            s = []
            for m in (0, 1, 2):
                d = [math.log(max(x[m], .005) / max(y[m], .005)) for x, y in zip(rows[num], rows[den])]
                mu = sum(d) / len(d); sd = math.sqrt(sum((v - mu) ** 2 for v in d) / (len(d) - 1))
                h = T95[len(d)] * sd / math.sqrt(len(d))
                s.append(f"{math.exp(mu):.3f} [{math.exp(mu-h):.3f}, {math.exp(mu+h):.3f}]")
            med = lambda a: sorted(r[0] for r in rows[a])[rounds // 2] * 1e3
            print(f"{name:9} T={threads} {num}/{den:6} wall {s[0]}  cpu {s[1]}  rss {s[2]}  ({med(num):.1f} vs {med(den):.1f} ms)", flush=True)
