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

# Core counters: six pairs a group, and what they say a line. Zeroed lines from #4104's census, 133.65 MB.
Z = 133.65e6 / LINE
g = collections.defaultdict(dict)
for r in rows:
    if r["phase"] == "count":
        for l in r["perf_lines"]:
            f = l.split(",")
            if len(f) > 3 and f[0].replace(".", "").isdigit():
                g[(r["group"], f[2], r["arm"])][r["round"]] = float(f[0])


def ci6(v):
    m, h = S.mean(v), 2.571 * S.stdev(v) / math.sqrt(len(v))
    return [m, m - h, m + h]


for q, e, arm in list(g):
    if arm == "base":
        v = [g[(q, e, "A2")][i] - g[(q, e, arm)][i] for i in g[(q, e, arm)]]
        print(f"count {q:6}{e:18}", [round(x / 1e6, 2) for x in ci6(v)], "M;", [round(x / Z, 1) for x in ci6(v)], "a zeroed line")
c, m = g[("stall", "cycles", "base")], g[("stall", "stall_mem", "base")]
v = [(g[("stall", "cycles", "A2")][i] - c[i]) - (g[("stall", "stall_mem", "A2")][i] - m[i]) for i in c]
print("cycles outside memory stalls", [round(x / 1e6, 1) for x in ci6(v)], "M: the fill cost", [round(-x / Z, 1) for x in ci6(v)], "cycles a zeroed line, if nothing else changed")
P = collections.defaultdict(dict)
for r in rows:
    if r.get("corpus") == "x4" and r["threads"] == 10 and r["phase"] in ("time", "imc", "count") and r["arm"] in ("base", "A2"):
        P[(r["phase"], r["group"], r["build"], r["round"])][r["arm"]] = r
for k, s in (("call_ms", 1), ("user_us", 1e3), ("sys_us", 1e3)):
    v = [(p["A2"][k] - p["base"][k]) / s for p in P.values() if len(p) == 2]
    m, h = S.mean(v), 1.97 * S.stdev(v) / math.sqrt(len(v))
    print("all x4 pairs, not registered:", len(v), k, [round(x, 2) for x in (m, m - h, m + h)])
