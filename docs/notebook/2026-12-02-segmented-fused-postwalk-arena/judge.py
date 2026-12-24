"""Judge the frozen powered text 1T run (registration.md) from `ab run` records.

usage: python3 judge.py RUN.jsonl[.gz] REFERENCE_HASH
"""

import gzip
import json
import math
import sys
from collections import defaultdict

# two-sided 95% t quantiles; df >= 120 uses the normal-adjacent value
T95 = {
    189: 1.9729,
    190: 1.9728,
    191: 1.9727,
    192: 1.9726,
    193: 1.9725,
    194: 1.9724,
    195: 1.9723,
    196: 1.9721,
    197: 1.9720,
    198: 1.9720,
    199: 1.9720,
}


def interval(xs):
    n = len(xs)
    m = sum(xs) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
    h = T95.get(n - 1, 1.96) * sd / math.sqrt(n)
    return math.exp(m), math.exp(m - h), math.exp(m + h), sd


def main(path, ref):
    opener = gzip.open if path.endswith(".gz") else open
    rounds = defaultdict(dict)
    bad = []
    with opener(path, "rt") as f:
        for line in f:
            r = json.loads(line)
            arm = r["arm"].split("@")[-1].rsplit("/", 1)[-1]
            arm = {"mibz2": "cand", "ab-base": "base", "ab-aa": "aa"}[arm]
            if r["termination"] != "success" or r["hash"] != ref:
                bad.append((r["round"], arm, r["termination"], r["hash"]))
            rounds[r["round"]][arm] = r["wall"]
    full = [v for v in rounds.values() if len(v) == 3]
    x = [math.log(v["cand"] / v["base"]) for v in full]
    a = [math.log(v["aa"] / v["base"]) for v in full]
    g, lo, hi, sd = interval(x)
    ga, loa, hia, sda = interval(a)
    print(f"complete rounds {len(full)}; invalid children {len(bad)}")
    print(f"candidate/base {g:.4f} [{lo:.4f}, {hi:.4f}] sd(log) {sd:.4f}")
    print(f"A/A (aa/base)  {ga:.4f} [{loa:.4f}, {hia:.4f}] sd(log) {sda:.4f}")
    valid = not bad and len(full) >= 190 and loa <= 1.0 <= hia
    if not valid:
        print("VERDICT: VOID", bad[:5])
    elif hi < 1.0:
        print("VERDICT: PASS (candidate/base interval wholly below 1.000)")
    else:
        print("VERDICT: STOP (candidate/base interval not wholly below 1.000)")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
