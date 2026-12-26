"""Scores PREDICTIONS.md and PREDICTIONS-2.md on bench-ten-worker-memory-traffic-i9, and prices a line from its A2 arm.

    python3 -I model/score_traffic.py DIR/counts.jsonl      # run-20261226T191212Z, sha256 0e7f4aaf...
"""
import collections, json, math, statistics as S, sys

T = {23: 2.069, 5: 2.571, 95: 1.985}
rows = [json.loads(l) for l in open(sys.argv[1])]
LINE, BLOCKS = 64, 932


def imc(r):
    out = {}
    for l in r["perf_lines"]:
        f = l.split(",")
        if len(f) > 3 and "uncore_imc" in l:
            out["read" if "reads" in f[2] else "write"] = float(f[0]) * 2**20
            assert f[1] == "MiB"
    return {**out, "both": out["read"] + out["write"], "ms": r["call_ms"], "user": r["user_us"] / 1e3, "sys": r["sys_us"] / 1e3, "flt": r["minflt"]}


def ci(v):
    m, h = S.mean(v), T[len(v) - 1] * S.stdev(v) / math.sqrt(len(v))
    return m, m - h, m + h


I = collections.defaultdict(dict)
for r in rows:
    if r["phase"] == "imc":
        I[(r["arm"], r["threads"])][r["round"]] = imc(r)
b = I[("base", 10)]
print("base, x4, 10 threads: medians", {k: round(S.median(x[k] for x in b.values()) / (1e9 if k in ("read", "write", "both") else 1), 3) for k in ("read", "write", "both", "ms", "user", "sys", "flt")})
med = {k: S.median(x[k] for x in b.values()) / 1e9 for k in ("read", "write", "both")}
for name, k, lo, hi in (("R1", "read", .93, 1.45), ("R2", "write", 1.45, 1.95), ("R3", "both", 2.4, 3.3), ("S1", "read", 1.05, 1.65), ("S2", "write", 1.6, 2.1), ("S3", "both", 2.7, 3.7)):
    print(name, round(med[k], 3), "in" if lo <= med[k] <= hi else "OUT OF", lo, hi)
w8 = I[("base", 8)]
print("R4, R5 void; 8 threads (streaming route):", {k: round(S.median(x[k] for x in w8.values()) / 1e9, 3) for k in ("read", "write", "both")})
a = I[("A2", 10)]
d = {k: ci([a[i][k] - b[i][k] for i in b]) for k in ("read", "write", "both", "ms", "user", "sys", "flt")}
for k, v in d.items():
    s = 1e6 if k in ("read", "write", "both") else 1
    print("A2 - base", k, [round(x / s, 2) for x in v], "MB" if s > 1 else "", f"= {v[0] / LINE / BLOCKS:.0f} lines a block" if s > 1 else "")
print("S4 (A2 - base reads within 80 MB):", "hit" if abs(d["read"][0]) <= 80e6 else "MISS")
out = 204786 * 1.05 * 1024
for n in (1, 2):
    print(f"scratch refetched a block, if input is read {n}x: {(med['read'] * 1e9 - out - n * 47419732) / LINE / BLOCKS:.0f} lines")
# time phase: 96 pairs
t = collections.defaultdict(dict)
for r in rows:
    if r["phase"] == "time" and r["corpus"] == "x4" and r["threads"] == 10:
        t[(r["build"], r["arm"])][r["round"]] = r
for bd in ("default", "jcc32"):
    x, y = t[(bd, "base")], t[(bd, "A2")]
    for k, s in (("call_ms", 1), ("user_us", 1e3), ("sys_us", 1e3)):
        print(bd, k, [round(q / s, 2) for q in ci([y[i][k] - x[i][k] for i in x if i in y])])
