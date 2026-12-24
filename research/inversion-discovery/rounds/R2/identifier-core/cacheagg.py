"""aggregate cachesim.py output (usage: cacheagg.py FILE [footprint-233-chase.tsv])
Calibration: the cost map decomposes Open's chase stage (1.390 ns/row 10T, i9f:56-58) as
  ns/row = (1-a32)*0.67 + (a32-a256)*1.33 + a256*4.45      (rand_hop_mlp_open_l1/l2/l3 10T, i9p:4954-4968)
with a = misses per LINE ACCESS of the footprint projector (loads + stores, 2.43 accesses/row,
research/distillate/results/footprint-233.tsv). The model here counts only the link load (1/row); the other
accesses of a row (code store into the dead link slot, lane stack) are taken as L1 hits, so a = load misses / 2.43.
"""
import sys, json, csv
P1, P2, P3 = 0.67, 1.33, 4.45
rows = [json.loads(l) for l in open(sys.argv[1]) if l.startswith("{")]
fp = {}
if len(sys.argv) > 2:
    for r in csv.DictReader(open(sys.argv[2]), delimiter="\t"):
        fp[int(r["block"])] = r
ACC = 2.43
if fp:
    sel = [fp[r["id"]] for r in rows]
    ACC = sum(float(x["line_acc"]) for x in sel) / sum(int(x["m"]) for x in sel)
def price(v, h1, h2):
    a32, a256 = (v - h1) / v / ACC, (v - h2) / v / ACC
    return (1 - a32) * P1 + (a32 - a256) * P2 + a256 * P3, a32, a256
print(f"blocks {len(rows)} rule {rows[0]['rule']}  m {sum(r['m'] for r in rows):,}  K {sum(r['K'] for r in rows):,}  line accesses/row {ACC:.3f}")
print("| layout | class | visits | load miss 32K | load miss 256K | access miss 32K | access miss 256K | model ns/hop (10T) |")
print("|---|---|---:|---:|---:|---:|---:|---:|")
tot = {}
for lay in ("open", "split4", "split3", "open3"):
    A = [0, 0, 0]
    for cls in ("K", "N", "all"):
        if cls == "all":
            v, h1, h2 = A
        else:
            v = sum(r[f"{lay}_{cls}"]["v"] for r in rows); h1 = sum(r[f"{lay}_{cls}"]["h32k"] for r in rows)
            h2 = sum(r[f"{lay}_{cls}"]["h256k"] for r in rows); A[0] += v; A[1] += h1; A[2] += h2
        ns, a32, a256 = price(v, h1, h2)
        if cls == "all": tot[lay] = (ns, v)
        print(f"| {lay} | {cls} | {v:,} | {1-h1/v:.3f} | {1-h2/v:.3f} | {a32:.3f} | {a256:.3f} | {ns:.3f} |")
if fp:
    sel = [fp[r["id"]] for r in rows]
    la = sum(float(x["line_acc"]) for x in sel)
    m32 = sum(float(x["line_acc"]) * float(x["miss@32KiB"]) for x in sel) / la
    m256 = sum(float(x["line_acc"]) * float(x["miss@256KiB"]) for x in sel) / la
    ns = (1 - m32) * P1 + (m32 - m256) * P2 + m256 * P3
    print(f"projector (same blocks): access miss 32K {m32:.3f}, 256K {m256:.3f} -> {ns:.3f} ns/hop; cost map chase stage 1.390 (10T), pf 1.433")
v = tot["open"][1]
for lay in ("split4", "split3", "open3"):
    d = tot[lay][0] - tot["open"][0]
    print(f"delta {lay} - open: {d:+.4f} ns/visit -> {d * v / 1e6:+.3f} ms on these blocks; x1-scaled by m: {d * 26567581 / 1e6:+.2f} ms")
