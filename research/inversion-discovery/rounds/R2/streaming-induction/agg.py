"""Aggregate fronts*.jsonl: totals per schedule vs Open's right-end elimination (block-costs.tsv)."""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
modes = [k for k in ("online", "online_closed", "online_fifo", "offline", "single") if k in rows[0]]
tot = {"open": dict(steps=0, puts=0, put_bytes=0, init_nodes=0, final_nodes=0, bands=0, eq=0, bw=0, tw=0)}
ok_cm = all(r["open"]["steps"] == r["open_costmap"]["steps"] and r["open_bands"] == r["open_costmap"]["bands"]
            and r["open"]["puts"] == r["open_costmap"]["puts"] for r in rows)
for r in rows:
    o = tot["open"]
    for k in ("steps", "puts", "put_bytes", "init_nodes", "final_nodes", "eq", "bw", "tw"):
        o[k] += r["open"][k]
    o["bands"] += r["open_bands"]
keys = ("steps", "bw", "tw", "eq", "puts", "put_bytes", "final_nodes", "initial_nodes", "steps_in_stream",
        "max_live_pending", "cross_moves", "wakeups", "useful_wakeups", "decided_on_growing", "strips", "arrivals")
for md in modes:
    t = {k: 0 for k in keys}
    t["exact_blocks"] = 0
    ef = {}
    for r in rows:
        s = r[md]
        for k in keys:
            t[k] += s[k]
        t["exact_blocks"] += int(s["equal_to_open_bands"])
        for f, v in s["exec_frac_by_stream"].items():
            ef[f] = ef.get(f, 0) + v * s["steps"]
    t["exec_frac_by_stream"] = {f: round(v / t["steps"], 4) for f, v in ef.items()}
    tot[md] = t
print(f"blocks {len(rows)}: {[r['id'] for r in rows]}  open replay == block-costs.tsv (steps, bands, puts): {ok_cm}")
o = tot["open"]
print(f"open right-end: steps {o['steps']}  (bw {o['bw']} tw {o['tw']} eq {o['eq']})  puts {o['puts']}  put_bytes {o['put_bytes']}"
      f"  init_nodes {o['init_nodes']}  final_nodes {o['final_nodes']}  bands {o['bands']}")
for md in modes:
    t = tot[md]
    print(f"{md:14s} steps {t['steps']} ({t['steps']/o['steps']:.4f}x)  bw {t['bw']} tw {t['tw']} eq {t['eq']}  puts {t['puts']} "
          f"({t['puts']/o['puts']:.4f}x)  put_bytes {t['put_bytes']} ({t['put_bytes']/o['put_bytes']:.4f}x)  init {t['initial_nodes']} "
          f"final {t['final_nodes']} (== bands {t['final_nodes']==o['bands']})  exact {t['exact_blocks']}/{len(rows)}")
    print(f"{'':14s} in-stream {t['steps_in_stream']/t['steps']:.4f}  exec@stream {t['exec_frac_by_stream']}  "
          f"peak pending nodes (sum of per-block peaks) {t['max_live_pending']} = {t['max_live_pending']/t['initial_nodes']:.3f} of init  "
          f"cross-segment moves {t['cross_moves']} ({t['cross_moves']/t['steps']:.3f}/step)  wakeups {t['wakeups']} useful {t['useful_wakeups']} "
          f"decided-on-growing {t['decided_on_growing']}  arrivals {t['arrivals']} strips {t['strips']}")
json.dump(tot, open(sys.argv[1].replace(".jsonl", "-agg.json"), "w"), indent=1)
