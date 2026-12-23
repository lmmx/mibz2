"""Put the VM's saved fraction of each stage through the shared i9 stage prices (PLAN.md, rule 1).

Wikidata only: the i9 prices are Wikidata's. Fractions come from the replicate runs, which time
S4's Huffman side alone (N4), and the most favourable build is used. `decode_parallel` has no
measured CPU-to-wall factor in the price file, so it borrows the warm pool's (an assumption).
"""
import json
from pathlib import Path

here = Path(__file__).parent
prices = json.loads((here / "../../cost-map/results/i9-prices.json").read_text())
c1, c4 = prices["counts_x1"], prices["counts_x4"]
KAPPA = 0.104  # wall ms per CPU ms at ten threads, 10t_par_fused
# route: (symbols, record runs, Huffman ns, front ns, wall per CPU, baseline wall ms)
ROUTES = {
    "warm pool x1 1T": (c1["huff_syms_all"], c1["mtf_runs_all"], 1.2702, 1.6833, 1.0, 197.86),
    "warm pool x4 10T": (c4["huff_syms_all"], c4["mtf_runs_all"], 1.449, 1.88, KAPPA, 98.64),
    "decode_parallel x4 10T": (c4["huff_syms_all"], c4["mtf_runs_all"], 1.425, 1.993, KAPPA, 256.95),
}


def arms(build):
    rows = (l.split("\t") for l in (here / f"results/replicate-{build}-wikidata.txt").open())
    return {r[1]: float(r[2]) for r in rows if r[0] == "open"}


best = {}
for build in ("default", "jcc"):
    a = arms(build)
    front = a["A"] - a["H"]
    for arm, huff in (("S3", "N"), ("S4", "N4")):
        f = (1 - a[huff] / a["H"], 1 - (a[arm] - a[huff]) / front)
        print(f"{build} {arm}: Huffman side saves {f[0]:.4f} of its stage, front {f[1]:.4f}")
        best[arm] = tuple(map(max, best.get(arm, (0, 0)), f))
print()
print("route\tHuffman_ms\tfront_ms\tarm\tsaving_ms\tof_route_%")
for name, (s, r, ph, pf, k, wall) in ROUTES.items():
    h, m = s * ph * k / 1e6, r * pf * k / 1e6
    for arm, (fh, ff) in best.items():
        x = h * fh + m * ff
        print(f"{name}\t{h:.2f}\t{m:.2f}\t{arm}\t{x:.2f}\t{100 * x / wall:.2f}")
    b = s * 0.20 * k / 1e6
    print(f"{name}\t{h:.2f}\t{m:.2f}\tPass 1 at the file's assumed 0.20 ns/symbol\t{b:.2f}\t{100 * b / wall:.2f}")
s, _, ph, *_ = ROUTES["warm pool x1 1T"]
h = s * ph / 1e6
print("\nproducer costs, x1 1T CPU ms")
print(f"wider entries alone, 1.085 to 1.099 of the Huffman stage: {h * .085:.1f} to {h * .099:.1f}")
print(f"stateful run-executing LUT, 1.505 to 1.610: {h * .505:.1f} to {h * .610:.1f}")
print(f"a branch on 'holds a run digit', 4,055,009 modelled misses at 3.36 ns: {4055009 * 3.36e-6:.1f}")
