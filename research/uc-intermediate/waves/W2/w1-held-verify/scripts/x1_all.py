"""Exact x1 totals (all 233 Open blocks, no scaling) of the SPI quantities, from the independent census, against the
W1 TRAIN-scaled x1 figures (x 2.0371 by Open visits). usage: python3 x1_all.py -> out/x1-all.txt"""
import json

R = [json.loads(l) for f in ("out/indep-x1-train.jsonl", "out/indep-x1-held.jsonl") for l in open(f)]
T = [json.loads(l) for l in open("out/indep-x1-train.jsonl")]
assert len(R) == 233 and len({d["id"] for d in R}) == 233
S = 26_567_581 / sum(d["m"] for d in T)
lines = [f"blocks {len(R)}; Open m {sum(d['m'] for d in R):,} (MODEL 26,567,581); r {sum(d['r'] for d in R):,}; "
         f"n {sum(d['n'] for d in R):,}; TRAIN scale {S:.4f}"]
for t, sep in [("comma", ","), ("colon", ":"), ("commacolon", ",:"), ("quote", '"'), ("punct", ",:{}[]")]:
    out = []
    for k in ("V", "p_self", "cells", "fwd_events", "trie_nodes", "Lam", "frag_distinct"):
        a = sum(d[t][k] for d in R); b = sum(d[t][k] for d in T) * S
        out.append(f"{k} {a/1e6:.3f} M (TRAIN-scaled {b/1e6:.3f}, {a/b-1:+.3f})")
    lines.append(f"[{sep}] " + "; ".join(out))
r_all = sum(d["r"] for d in R); r_tr = sum(d["r"] for d in T) * S
lines.append(f"r x1 {r_all/1e6:.3f} M (TRAIN-scaled {r_tr/1e6:.3f}, {r_all/r_tr-1:+.3f})")
txt = "\n".join(lines); print(txt); open("out/x1-all.txt", "w").write(txt + "\n")
