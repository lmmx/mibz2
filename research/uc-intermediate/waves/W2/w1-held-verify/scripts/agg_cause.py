"""First-cause decomposition of the SPI constructor events (independent census, cells_by / fwd_by), pooled per r.
Checks that the decomposition sums to the totals and that the totals equal the earlier verified census.
usage: python3 agg_cause.py -> out/cause.txt"""
import json

CB = ["L-run start", "fragment boundary", "X-membership change", "arrival rank not +1"]
FB = ["psi-piece start", "step differs", "owner rank not +1", "prefix differs", "p adjacency"]
lines = []
for lab in ("x1-train", "x1-held"):
    A = [json.loads(l) for l in open(f"out/cause-{lab}.jsonl")]
    B = {d["id"]: d for d in map(json.loads, open(f"out/indep-{lab}.jsonl"))}
    assert len(A) == len(B)
    r = sum(d["r"] for d in A)
    lines.append(f"[{lab}] blocks {len(A)} r {r:,}")
    for t in ("comma", "colon", "commacolon", "quote", "punct"):
        for d in A:
            f, g = d[t], B[d["id"]][t]
            assert f["cells"] == g["cells"] and f["fwd_events"] == g["fwd_events"], (lab, d["id"], t)
            assert sum(f["cells_by"]) == f["cells"] - 1 and sum(f["fwd_by"]) == f["fwd_events"] - 1, (lab, d["id"], t)
        cb = [sum(d[t]["cells_by"][i] for d in A) / r for i in range(4)]
        fb = [sum(d[t]["fwd_by"][i] for d in A) / r for i in range(5)]
        c = sum(d[t]["cells"] for d in A) / r
        f = sum(d[t]["fwd_events"] for d in A) / r
        lines.append(f"  {t:10s} backward cells/r {c:.3f} = " + " + ".join(f"{v:.3f} {n}" for v, n in zip(cb, CB)))
        lines.append(f"  {'':10s} forward events/r {f:.3f} = " + " + ".join(f"{v:.3f} {n}" for v, n in zip(fb, FB)))
txt = "\n".join(lines)
print(txt)
open("out/cause.txt", "w").write(txt + "\n")
