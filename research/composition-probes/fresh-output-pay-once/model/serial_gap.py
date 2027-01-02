"""Wall minus CPU/workers, per call, from the i9 rows (v0.5.35). Paired by process, with a bootstrap interval.

    python3 -I model/serial_gap.py EVIDENCE_DIR

The gap is time in which not every worker ran: thread start and stop, the caller working alone, waits. `sys_ms` and
`user_ms` are rusage deltas around the call, so frees made by the caller after the call are outside.
"""
import collections, glob, json, random, statistics as st, sys

d = sys.argv[1]
random.seed(1)


def load(k):
    f, = glob.glob(f"{d}/{k}/**/default.jsonl", recursive=True)
    return [json.loads(l) for l in open(f)]


def boot(v, n=4000):
    m = sorted(st.mean(random.choices(v, k=len(v))) for _ in range(n))
    return st.mean(v), m[n // 40], m[-n // 40]


print("bundle|cell|arm|lap|processes|wall ms|CPU/workers ms|gap ms [95%]|faults|free ms")
gaps = {}
for k in ("output-reuse", "decode-into"):
    acc = collections.defaultdict(list)
    for r in load(k):
        cell = r.get("cell") or "?"
        if not cell.startswith(("wikidata", "x4", "text", "small")):
            continue
        for lap in ("first", "later"):
            cs = [c for c in r["calls"] if (c["lap"] == 0) == (lap == "first")]
            f = lambda n: st.mean(c[n] for c in cs)
            w = r["workers"]
            acc[cell, r["arm"], lap].append((f("call_ms"), (f("user_ms") + f("sys_ms")) / w, f("minflt"), f("free_ms"), r.get("round", 0)))
    for (cell, arm, lap), v in sorted(acc.items()):
        g = [a - b for a, b, *_ in v]
        m, lo, hi = boot(g)
        gaps[k, cell, arm, lap] = g
        print(f"{k}|{cell}|{arm}|{lap}|{len(v)}|{st.mean(x[0] for x in v):.2f}|{st.mean(x[1] for x in v):.2f}|{m:.2f} [{lo:.2f}, {hi:.2f}]|{st.mean(x[2] for x in v):.0f}|{st.mean(x[3] for x in v):.1f}")

print("\nscratch kept against scratch freed inside the call: difference of gaps, ms [95%]")
for k, cell, a, b, lap in [
    *(("output-reuse", c, a, b, l) for c in ("wikidata-x4", "wikidata-distinct-1200") for a, b in (("0", "S"), ("W", "SW"), ("B", "BSW")) for l in ("first", "later")),
]:
    x, y = gaps[k, cell, a, lap], gaps[k, cell, b, lap]
    ds = sorted(st.mean(random.choices(x, k=len(x))) - st.mean(random.choices(y, k=len(y))) for _ in range(4000))
    print(f"{cell}|{a} - {b}|{lap}|{st.mean(x) - st.mean(y):+.2f} [{ds[100]:+.2f}, {ds[-100]:+.2f}]")
