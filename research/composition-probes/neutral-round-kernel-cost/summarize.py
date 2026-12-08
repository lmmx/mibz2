"""Summarise data/wiki_*.jsonl into findings.tsv (one row a configuration) and print it."""
import glob, gzip, json, statistics as st, sys
rows = []
for path in sorted(glob.glob("data/wiki_*.jsonl.gz")):
    B = [json.loads(l) for l in gzip.open(path, "rt")]
    ghz = st.median(b["ghz"] for b in B)
    r = sum(b["r"] for b in B); sd = sum(b["sum_d"] for b in B)
    K = sum(b["total_ns"] for b in B) * ghz            # kernel cycles, all rounds
    base = 1.279 * r * 24                                # sequential Rauzy steps, 24 cycles a step
    shipped = 1.812 * r * 24
    cyc_band = K / sd
    big = sum(b["big_ns"] for b in B) * ghz / sum(b["big_d"] for b in B)   # cycles a band in rounds with d >= r/2
    Rs = [b["R"] for b in B]
    t15 = sum(b["R"] * b["r"] for b in B) * big        # R x cost of a round at d = r
    rows.append(dict(
        config=f'{B[0]["policy"]}/tries{B[0]["tries"]}', blocks=len(B), ghz=round(ghz, 3),
        R_median=st.median(Rs), R_max=max(Rs), sum_d_over_r=round(sd / r, 3),
        max_d_over_r=round(max(b["max_d"] / b["r"] for b in B), 3), prods_over_r=round(sum(b["prods"] for b in B) / r, 3),
        block_rounds=sum(b["blocks"] for b in B), fallbacks=sum(b["fb"] for b in B),
        cycles_per_band_round=round(cyc_band, 1), cycles_per_band_big_rounds=round(big, 1),
        K_over_B_measured=round(K / base, 2), K_over_shipped=round(K / shipped, 2),
        T15_form_R_x_round_at_d_eq_r_over_B=round(t15 / base, 1),
        ten_workers_one_block_ideal_split_over_B=round(K / 10 / base, 2),
        break_even_cycles_per_band_round=round(base / sd, 2),
        init_cycles_per_run=round(sum(b["init_ns"] for b in B) * ghz / r, 1),
    ))
keys = list(rows[0])
with open("findings.tsv", "w") as f:
    f.write("\t".join(keys) + "\n")
    for x in rows:
        f.write("\t".join(str(x[k]) for k in keys) + "\n")
for k in keys:
    print(f"{k:44s}" + "".join(f"{str(x[k]):>16s}" for x in rows))
