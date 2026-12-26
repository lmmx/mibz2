"""Pooled interval-maps invariants (I1-I4, I6) from the independent census (indep/*.jsonl) and, where present,
the inventor scripts' HELD outputs (spi/fwd jsonl: non-jumped events and exactness).

usage: python3 agg_im.py   (reads out/; writes out/im-verify.txt and out/im-verify.json)
Forecast under test (waves/W1/interval-maps.md s7, FROZEN): HELD ratios equal TRAIN ratios within +-5%.
Bands: rel = HELD/TRAIN - 1; 'confirmed' if |rel| <= 0.05."""
import json
import os

O = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "out")
TAGS = ["comma", "colon", "commacolon", "quote", "punct"]
SEP = {"comma": ",", "colon": ":", "commacolon": ",:", "quote": '"', "punct": ",:{}[]"}


def load(name):
    p = os.path.join(O, name)
    return [json.loads(l) for l in open(p)] if os.path.exists(p) else None


def pooled(rows):
    nb = len(rows)
    m = sum(d["m"] for d in rows); r = sum(d["r"] for d in rows); n = sum(d["n"] for d in rows)
    res = dict(blocks=nb, n=n, m=m, r=r, m_over_n=m / n, r_per_blk=r / nb,
               single_plain=sum(d["runs_single_plain"] for d in rows) / r,
               lit_law_exact=sum(d["lit_law"] == d["lit_bands"] for d in rows),
               lit_bands_per_blk=sum(d["lit_bands"] for d in rows) / nb,
               lit_over_m=sum(d["open"]["lit"] for d in rows) / m,
               open_pself_over_m=sum(d["open"]["p_self"] for d in rows) / m,
               open_D_per_blk=sum(d["open"]["D"] for d in rows) / nb,
               open_Lam_kib=sum(d["open"]["Lam"] for d in rows) / nb / 1024,
               T_equal=sum(bool(d["T_equal"]) for d in rows))
    for t in TAGS:
        F = [d[t] for d in rows]
        S = lambda k: sum(f[k] for f in F)
        res[t] = dict(V_over_m=S("V") / m, pself_over_m=S("p_self") / m, pieces_per_blk=S("p_self") / nb,
                      D_per_blk=S("D") / nb, Lam_kib=S("Lam") / nb / 1024, long_share=S("long") / S("V"),
                      links_kib=S("V") / nb * 4 / 1024, frag_over_r=S("frag_distinct") / r,
                      frag_per_lam=S("frag_distinct") / S("Lam"), cells_over_r=S("cells") / r,
                      cells_over_r_min=min(f["cells"] / d["r"] for f, d in zip(F, rows)),
                      fwd_over_r=S("fwd_events") / r, trie_over_r=S("trie_nodes") / r,
                      single_spi=S("runs_single_spi") / r, psi_single=S("psi_single_fwd") / r,
                      max_word=max(f["max_word"] for f in F))
    return res


def inv(prefix_spi, prefix_fwd, rows):
    """non-jumped events and exactness from the inventor's own scripts (HELD runs)"""
    r = {d["id"]: d["r"] for d in rows}
    out = {}
    for t in TAGS:
        s = load(f"{prefix_spi}-{t}.jsonl")
        if s:
            R = sum(r[d["id"]] for d in s)
            out.setdefault(t, {}).update(bwd_nonjumped_over_r=sum(d["cells"] - d["cells_jumped"] for d in s) / R,
                                         spi_exact=f"{sum(d['exact'] for d in s)}/{len(s)}",
                                         bwd_cells_over_r=sum(d["cells"] for d in s) / R)
        f = load(f"{prefix_fwd}-{t}.jsonl")
        if f:
            R = sum(r[d["id"]] for d in f)
            out.setdefault(t, {}).update(fwd_nonjumped_over_r=sum(d["fwd_events"] - d["fwd_jumped"] for d in f) / R,
                                         fwd_exact=f"{sum(d['exact'] for d in f)}/{len(f)}",
                                         fwd_events_over_r_inv=sum(d["fwd_events"] for d in f) / R)
    return out


W1 = "/home/user/mibz2/research/uc-intermediate/waves/W1/interval-maps/out"
splits = {}
for lab, fn in [("x1-train", "indep-x1-train.jsonl"), ("x1-held", "indep-x1-held.jsonl"),
                ("distinct-dev", "indep-distinct-dev.jsonl"), ("distinct-held", "indep-distinct-held.jsonl")]:
    rows = load(fn)
    if rows:
        splits[lab] = (rows, pooled(rows))
inventor = {}
if "x1-train" in splits:
    # TRAIN from the W1 inventor's own files (reproduced line for line on a 13-block sample)
    rows = splits["x1-train"][0]
    inventor["x1-train"] = {}
    for t in TAGS:
        s = [json.loads(l) for l in open(f"{W1}/spi-x1-train-{t}.jsonl")]
        R = sum(d["r"] for d in s)
        inventor["x1-train"][t] = dict(bwd_nonjumped_over_r=sum(d["cells"] - d["cells_jumped"] for d in s) / R,
                                       spi_exact=f"{sum(d['exact'] for d in s)}/{len(s)}")
        if os.path.exists(f"{W1}/fwd-x1-train-{t}.jsonl"):
            f = [json.loads(l) for l in open(f"{W1}/fwd-x1-train-{t}.jsonl")]
            inventor["x1-train"][t].update(fwd_nonjumped_over_r=sum(d["fwd_events"] - d["fwd_jumped"] for d in f) / R,
                                           fwd_exact=f"{sum(d['exact'] for d in f)}/{len(f)}")
