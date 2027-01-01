"""Alternating pairs of fresh processes, every sample kept.

paired.py OUT.jsonl THREADS ROUNDS BASE=PATH CAND=PATH FILE...
paired.py --report OUT.jsonl..."""
import collections, json, math, os, statistics as st, subprocess, sys


def run(argv):
    out, threads, rounds, arms, files = argv[0], argv[1], int(argv[2]), [a.split("=") for a in argv[3:5]], argv[5:]
    with open(out, "w") as f:
        for path in files:
            for i in range(-1, rounds):
                for name, ab in arms if i % 2 else arms[::-1]:
                    line = subprocess.check_output([ab, "child", "mibz2", threads, path], text=True).strip().splitlines()[-1]
                    if i >= 0:
                        r = json.loads(line)
                        keep = {k: r[k] for k in ("wall", "cpu", "rss_kb", "out", "hash", "err", "last_byte_s")}
                        f.write(json.dumps(dict(keep, arm=name, file=os.path.basename(path), threads=int(threads), round=i)) + "\n")


def report(paths):
    for p in paths:
        g = collections.defaultdict(dict)
        for l in open(p):
            r = json.loads(l)
            g[r["file"], r["threads"]].setdefault(r["arm"], []).append(r)
        print(os.path.basename(p))
        for (f, t), a in g.items():
            (b, B), (c, C) = a.items() if list(a)[0].startswith("stock") else list(a.items())[::-1]
            assert len({r["hash"] for r in B + C}) == 1 and not any(r["err"] for r in B + C)
            l = [math.log(y["wall"] / x["wall"]) for x, y in zip(B, C)]
            m, h = st.fmean(l), 2.13 * st.stdev(l) / len(l) ** 0.5
            med = lambda R, k: st.median(r[k] for r in R)
            print("  %-12s %dT  %.3f [%.3f, %.3f]  wall %.1f to %.1f ms  cpu x%.3f  rss %.1f to %.1f MiB" % (
                f[:-4], t, math.exp(m), math.exp(m - h), math.exp(m + h), 1e3 * med(B, "wall"), 1e3 * med(C, "wall"),
                med(C, "cpu") / med(B, "cpu"), med(B, "rss_kb") / 1024, med(C, "rss_kb") / 1024))


report(sys.argv[2:]) if sys.argv[1] == "--report" else run(sys.argv[1:])
