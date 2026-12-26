"""Where does the short-context (distinct) per-byte penalty come from? Frozen MODEL.md s1 stage prices applied to
exact per-block counts (anatomy + replay censuses); Huffman symbols S counted from the runs (MTF/RLE2: one literal
per maximal run + floor(log2 w) RUNA/RUNB digits for its w-1 zeros, + EOB), checked against the cost map."""
import csv, json, sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def syms(sset, ids):
    out = {}
    for i in ids:
        st, ln, by = B.load(i, sset).runs()
        out[i] = int(len(ln) + np.floor(np.log2(ln)).sum() + 1)
    return out

# per-unit prices (ns) from MODEL.md s1 stage table / unit table
PR = dict(huff=38.55e6 / 24_970_843, front=42e6 / 15_141_602, arena=9.8e6 / 755_021, step=21.4e6 / 2_668_970,
          seal=10.8e6 / 827_858, wire_row=0.45, wire_band=9.0, tape_row=4e6 / 26_567_581, chase=29.2e6 / 26_567_581,
          spell_short=0.61, spell_long=9.6, bytewise=(70.2e6 + 19.94e6 + 7e6 + 3.6e6) / 209_697_662)

def model(path_r, sset, ids):
    rows = {json.loads(l)["id"]: json.loads(l) for l in open(path_r)}
    S = syms(sset, ids)
    tot = dict.fromkeys(["huff", "front", "arena", "eliminate", "seal", "wiring", "tape", "chase", "spelling", "bytewise"], 0.0)
    n = 0
    for i in ids:
        r = rows[i]; x = r["L16"]; n += r["n"]
        tot["huff"] += S[i] * PR["huff"]; tot["front"] += r["r"] * PR["front"]
        tot["arena"] += x["ns"] * PR["arena"]; tot["eliminate"] += x["steps"] * PR["step"]
        tot["seal"] += x["bands"] * PR["seal"]
        tot["wiring"] += x["m"] * PR["wire_row"] + x["bands"] * PR["wire_band"]
        tot["tape"] += x["m"] * PR["tape_row"]; tot["chase"] += x["m"] * PR["chase"]
        tot["spelling"] += (x["m"] - x["long_visits"]) * PR["spell_short"] + x["long_visits"] * PR["spell_long"]
        tot["bytewise"] += r["n"] * PR["bytewise"]
    return {k: v / n for k, v in tot.items()}, sum(S.values()) / len(ids)

if __name__ == "__main__":
    a, sa = model("out/replay-x1-train.jsonl", "x1", B.split("x1")[0])
    d, sd = model("out/replay-distinct-dev.jsonl", "distinct", B.split("distinct")[0])
    cm = [r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t") if r["is_open"] == "1"]
    print(f"S per block: x1 TRAIN counted {sa:.0f} vs cost-map huff_syms {np.mean([int(c['huff_syms']) for c in cm[:117]]):.0f}; distinct DEV {sd:.0f}")
    print(f"{'stage':10s} {'x1 ns/B':>8s} {'dist ns/B':>9s} {'ratio':>6s} {'share of excess':>15s}")
    ta, td = sum(a.values()), sum(d.values())
    lane = ["arena", "eliminate", "seal", "wiring", "tape", "chase", "spelling"]
    for k in a:
        print(f"{k:10s} {a[k]:8.3f} {d[k]:9.3f} {d[k]/a[k]:6.2f} {(d[k]-a[k])/(td-ta):15.3f}")
    print(f"{'total':10s} {ta:8.3f} {td:9.3f} {td/ta:6.2f}   (x1 total x 209.7 MB = {ta*209.697662:.1f} ms x1)")
    la, ld = sum(a[k] for k in lane), sum(d[k] for k in lane)
    print(f"lane stages: x1 {la:.3f} ns/B, distinct {ld:.3f} ns/B, share of the distinct excess {(ld-la)/(td-ta):.3f}")