for lab, sp, fw in [("x1-held", "spi-x1-held", "fwd-x1-held"), ("distinct-held", "spi-distinct-held", "fwd-distinct-held")]:
    if lab in splits:
        inventor[lab] = inv(sp, fw, splits[lab][0])

lines = []
P = lambda s: lines.append(s)
for lab, (rows, R) in splits.items():
    P(f"[{lab}] blocks {R['blocks']} n {R['n']:,} m {R['m']:,} (m/n {R['m_over_n']:.4f}) r {R['r']:,} ({R['r_per_blk']:,.0f}/blk) "
      f"T'==T {R['T_equal']}/{R['blocks']}  lit-law exact {R['lit_law_exact']}/{R['blocks']}")
base = splits.get("x1-train", (None, None))[1]
dev = splits.get("distinct-dev", (None, None))[1]


def row(name, get, ref, held, fmt="{:.4f}", band=0.05):
    a, b = get(ref), get(held)
    rel = b / a - 1 if a else float("nan")
    v = "confirmed" if abs(rel) <= band else "OUT-OF-BAND"
    return f"  {name:44s} ref {fmt.format(a):>9s}  test {fmt.format(b):>9s}  rel {rel:+.3f}  {v}", dict(name=name, ref=a, test=b, rel=rel, verdict=v)


table = {}
for lab, ref, reflab in [("x1-held", base, "x1-train"), ("distinct-held", base, "x1-train"), ("distinct-held", dev, "distinct-dev"),
                         ("distinct-dev", base, "x1-train")]:
    if lab not in splits or ref is None:
        continue
    H = splits[lab][1]
    key = f"{lab} vs {reflab}"
    P(f"\n== {key} (forecast: +-5%) ==")
    out = []
    specs = [("Open p_self/m (control)", lambda R: R["open_pself_over_m"]),
             ("Open lit/m", lambda R: R["lit_over_m"]),
             ("I4 single-run share (plain)", lambda R: R["single_plain"]),
             ("I4 single-run share (spi, ',')", lambda R: R["comma"]["single_spi"]),
             ("I4 single psi-piece share (fwd, ',')", lambda R: R["comma"]["psi_single"])]
    for t in TAGS:
        specs += [(f"I1 V/m {SEP[t]}", lambda R, t=t: R[t]["V_over_m"]),
                  (f"I1 pieces/m {SEP[t]}", lambda R, t=t: R[t]["pself_over_m"]),
                  (f"I1 links KiB/blk {SEP[t]}", lambda R, t=t: R[t]["links_kib"]),
                  (f"I1 Lambda KiB/blk {SEP[t]}", lambda R, t=t: R[t]["Lam_kib"]),
                  (f"I2 fragments/r {SEP[t]}", lambda R, t=t: R[t]["frag_over_r"]),
                  (f"I2 fragments per Lambda byte {SEP[t]}", lambda R, t=t: R[t]["frag_per_lam"]),
                  (f"I2 origin-tracked cells/r {SEP[t]}", lambda R, t=t: R[t]["cells_over_r"]),
                  (f"I2 min cells/r over blocks {SEP[t]}", lambda R, t=t: R[t]["cells_over_r_min"]),
                  (f"I3 forward events/r {SEP[t]}", lambda R, t=t: R[t]["fwd_over_r"]),
                  (f"I3 prefix-trie nodes/r {SEP[t]}", lambda R, t=t: R[t]["trie_over_r"])]
    for name, g in specs:
        s, d = row(name, g, ref, H)
        P(s); out.append(d)
    IR, IH = inventor.get(reflab, {}), inventor.get(lab, {})
    for t in TAGS:
        for k in ("bwd_nonjumped_over_r", "fwd_nonjumped_over_r"):
            if t in IR and t in IH and k in IR[t] and k in IH[t]:
                s, d = row(f"I4 {k} {SEP[t]} (inventor scripts)", lambda R: R[t][k], IR, IH)
                P(s); out.append(d)
        for k in ("spi_exact", "fwd_exact"):
            if t in IH and k in IH[t]:
                P(f"  exactness {k} {SEP[t]}: {IH[t][k]}"); out.append(dict(name=f"{k} {SEP[t]}", test=IH[t][k]))
    table[key] = out
P(f"\nlit-law (I6) exact blocks: " + ", ".join(f"{lab} {R['lit_law_exact']}/{R['blocks']}" for lab, (_, R) in splits.items()))
txt = "\n".join(lines)
print(txt)
open(os.path.join(O, "im-verify.txt"), "w").write(txt + "\n")
json.dump(dict(pooled={k: v[1] for k, v in splits.items()}, inventor=inventor, table=table),
          open(os.path.join(O, "im-verify.json"), "w"), indent=1)
