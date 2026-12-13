#!/usr/bin/env python3
"""Summarise Wikidata 233-block and held-out fanout-B sweep TSV outputs."""
import csv
import sys
from pathlib import Path


def load_tsv(path: Path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def agg(rows, split_filter=None):
    if split_filter is not None:
        rows = [r for r in rows if r["split"] == split_filter]
    int_cols = [
        "n", "r", "cuts", "phases", "phases_k1", "phases_multi_rot", "ties",
        "closed_unmarked", "mark_stops", "front_wreads", "leaf_wreads",
        "int_wreads", "tot_wreads", "build_writes", "tie_maint_writes",
        "phase_maint_writes", "maint_writes", "tag_apply_writes",
        "tag_push_writes", "eager_slot_writes", "slp_concats", "slp_repeats",
        "writer_visits", "writer_dag_copies", "writer_rep_copies",
        "writer_bytes_copied",
    ]
    flt_cols = ["build_us", "induce_us", "write_us"]
    out = {"blocks": len(rows), "all_verified": all(r["verified"] == "true" for r in rows)}
    for c in int_cols:
        out[c] = sum(int(r[c]) for r in rows)
    for c in flt_cols:
        out[c] = sum(float(r[c]) for r in rows)
    out["max_kappa"] = max((int(r["max_kappa"]) for r in rows), default=0)
    out["max_height"] = max((int(r["max_height"]) for r in rows), default=0)
    return out


def fmt_ratio(a, b):
    return f"{a / b:.3f}x" if b else "n/a"


def main():
    data_dir = Path(sys.argv[1])
    elem_all = load_tsv(data_dir / "wikidata-elementary.tsv")
    b16_mt_all = load_tsv(data_dir / "wikidata-b16-mt.tsv")
    b16_ms_all = load_tsv(data_dir / "wikidata-b16-ms.tsv")
    tr_mt_all = load_tsv(data_dir / "wikidata-treap-mt.tsv")

    print("=== 233 REAL WIKIDATA BLOCKS (117 train + 116 heldout) ===")
    for split_name, sf in [("ALL-233", None), ("TRAIN-117", "train"), ("HELDOUT-116", "heldout")]:
        e = agg(elem_all, sf)
        b = agg(b16_mt_all, sf)
        m = agg(b16_ms_all, sf)
        t = agg(tr_mt_all, sf)
        strict_cuts = e["cuts"] - e["ties"]
        print(f"\n--- {split_name} (blocks={e['blocks']}, n={e['n']:,}, r={e['r']:,}) ---")
        print(
            f"All verified: elem={e['all_verified']} b16_mt={b['all_verified']} "
            f"b16_ms={m['all_verified']} treap_mt={t['all_verified']}"
        )
        print(
            f"Cuts={e['cuts']:,} | Ties={e['ties']:,} ({100*e['ties']/e['cuts']:.2f}% of cuts; r-blocks={e['r']-e['blocks']:,}) | "
            f"Strict={strict_cuts:,} ({100*strict_cuts/e['cuts']:.2f}%) | ClosedUnmarked={e['closed_unmarked']:,}"
        )
        print(
            f"Phases (mark-transparent): {b['phases']:,} ({100*b['phases_k1']/b['phases']:.2f}% k=1; "
            f"mean strict/phase={strict_cuts/b['phases']:.2f}; multi-rot kappa>=1: {b['phases_multi_rot']:,}, max_kappa={b['max_kappa']})"
        )
        print(
            f"Phases (mark-stopping):    {m['phases']:,} (+{m['phases']-b['phases']:,} extra phases, "
            f"true mark_stops={m['mark_stops']:,}, multi-rot={m['phases_multi_rot']:,})"
        )
        for name, a in [("elementary", e), ("b16_mt", b), ("b16_ms", m), ("treap_mt", t)]:
            search_wr = a["leaf_wreads"] + a["int_wreads"]
            tot_w = a["build_writes"] + a["maint_writes"] + a["tag_apply_writes"] + a["tag_push_writes"]
            if name == "elementary":
                tot_w = a["eager_slot_writes"]
            tot_ms = (a["build_us"] + a["induce_us"] + a["write_us"]) / 1000.0
            ind_ms = (a["build_us"] + a["induce_us"]) / 1000.0
            print(
                f"  {name:10s}: wreads(front={a['front_wreads']:,} leaf={a['leaf_wreads']:,} int={a['int_wreads']:,} "
                f"search={search_wr:,} [{fmt_ratio(search_wr, strict_cuts)} vs strict] tot={a['tot_wreads']:,} [{fmt_ratio(a['tot_wreads'], e['tot_wreads'])}]) | "
                f"writes(build={a['build_writes']:,} tie_maint={a['tie_maint_writes']:,} phase_maint={a['phase_maint_writes']:,} "
                f"tag_apply={a['tag_apply_writes']:,} tag_push={a['tag_push_writes']:,} eager_equiv={a['eager_slot_writes']:,} "
                f"ALL_W={tot_w:,} [{fmt_ratio(tot_w, e['eager_slot_writes'])}]) | "
                f"slp={a['slp_concats']+a['slp_repeats']:,} (rep={a['slp_repeats']:,}) h={a['max_height']} | "
                f"time(build+ind={ind_ms:.1f}ms write={a['write_us']/1000.0:.1f}ms tot={tot_ms:.1f}ms)"
            )

    print("\n=== HELD-OUT 116-BLOCK FANOUT-B SWEEP (mark-transparent + mark-stopping + treap + elementary) ===")
    sweep_files = [
        ("elementary", data_dir / "wikidata-elementary.tsv"),
        ("treap_mt", data_dir / "wikidata-treap-mt.tsv"),
        ("b4_mt", data_dir / "heldout-b4-mt.tsv"),
        ("b8_mt", data_dir / "heldout-b8-mt.tsv"),
        ("b16_mt", data_dir / "wikidata-b16-mt.tsv"),
        ("b32_mt", data_dir / "heldout-b32-mt.tsv"),
        ("b64_mt", data_dir / "heldout-b64-mt.tsv"),
        ("b16_ms", data_dir / "wikidata-b16-ms.tsv"),
    ]
    e_ho = agg(elem_all, "heldout")
    strict_ho = e_ho["cuts"] - e_ho["ties"]
    hdr = (
        f"{'mode':10s} {'h':>2s} {'front_wr':>10s} {'leaf_wr':>10s} {'int_wr':>10s} "
        f"{'srch_wr':>10s} {'srch/str':>8s} {'tot_wr':>10s} {'wr_x':>7s} "
        f"{'build_w':>10s} {'tie_mw':>11s} {'phs_mw':>11s} {'tag_w':>10s} "
        f"{'all_w':>11s} {'w_x':>7s} {'slp_n':>10s} {'ind_ms':>9s} {'wr_ms':>8s} {'tot_x':>7s} {'ok':>4s}"
    )
    print(hdr)
    e_tot_ms = (e_ho["build_us"] + e_ho["induce_us"] + e_ho["write_us"]) / 1000.0
    for name, path in sweep_files:
        a = agg(load_tsv(path), "heldout")
        srch = a["leaf_wreads"] + a["int_wreads"]
        tag_w = a["tag_apply_writes"] + a["tag_push_writes"]
        all_w = a["eager_slot_writes"] if name == "elementary" else (a["build_writes"] + a["maint_writes"] + tag_w)
        ind_ms = (a["build_us"] + a["induce_us"]) / 1000.0
        wr_ms = a["write_us"] / 1000.0
        tot_ms = ind_ms + wr_ms
        print(
            f"{name:10s} {a['max_height']:2d} {a['front_wreads']:10,d} {a['leaf_wreads']:10,d} {a['int_wreads']:10,d} "
            f"{srch:10,d} {srch/strict_ho:7.3f}x {a['tot_wreads']:10,d} {a['tot_wreads']/e_ho['tot_wreads']:6.3f}x "
            f"{a['build_writes']:10,d} {a['tie_maint_writes']:11,d} {a['phase_maint_writes']:11,d} {tag_w:10,d} "
            f"{all_w:11,d} {all_w/e_ho['eager_slot_writes']:6.2f}x {a['slp_concats']+a['slp_repeats']:10,d} "
            f"{ind_ms:9.1f} {wr_ms:8.1f} {tot_ms/e_tot_ms:6.2f}x {str(a['all_verified']):>4s}"
        )


if __name__ == "__main__":
    main()
