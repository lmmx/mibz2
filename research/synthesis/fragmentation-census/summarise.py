"""Pool census_wikidata.jsonl(.xz) and cross-check against the recorded width-orders run."""
import json, lzma, sys, statistics as st
from collections import Counter
from pathlib import Path

here = Path(__file__).parent
src = here / "census_wikidata.jsonl.xz"
lines = lzma.open(src, "rt") if src.exists() else open(here / "census_wikidata.jsonl")
rows = [json.loads(l) for l in lines]
rec = {}
for l in open(here / "../../../docs/journal/monodromy/2026-11-15-width-orders/wikidata.jsonl"):
    d = json.loads(l)
    rec[d["block"]] = d
names = {1: "reducing_then_largest_cell", 0: "reducing_then_right", 6: "right_end"}
for pol in (1, 0, 6):
    R = [x for x in rows if x["policy"] == pol]
    mism = sum(1 for x in R if rec[x["block"]][names[pol]][0] != x["S"] or rec[x["block"]][names[pol]][1] != x["U"] or rec[x["block"]]["floor"] != x["floor"])
    r = sum(x["r"] for x in R); fl = sum(x["floor"] for x in R); S = sum(x["S"] for x in R); U = sum(x["U"] for x in R)
    r2 = sum(x["r2"] for x in R)
    split = sum(x["split_atoms"] for x in R)
    n = sum(x["n"] for x in R)
    srows = sum(x["split_rows"] for x in R)
    k = Counter(); el = Counter(); ei = Counter()
    wa = [0]*21; ws = [0]*21; wx = [0]*21; wr = [0]*21; wsr = [0]*21; lw = [0]*21
    for x in R:
        for a, b in x["k_hist"].items(): k[int(a)] += b
        for a, b in x["ell_paid_hist"].items(): el[int(a)] += b
        for a, b in x["ell_init_hist"].items(): ei[int(a)] += b
        for i in range(21):
            wa[i] += x["wb_atoms"][i]; ws[i] += x["wb_split"][i]; wx[i] += x["wb_extra"][i]
            wr[i] += x["wb_rows"][i]; wsr[i] += x["wb_split_rows"][i]; lw[i] += x["landing_wb"][i]
    print(f"== policy {pol} {names[pol]}: {len(R)} blocks, recorded S/U/floor mismatches {mism}")
    print(f"  S/r {S/r:.4f}  floor/r {fl/r:.4f}  U/r {U/r:.4f}  (S-floor-U = {S-fl-U})")
    print(f"  atoms r2 {r2}  split {split} ({split/r2:.4%})  whole {1-split/r2:.4%}  split rows {srows/n:.4%}")
    print(f"  dstar cells total {sum(x['dstar_cells'] for x in R)}, dstar width hist {Counter(x['dstar_width'] for x in R)}")
    print(f"  U/split atoms {U/split:.3f}   per-block U/r median {st.median(x['U']/x['r'] for x in R):.4f}  split/r median {st.median(x['split_atoms']/x['r'] for x in R):.4f}")
    tot = sum(k.values()); cum = 0
    top = sorted(k.items())
    print("  pieces per atom (k): " + ", ".join(f"{a}:{b}" for a, b in top[:12]) + f" ... max {max(k)}")
    # extra pieces carried by atoms with k>=K
    for K in (2, 3, 5, 10, 50):
        ex = sum((a-1)*b for a, b in k.items() if a >= K)
        print(f"   atoms with k>={K}: {sum(b for a,b in k.items() if a>=K)} carry {ex/U:.1%} of U")
    P = sum(el.values()); I = sum(ei.values())
    mp = sum(a*b for a, b in el.items())/P; mi = sum(a*b for a, b in ei.items())/I
    medp = sorted(el.elements())[P//2] if P < 5_000_000 else None
    print(f"  ell at paid moves: mean {mp:.2f}; ell of initial connections: mean {mi:.2f} (count {I}, sum {sum(a*b for a,b in ei.items())})")
    print("   paid ell hist: " + ", ".join(f"{a}:{el[a]/P:.3f}" for a in sorted(el)[:12]) + f" ... max {max(el)}")
    print("   init ell hist: " + ", ".join(f"{a}:{ei[a]/I:.3f}" for a in sorted(ei)[:12]) + f" ... max {max(ei)}")
    print("  width bucket [2^i,2^(i+1)): atoms, share split, extra pieces/atom, share of U, share of landings")
    for i in range(21):
        if wa[i]:
            print(f"   2^{i:<2} atoms {wa[i]:>9} rows {wr[i]/n:6.2%} split {ws[i]/wa[i]:7.3%} extra/atom {wx[i]/wa[i]:7.3f} U-share {wx[i]/U:6.2%} landings {lw[i]/U:6.2%}")

print("\n== paid moves: connection length against landing-atom width; conditional spectra")
import math
for pol in (1, 0, 6):
    R = [x for x in rows if x["policy"] == pol]
    g = [0]*(16*21)
    ei = Counter()
    for x in R:
        for i, v in enumerate(x["ell_width_grid"]): g[i] += v
        for a, b in x["ell_init_hist"].items(): ei[int(a)] += b
    P = sum(g)
    # mean log2-bucket of width per ell bucket
    print(f"-- policy {pol} {names[pol]}  (rows: ell in [2^i,2^(i+1)); share of paid, mean log2 width bucket, share with width<16)")
    xs = []; ys = []; ws = []
    for i in range(16):
        row = g[i*21:(i+1)*21]; s = sum(row)
        if s:
            m = sum(j*v for j, v in enumerate(row))/s
            print(f"   ell 2^{i:<2} paid {s/P:6.2%}  mean log2 w {m:5.2f}  w<16 {sum(row[:4])/s:6.2%}")
            for j, v in enumerate(row):
                if v: xs.append(i); ys.append(j); ws.append(v)
    # weighted Pearson on buckets
    W = sum(ws); mx = sum(a*w for a, w in zip(xs, ws))/W; my = sum(b*w for b, w in zip(ys, ws))/W
    cov = sum((a-mx)*(b-my)*w for a, b, w in zip(xs, ys, ws))/W
    vx = sum((a-mx)**2*w for a, w in zip(xs, ws))/W; vy = sum((b-my)**2*w for b, w in zip(ys, ws))/W
    print(f"   bucketed correlation(log2 ell, log2 landing width) = {cov/math.sqrt(vx*vy):.3f}")
    I3 = sum(b for a, b in ei.items() if a >= 3)
    print(f"   initial connections with ell>=3: {I3}, mean {sum(a*b for a,b in ei.items() if a>=3)/I3:.2f}, share ell=3 {ei[3]/I3:.3f}, ell<=4 {(ei[3]+ei[4])/I3:.3f}")
