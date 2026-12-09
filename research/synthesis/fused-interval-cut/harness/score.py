"""Scores the frozen screen (README section 4) from its JSONL. Usage: python3 -I score.py SCREEN.jsonl"""
import json
import statistics
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
assert all(r["sha_ok"] for r in rows), "VOID: a process's output hash differs"


def proc(arm, pair):
    reps = sorted((r for r in rows if r["arm"] == arm and r["pair"] == pair), key=lambda r: r["p_ns"])
    assert len(reps) == 3
    return reps[1]  # median rep by P


pairs = sorted({r["pair"] for r in rows if r["pair"] > 0})
wins_k = wins_a = 0
ratios = []
for i in pairs:
    a, k = proc("open", i), proc("fused", i)
    ratios.append(k["p_ns"] / a["p_ns"])
    wins_k += k["p_ns"] < a["p_ns"]
    wins_a += k["p_ns"] > a["p_ns"]
rho = statistics.median(ratios)
verdict = "FIT" if wins_k >= 7 else ("STOP" if wins_a >= 7 or rho > 1.10 else "MARGINAL")
print(f"pairs {len(pairs)}; fused lower P in {wins_k}, higher in {wins_a}; rho = median(P_K/P_A) = {rho:.3f}"
      f" (range {min(ratios):.3f}-{max(ratios):.3f}) -> {verdict}")
for arm in ("open", "fused"):
    ps = [proc(arm, i) for i in pairs]
    blocks = ps[0]["admitted"]
    med = lambda key: statistics.median(p[key] for p in ps)
    print(f"{arm}: per process (median of pairs) P {med('p_ns') / 1e6:.1f} ms, C {med('construct_ns') / 1e6:.1f} ms,"
          f" E {med('walk_ns') / 1e6:.1f} ms, wall {med('wall_ns') / 1e6:.1f} ms; per block C {med('construct_ns') / blocks / 1e3:.1f} us,"
          f" E {med('walk_ns') / blocks / 1e3:.1f} us; admitted {blocks}, lanes {ps[0]['walk_lanes']}, fallback {ps[0]['walk_fallback']}")
dc = statistics.median(proc("fused", i)["construct_ns"] - proc("open", i)["construct_ns"] for i in pairs)
de = statistics.median(proc("open", i)["walk_ns"] - proc("fused", i)["walk_ns"] for i in pairs)
b = proc("open", pairs[0])["admitted"]
print(f"paired medians per block: extra construction {dc / b / 1e3:.1f} us, walk saving {de / b / 1e3:.1f} us,"
      f" ratio {dc / de:.1f}")
ctx = [r for r in rows if r["pair"] == 0]
if ctx:
    s = statistics.median(r["p_ns"] for r in ctx)
    c = statistics.median(r["construct_ns"] for r in ctx)
    e = statistics.median(r["walk_ns"] for r in ctx)
    print(f"shipped (context, {len(ctx)} reps): P {s / 1e6:.1f} ms, C {c / 1e6:.1f} ms, E {e / 1e6:.1f} ms")
