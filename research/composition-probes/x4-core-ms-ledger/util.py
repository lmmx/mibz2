"""In-API CPU and effective busy cores from a #3604-style i9 bundle (frozen samples).

Each sample records whole-process `cpu` (user + sys, RUSAGE_SELF), `wall`, `api_s`, `read_s`
and `verify_s`. Outside the API the child reads, repeats, hashes and tears down on one thread,
so `cpu - (wall - api_s)` estimates the CPU spent inside the call (an upper bound if any
outside work overlapped other threads). Also prints the conversion slope dAPI/dCPU between arms.

usage: python3 -I util.py BATCH_JSON [BATCH_JSON ...]
"""
import collections
import itertools
import json
import statistics as st
import sys

samples = []
for f in sys.argv[1:]:
    samples += json.load(open(f))["samples"]
g = collections.defaultdict(list)
for s in samples:
    if s["termination"] == "success":
        g[(s["file"].split("/")[-1], s["arm"].split("@")[0])].append(s)


def med(v, f):
    return st.median(f(s) for s in v)


table = {}
for (corpus, arm), v in sorted(g.items()):
    api = med(v, lambda s: s["api_s"]) * 1e3
    inapi = med(v, lambda s: s["cpu"] - (s["wall"] - s["api_s"])) * 1e3
    cores = med(v, lambda s: (s["cpu"] - (s["wall"] - s["api_s"])) / s["api_s"])
    table[(corpus, arm)] = (api, inapi)
    print(f"{corpus:22} {arm:7} n={len(v):2} api {api:7.2f} ms  in-API cpu {inapi:7.1f} core-ms  busy cores {cores:5.2f}")
print("conversion dAPI/dCPU (medians), Wikidata x4:")
x4 = {a: v for (c, a), v in table.items() if c.startswith("wikidata-x4")}
for a, b in itertools.combinations(sorted(x4), 2):
    (pa, ca), (pb, cb) = x4[a], x4[b]
    if abs(ca - cb) > 20:
        print(f"  {a}->{b}: dAPI {pb - pa:+7.2f} ms  dCPU {cb - ca:+7.1f} core-ms  slope 1/{(cb - ca) / (pb - pa):.2f}")
