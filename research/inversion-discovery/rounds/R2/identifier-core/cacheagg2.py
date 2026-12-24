"""aggregate cachesim2.py (two-phase D2) with the calibrated per-hop formula of cacheagg.py
usage: cacheagg2.py D2.jsonl OPEN.jsonl(cachesim.py, same blocks) [footprint-233-chase.tsv]"""
import sys, json, csv
P1, P2, P3 = 0.67, 1.33, 4.45          # rand_hop_mlp_open_l1/l2/l3 10T (prices.md s4, i9p:4954-4968)
d2 = [json.loads(l) for l in open(sys.argv[1]) if l.startswith("{")]
op = {json.loads(l)["id"]: json.loads(l) for l in open(sys.argv[2]) if l.startswith("{")}
ACC = 2.316
if len(sys.argv) > 3:
    fp = {int(r["block"]): r for r in csv.DictReader(open(sys.argv[3]), delimiter="\t")}
    ACC = sum(float(fp[r["id"]]["line_acc"]) for r in d2) / sum(int(fp[r["id"]]["m"]) for r in d2)
def ns(v, h1, h2):
    a32, a256 = (v - h1) / v / ACC, (v - h2) / v / ACC
    return (1 - a32) * P1 + (a32 - a256) * P2 + a256 * P3
tot = lambda key, f: sum(r[key][f] for r in d2)
m = sum(r["m"] for r in d2); K = sum(r["K"] for r in d2); S = sum(r["stretches"] for r in d2)
kb = d2[0]["kbytes"]
p1 = ns(tot("p1K", "v"), tot("p1K", "h32k"), tot("p1K", "h256k"))
pp = ns(tot("p1patch", "v"), tot("p1patch", "h32k"), tot("p1patch", "h256k"))
p2 = ns(tot("p2N", "v"), tot("p2N", "h32k"), tot("p2N", "h256k"))
vo = sum(op[r["id"]]["open_K"]["v"] + op[r["id"]]["open_N"]["v"] for r in d2)
h1o = sum(op[r["id"]]["open_K"]["h32k"] + op[r["id"]]["open_N"]["h32k"] for r in d2)
h2o = sum(op[r["id"]]["open_K"]["h256k"] + op[r["id"]]["open_N"]["h256k"] for r in d2)
po = ns(vo, h1o, h2o)
NV = tot("p2N", "v")
cost_d2 = (K * p1 + S * pp + NV * p2) / 1e6; cost_open = m * po / 1e6
print(f"blocks {len(d2)}  m {m:,}  K {K:,}  N {NV:,}  stretches {S:,}  K entry {kb} B  line acc/row {ACC:.3f}")
print(f"| phase | accesses | miss 32K (load) | miss 256K (load) | model ns/access |")
print(f"|---|---:|---:|---:|---:|")
for name, key in (("phase 1: K hops (dense K table)", "p1K"), ("phase 1: patch stores (N table)", "p1patch"), ("phase 2: N hops (dense N table)", "p2N")):
    v, a, b_ = tot(key, "v"), tot(key, "h32k"), tot(key, "h256k")
    print(f"| {name} | {v:,} | {1-a/v:.3f} | {1-b_/v:.3f} | {ns(v, a, b_):.3f} |")
print(f"| Open layout, all visits (cachesim.py) | {vo:,} | {1-h1o/vo:.3f} | {1-h2o/vo:.3f} | {po:.3f} |")
print(f"hop work on these blocks: Open {cost_open:.3f} ms, D2 {cost_d2:.3f} ms (incl. patches) -> delta {cost_d2-cost_open:+.3f} ms; "
      f"per visit {(cost_d2-cost_open)*1e6/m:+.4f} ns; x1-scaled by m: {(cost_d2-cost_open)*1e6/m*26567581/1e6:+.2f} ms")
K_tab = [r["K_tab_KiB"] for r in d2]; N_tab = [r["N_tab_KiB"] for r in d2]
print(f"K table KiB mean {sum(K_tab)/len(K_tab):.0f} max {max(K_tab):.0f} (> 256: {sum(x > 256 for x in K_tab)}); N table KiB mean {sum(N_tab)/len(N_tab):.0f} max {max(N_tab):.0f} (> 256: {sum(x > 256 for x in N_tab)})")
