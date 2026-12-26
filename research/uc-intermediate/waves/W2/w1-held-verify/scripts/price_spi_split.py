"""Re-price W1 interval-maps bodies B1/B2 on another split with the inventor's own formulas, unchanged.

The W1 file pricing.py is read as text; only its two input loads and its block count are substituted, so every
price, term and margin is the inventor's. Inputs are pooled from the inventor scripts' per-block outputs
(spi_build.py / fwd_build.py) for the requested split(s).
usage: python3 price_spi_split.py LABEL SPI_GLOB_PREFIX[,PREFIX2] FWD_PREFIX[,PREFIX2]
  e.g. x1-held  out/spi-x1-held  out/fwd-x1-held
       x1-all   W1out/spi-x1-train,out/spi-x1-held  W1out/fwd-x1-train,out/fwd-x1-held   (all 233 blocks, scale ~1)"""
import json
import sys

W1 = "/home/user/mibz2/research/uc-intermediate/waves/W1/interval-maps"
M_X1 = 26_567_581
lab, spi_pref, fwd_pref = sys.argv[1], sys.argv[2].split(","), sys.argv[3].split(",")
TAGS = ["comma", "colon", "commacolon", "quote", "punct"]
KEYS = ["runs_single", "cells_jumped", "d1_pieces", "r", "V", "vis_le16", "vis_le32", "vis_le64", "vis_gt64", "bytes_gt64",
        "out_bytes", "Lam_trie", "nfrag", "cells", "frag_cells", "chain_frag", "raw_pieces", "max_pieces", "words"]
fam, fw = {}, {}
nb = None
m_split = r_split = None
for t in TAGS:
    rows = []
    for p in spi_pref:
        rows += [json.loads(l) for l in open(f"{p}-{t}.jsonl")]
    fam[t] = {k: sum(d[k] for d in rows) for k in KEYS}
    fam[t]["exact_blocks"] = sum(d["exact"] for d in rows)
    nb = len(rows)
    try:
        frows = []
        for p in fwd_pref:
            frows += [json.loads(l) for l in open(f"{p}-{t}.jsonl")]
        fw[t] = {k: sum(d[k] for d in frows) for k in ("V", "fwd_events", "fwd_jumped", "psi_pieces_single", "trie_nodes",
                                                       "raw_pieces", "max_pieces", "words", "r")}
        fw[t]["exact_blocks"] = sum(d["exact"] for d in frows)
    except FileNotFoundError:
        pass
# Open m for the split's blocks: from the independent census (identical to ivm's open.V on TRAIN, s2)
ids = set()
for p in spi_pref:
    ids |= {json.loads(l)["id"] for l in open(f"{p}-comma.jsonl")}
ind = {}
for f in ("out/indep-x1-train.jsonl", "out/indep-x1-held.jsonl"):
    for l in open(f):
        d = json.loads(l); ind[d["id"]] = d
m_split = sum(ind[i]["m"] for i in ids); r_split = sum(ind[i]["r"] for i in ids)
A = dict(m_train=m_split, r_train=r_split, scale=M_X1 / m_split, families=fam)
src = open(f"{W1}/pricing.py").read()
src = src.replace('A = json.load(open("out/spi-x1-train.agg.json"))', "A = __A__")
src = src.replace('FW = json.load(open("out/fwd-x1-train.agg.json"))', "FW = __FW__")
src = src.replace("NB = 117", "NB = __NB__")
assert "__A__" in src and "__FW__" in src and "__NB__" in src
g = {"__A__": A, "__FW__": fw, "__NB__": nb, "__name__": "pricing_split"}
exec(compile(src, "pricing.py(W1, substituted inputs)", "exec"), g)
print(f"[{lab}] blocks {nb}, m {m_split:,}, r {r_split:,}, scale to x1 {A['scale']:.4f}")
out = {}
for t in TAGS:
    R = g["price"](t)
    out[t] = {k: dict(constructor=v["constructor_total"], net=v["net"]) for k, v in R["bodies"].items()}
    ex = fam[t]["exact_blocks"]
    exf = fw[t]["exact_blocks"] if t in fw else None
    print(f"  {t:10s} exact spi {ex}/{nb}" + (f", fwd {exf}/{nb}" if exf is not None else "") +
          f"; V {R['V_x1_M']:.3f} M, pieces {R['pieces_x1_M']:.3f} M, links {R['links_kib']:.0f} KiB/blk; "
          f"removed {R['removed'][0]:.2f}, consumer {R['consumer_total'][0]:.2f} [{R['consumer_total'][1]:.2f}, {R['consumer_total'][2]:.2f}]")
    for k, v in R["bodies"].items():
        c, n = v["constructor_total"], v["net"]
        print(f"     {k:12s} constructor {c[0]:7.2f} [{c[1]:.2f}, {c[2]:.2f}]  net {n[0]:+8.2f} [{n[1]:+.2f}, {n[2]:+.2f}]")
json.dump(dict(label=lab, A=A, FW=fw, prices=out), open(f"out/price-spi-{lab}.json", "w"), indent=1)
