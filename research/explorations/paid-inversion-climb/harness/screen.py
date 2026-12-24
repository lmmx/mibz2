#!/usr/bin/env python3
"""screen.py --file F --workers W --rounds R --seed S --raw OUT.jsonl [--expect-len N] NAME=EXE ...

Paired whole-call timing (paid-inversion-climb harness): each round runs every arm once, one
fresh process a call (examples/pic_call.rs), in an order drawn at random per round from the seed
(a fixed rotation biased one probe's control copies by up to 20%; frontier delta
2026-12-24-two-latency-and-port-kernels). The first arm is the reference. Put the reference in
twice (NAME=EXE and NAME2=EXE) for an A/A check. Reports, per arm against the first: the
geometric mean of the per-round ratios with a 95% t interval on the log ratios, the median ratio
and the wins. Raw rows are appended to OUT.jsonl with the round, order and arm. Exits non-zero
if any call fails or the output length or sampled hash differs between arms.
"""
import argparse
import json
import math
import random
import statistics as st
import subprocess
import sys

T95 = {4: 3.182, 5: 2.776, 6: 2.571, 7: 2.447, 8: 2.365, 9: 2.306, 10: 2.262, 11: 2.228, 12: 2.201,
       13: 2.179, 14: 2.160, 15: 2.145, 16: 2.131, 18: 2.110, 20: 2.093, 24: 2.069, 30: 2.045}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--file", required=True)
    ap.add_argument("--workers", required=True)
    ap.add_argument("--rounds", type=int, required=True)
    ap.add_argument("--seed", type=int, required=True)
    ap.add_argument("--raw", required=True)
    ap.add_argument("--expect-len", default=None)
    ap.add_argument("arms", nargs="+")
    a = ap.parse_args()
    arms = [x.split("=", 1) for x in a.arms]
    names = [n for n, _ in arms]
    exe = dict(arms)
    rng = random.Random(a.seed)
    rows = {n: [] for n in names}
    with open(a.raw, "a") as f:
        for r in range(a.rounds):
            order = names[:]
            rng.shuffle(order)
            for n in order:
                cmd = [exe[n], a.file, a.workers] + ([a.expect_len] if a.expect_len else [])
                p = subprocess.run(cmd, capture_output=True, text=True)
                if p.returncode != 0:
                    sys.exit(f"{n} failed: {p.stderr[-2000:]}")
                row = json.loads(p.stdout.strip().splitlines()[-1])
                if row["out"] != "some":
                    sys.exit(f"{n}: refused ({row})")
                rows[n].append(row)
                f.write(json.dumps(row | {"round": r, "order": order.index(n), "arm": n, "exe": exe[n],
                                          "file": a.file, "workers": a.workers}) + "\n")
                f.flush()
    ref = names[0]
    want = {(x["len"], x["hash"]) for x in rows[ref]}
    bad = [n for n in names if {(x["len"], x["hash"]) for x in rows[n]} != want]
    t = T95.get(a.rounds, 2.0)
    print(f"{a.file} workers={a.workers} rounds={a.rounds} seed={a.seed} ref={ref}")
    for n in names:
        d = [math.log(x["ms"] / y["ms"]) for x, y in zip(rows[n], rows[ref])]
        med = st.median(x["ms"] for x in rows[n])
        cpu = st.median(x["cpu_ms"] for x in rows[n])
        flt = st.median(x["flt"] for x in rows[n])
        rss = st.median(x["rss"] for x in rows[n])
        if n == ref:
            print(f"  {n:10} ms {med:8.1f} cpu {cpu:8.1f} flt {flt:8.0f} rss {rss:8.0f}  (reference)")
            continue
        m = st.mean(d)
        h = t * st.stdev(d) / math.sqrt(len(d)) if len(d) > 1 else float("inf")
        rmed = st.median(math.exp(x) for x in d)
        print(f"  {n:10} ms {med:8.1f} cpu {cpu:8.1f} flt {flt:8.0f} rss {rss:8.0f}  "
              f"ratio {math.exp(m):.4f} [{math.exp(m - h):.4f}, {math.exp(m + h):.4f}] median {rmed:.4f} "
              f"wins {sum(x < 0 for x in d)}/{len(d)}")
    if bad:
        sys.exit(f"outputs differ from {ref}: {bad}")


if __name__ == "__main__":
    main()
