#!/usr/bin/env python3
"""Reproduce the summary tables for the post-lanes OpenCells vs Segmented crossover probe."""

import csv
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
CFGS = ["bidi-base", "lanes-base", "bidi-jcc", "lanes-jcc"]


def load_tsv(name: str) -> list[dict[str, str]]:
    """Read a tab-separated file beside this script into dict rows."""
    with (HERE / name).open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def main() -> None:
    """Print the warm, L3-cold, Wikidata tail, and adversarial sparse summary tables."""
    census = {(r["corpus"], int(r["bi"])): r for r in load_tsv("census.tsv")}
    diag = {(r["corpus"], int(r["bi"])): r for r in load_tsv("open_diag.tsv")}

    for label, fname in [
        ("CPU WARM (9 rounds)", "cpu_warm.tsv"),
        ("CPU L3-COLD (5 rounds)", "cpu_cold.tsv"),
    ]:
        rows = load_tsv(fname)
        data = {(r["profile"], r["corpus"], int(r["bi"])): r for r in rows}
        by_c: dict[str, list[int]] = defaultdict(list)
        for p, c, bi in data:
            if p == "bidi-base":
                by_c[c].append(bi)

        print(
            f"=== {label}: PER-CORPUS AGGREGATE (ForcedOpenCells / Segmented; <1.0 = Open faster) ==="
        )
        print(
            f"{'corpus':12s} {'blks':>4s} {'med_r/n':>7s} {'med_m/n':>7s} {'leng':>5s} {'ship':>5s} | "
            f"{'bidi-base':>9s} {'lane-base':>9s} | {'bidi-jcc':>9s} {'lane-jcc':>9s} | "
            f"{'lane/bid':>8s} | {'seg_j_ms':>8s} {'opn_j_ms':>8s}"
        )
        for c in sorted(
            by_c,
            key=lambda k: sorted(float(census[(k, b)]["m_over_n"]) for b in by_c[k])[
                len(by_c[k]) // 2
            ],
        ):
            bis = sorted(by_c[c])
            rns = sorted(float(census[(c, b)]["r_over_n"]) for b in bis)
            mns = sorted(float(census[(c, b)]["m_over_n"]) for b in bis)
            leng = sum(int(diag[(c, b)]["lanes_engaged"]) for b in bis if (c, b) in diag)
            ships = sum(int(census[(c, b)]["shipped_open"]) for b in bis)
            ratios = {}
            for cfg in CFGS:
                s = sum(int(data[(cfg, c, b)]["seg_med_ns"]) for b in bis)
                o = sum(int(data[(cfg, c, b)]["open_med_ns"]) for b in bis)
                ratios[cfg] = o / s
            sj = sum(int(data[("lanes-jcc", c, b)]["seg_med_ns"]) for b in bis) / 1e6
            oj = sum(int(data[("lanes-jcc", c, b)]["open_med_ns"]) for b in bis) / 1e6
            lb = ratios["lanes-jcc"] / ratios["bidi-jcc"]
            print(
                f"{c:12s} {len(bis):4d} {rns[len(rns) // 2]:7.3f} {mns[len(mns) // 2]:7.3f} {leng:5d} {ships:5d} | "
                f"{ratios['bidi-base']:9.4f} {ratios['lanes-base']:9.4f} | "
                f"{ratios['bidi-jcc']:9.4f} {ratios['lanes-jcc']:9.4f} | {lb:8.4f} | {sj:8.2f} {oj:8.2f}"
            )
        print()

    # Densest Wikidata blocks (m/n >= 0.20)
    warm = {(r["profile"], r["corpus"], int(r["bi"])): r for r in load_tsv("cpu_warm.tsv")}
    wk = sorted(
        [
            bi
            for (c, bi), r in census.items()
            if c == "wikidata" and int(r["n"]) >= 65536 and float(r["m_over_n"]) >= 0.20
        ],
        key=lambda bi: float(census[("wikidata", bi)]["m_over_n"]),
    )
    print(f"=== WIKIDATA DENSE TAIL (m/n >= 0.20, n={len(wk)}) ===")
    for cfg in CFGS:
        s = sum(int(warm[(cfg, "wikidata", bi)]["seg_med_ns"]) for bi in wk)
        o = sum(int(warm[(cfg, "wikidata", bi)]["open_med_ns"]) for bi in wk)
        faster = sum(1 for bi in wk if float(warm[(cfg, "wikidata", bi)]["ratio_med"]) < 1.0)
        print(f"  {cfg:10s}: agg={o / s:.4f}, faster={faster}/{len(wk)}")
    print()

    # Adversarial sparse blocks (r/n < 1/64 and period32k)
    adv_diag = {(r["corpus"], int(r["bi"])): r for r in load_tsv("open_diag_adv.tsv")}
    adv_warm = {(r["profile"], r["corpus"], int(r["bi"])): r for r in load_tsv("cpu_warm_adv.tsv")}
    print("=== ADVERSARIAL SPARSE BLOCKS (lanes-jcc warm + internal steps/rules) ===")
    print(
        f"{'corpus':12s} {'bi':>2s} {'r/n':>7s} {'m':>5s} {'strips':>6s} {'steps':>7s} {'rules':>7s} "
        f"{'sp':>2s} {'con_ms':>7s} {'wlk_ms':>7s} {'ratio_jcc':>9s}"
    )
    for (c, bi), r in sorted(adv_diag.items()):
        if c not in ("alt_runs", "period32k", "pattern", "period64", "period1024", "onebyte"):
            continue
        if bi > 2 and c in ("pattern", "period64", "period1024"):
            continue
        cr = census[(c, bi)]
        wrow = adv_warm.get(("lanes-jcc", c, bi)) or warm.get(("lanes-jcc", c, bi))
        ratio = float(wrow["ratio_med"]) if wrow else float("nan")
        print(
            f"{c:12s} {bi:2d} {float(cr['r_over_n']):7.5f} {int(r['m']):5d} {int(cr['strips']):6d} "
            f"{int(r['steps']):7d} {int(r['rules']):7d} {int(r['spiral']):2d} "
            f"{int(r['construct_ns']) / 1e6:7.3f} {int(r['walk_ns']) / 1e6:7.3f} {ratio:9.4f}"
        )


if __name__ == "__main__":
    main()
