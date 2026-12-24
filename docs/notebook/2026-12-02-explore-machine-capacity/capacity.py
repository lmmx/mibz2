"""Machine-capacity table from an ab bundle's pinned.jsonl / unpinned.jsonl (python3 -I capacity.py RUN_DIR).

cpu is the child's kernel-exact process CPU (RUSAGE_SELF: decode + in-contract hashing consumer);
util = cpu / (cores * wall), cores = pinned CPU count, or 10 physical cores when unpinned on the
i9-10900K. thread_cpu is sampled every 10 ms (10 ms ticks), so per-thread sums fall short of cpu.
"""

import collections, json, statistics as st, sys

print(
    "placement\tcorpus\tthreads\tarm\tn\twall_ms\tcpu_ms\tcores\tcpu_over_cores_ms\tutil\tW_sum_ms\tk\tW_over_k_ms\tscan_ms\tmain_ms\tthreads_sum_ms\tunattributed_ms"
)
for fn, pl in [("pinned.jsonl", "pinned"), ("unpinned.jsonl", "unpinned")]:
    g = collections.defaultdict(list)
    for line in open(f"{sys.argv[1]}/{fn}"):
        r = json.loads(line)
        if r["termination"] == "success":
            g[(r["corpus"], r["threads"], r["arm"])].append(r)
    for (c, t, a), rs in sorted(g.items()):
        tc = lambda r: {kv.split("=")[0]: float(kv.split("=")[1]) for kv in r["thread_cpu"].split()}
        isw = lambda name: name.startswith("mibz2-") and name[6:].isdigit()
        W = [sum(v for n, v in tc(r).items() if isw(n)) for r in rs]
        k = sum(1 for n in tc(rs[0]) if isw(n))
        ts = [sum(tc(r).values()) for r in rs]
        cores = t if pl == "pinned" else 10
        wall = st.median(r["wall"] for r in rs)
        cpu = st.median(r["cpu"] for r in rs)
        print(
            f"{pl}\t{c}\t{t}\t{a}\t{len(rs)}\t{1000 * wall:.1f}\t{1000 * cpu:.0f}\t{cores}\t{1000 * cpu / cores:.1f}\t{cpu / (cores * wall):.3f}"
            f"\t{1000 * st.median(W):.0f}\t{k}\t{1000 * st.median(W) / max(k, 1):.1f}"
            f"\t{1000 * st.median(tc(r).get('mibz2-scan', 0) for r in rs):.0f}\t{1000 * st.median(tc(r).get('main', 0) for r in rs):.0f}"
            f"\t{1000 * st.median(ts):.0f}\t{1000 * (cpu - st.median(ts)):.0f}"
        )
