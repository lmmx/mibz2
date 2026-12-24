"""Synthesis pass 47: cross-read the text-walk-l3 and stream-split i9 bundles.

Usage: python3 -I analyse.py TEXT_WALK_DIR STREAM_SPLIT_DIR
(each the extracted run-* directory; checking the tarballs' SHA-256 is the caller's job,
see README.md). Prints the tables the note quotes.
"""

import json
import os
import sys

tw, ss = sys.argv[1], sys.argv[2]

# 1. text-walk-l3: where the added 10-over-8-core cycles go (medians from verdict.txt's
# summary are recomputed here from counters.jsonl's per-rep sums).
recs = [json.loads(l) for l in open(os.path.join(tw, "counters.jsonl"))]


def sums(arm, t):
    out = {}
    for r in recs:
        if r["arm"] != arm or r["threads"] != t:
            continue
        rep = out.setdefault(r["rep"], {})
        for ev, v in r["counts"].items():
            rep.setdefault(ev, v[0])
        rep.setdefault("utime", r["rusage"]["utime"])
    return out


def med(xs):
    xs = sorted(xs)
    n = len(xs)
    return xs[n // 2] if n % 2 else (xs[n // 2 - 1] + xs[n // 2]) / 2


print("text-walk-l3: GHz = cycles / task-clock is not available per rep here; use verdict medians")
for arm in ("mibz2-occ-8-32", "mibz2-occ-6-24"):
    for t in (8, 10):
        s = sums(arm, t)
        cyc = med([r["cycles"] for r in s.values()]) / 1e9
        ins = med([r["instructions"] for r in s.values()]) / 1e9
        mem = med([r.get("cycle_activity.stalls_mem_any", 0) for r in s.values()]) / 1e9
        l3 = med([r.get("cycle_activity.stalls_l3_miss", 0) for r in s.values()]) / 1e9
        print(
            f"  {arm} T={t}: cycles {cyc:.3f}e9 instr {ins:.3f}e9 IPC {ins / cyc:.3f} "
            f"mem-stall {mem:.3f}e9 l3-miss-stall {l3:.3f}e9 non-l3 {mem - l3:.3f}e9"
        )

# 2. stream-split occupancy: per-block on-CPU decode time against live T-vectors.
print(
    "\nstream-split occupancy (shipped parallel_with, traced): per-block on-CPU ms vs live T-vectors"
)
tvec_mb = {
    "textx4-ms400k": 0.4e6 * 4 / 2**20,
    "textx4-ms900k": 0.9e6 * 4 / 2**20,
    "wikidatax4-ms400k": 0.4e6 * 4 / 2**20,
}
for f in ("textx4-ms400k", "textx4-ms900k", "wikidatax4-ms400k"):
    d = json.load(open(os.path.join(ss, f"occupancy-{f}.json")))
    base = None
    print(f"  {f} ({d['results'][0]['timeline']['blocks']} blocks)")
    for r in d["results"]:
        tl, fu = r["timeline"], r["full"]
        cpu = fu["b.cpu_ms"]
        base = base or cpu
        live = tl["q.tvec_mean"]
        print(
            f"    t={r['threads']}: b.cpu_ms {cpu:.3f} (x{cpu / base:.2f})  tvec_mean {live:.2f}"
            f" (~{live * tvec_mb[f]:.1f} MiB of T-vectors)  mean decoding {tl['w.mean_decoding']:.2f}"
            f"  span {tl['span_s'] * 1e3:.1f} ms"
        )

# 3. stream-split oracle: total thread-time of the split decoders, c * wall, against c = 2.
print("\nstream-split oracle: c x split wall (thread-time) relative to c = 2")
res = json.load(open(os.path.join(ss, "results.json")))
for line in open(os.path.join(ss, "verdict.md")):
    pass
verdict = open(os.path.join(ss, "verdict.md")).read().splitlines()
cur = None
for l in verdict:
    if l and not l.startswith(" ") and ":" in l and "best shipped" in l:
        cur = l.split(":")[0]
        c2 = None
    elif l.strip().startswith("c=") and cur:
        c = int(l.split("=")[1].split(":")[0])
        split = float(l.split("split ")[1].split(" ms")[0])
        tt = c * split
        c2 = c2 or tt
        print(f"  {cur} c={c}: c x split {tt:.0f} ms (x{tt / c2:.2f})")
