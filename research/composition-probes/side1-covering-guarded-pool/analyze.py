"""Reproducible scorer for Track I, Track II (frozen), and Amendment 1 Rescue results."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent


def med(xs):
    """Return the median of a numeric sequence."""
    return statistics.median(xs)


def score_track1():
    """Score Track I 7-round paired acquisition and evaluation CPU ratios."""
    print("==================== TRACK I (Wikidata x1, 431 blocks, 7 rounds) ====================")
    rows = []
    in_c = False
    for line in (HERE / "track1_results.tsv").read_text(encoding="utf-8").splitlines():
        if line.startswith("# PART_C"):
            in_c = True
            continue
        if in_c and line and not line.startswith("round\t"):
            p = line.split("\t")
            rows.append(
                {
                    "round": int(p[0]),
                    "arm": f"{p[1]}_h{p[2]}",
                    "build_cpu": float(p[4]),
                    "eval_cpu": float(p[5]),
                    "total_cpu": float(p[6]),
                }
            )
    by_r = defaultdict(dict)
    for r in rows:
        by_r[r["round"]][r["arm"]] = r
    arms = [
        "Dense-HashMap_h8",
        "Open-Side1-Eq_h8",
        "Open-Side1-Cover_h8",
        "Open-Side1-InlineFirst_h8",
        "Open-Side1-Eq_h16",
        "Open-Side1-Cover_h16",
        "Open-Side1-InlineFirst_h16",
    ]
    for a in arms:
        b = [by_r[r][a]["build_cpu"] for r in sorted(by_r)]
        e = [by_r[r][a]["eval_cpu"] for r in sorted(by_r)]
        br = [
            by_r[r][a]["build_cpu"] / by_r[r]["Dense-HashMap_h8"]["build_cpu"] for r in sorted(by_r)
        ]
        er = [
            by_r[r][a]["eval_cpu"] / by_r[r]["Dense-HashMap_h8"]["eval_cpu"] for r in sorted(by_r)
        ]
        print(
            f"  {a:28s} build={med(b):8.2f} ms ({med(br):.4f} [{min(br):.4f},{max(br):.4f}]) "
            f"| eval={med(e):6.2f} ms ({med(er):.4f} [{min(er):.4f},{max(er):.4f}])"
        )


def score_suite(title, prefix, arms):
    """Score a Track II or Amendment 1 Rescue diag + seq + bz_w2 suite."""
    print(f"\n==================== {title} ====================")
    # Diag summary (round medians + quiet round)
    diag_path = HERE / f"{prefix}_diag.tsv"
    if diag_path.exists():
        by_arm = defaultdict(list)
        with open(diag_path, encoding="utf-8") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                by_arm[row["arm"]].append(row)
        print(
            "  -- Stage diag (quietest round where wall/cpu is closest to 1.0, plus 3-rep medians) --"
        )
        for a in arms:
            rs = by_arm[a]
            best = min(rs, key=lambda x: float(x["wall_ms"]) / max(float(x["cpu_ms"]), 1.0))
            med_cpu = med([float(x["cpu_ms"]) for x in rs])
            print(
                f"  {a:24s} med_cpu={med_cpu:7.1f} | quiet(r{best['round']}): "
                f"cpu={float(best['cpu_ms']):7.1f} ind={float(best['induce_ms']):6.1f} "
                f"wire={float(best['wire_ms']):5.1f} walk={float(best['walk_ms']):6.1f} "
                f"codes={best['max_codes']}/{best['mean_codes']} pool={best['max_pool_B']}/{best['mean_pool_B']}"
            )

    for route in ("seq", "bz_w2"):
        p = HERE / f"{prefix}_{route}.tsv"
        data = defaultdict(dict)
        with open(p, encoding="utf-8") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                data[int(row["round"])][row["arm"]] = {
                    "cpu": float(row["cpu_ms"]),
                    "wall": float(row["wall_ms"]),
                    "rss": int(row["vm_hwm_kib"]),
                }
        rounds = sorted(data)
        print(f"\n  -- {route} (7 paired shuffled rounds, Wikidata x4 = 838,800,784 B) --")
        for a in arms:
            cpus = [data[r][a]["cpu"] for r in rounds]
            walls = [data[r][a]["wall"] for r in rounds]
            rsss = [data[r][a]["rss"] for r in rounds]
            c_st = [data[r][a]["cpu"] / data[r]["Stock"]["cpu"] for r in rounds]
            w_st = [data[r][a]["wall"] / data[r]["Stock"]["wall"] for r in rounds]
            r_st = [data[r][a]["rss"] / data[r]["Stock"]["rss"] for r in rounds]
            c_ft = [data[r][a]["cpu"] / data[r]["Flat-Tour"]["cpu"] for r in rounds]
            r_ft = [data[r][a]["rss"] / data[r]["Flat-Tour"]["rss"] for r in rounds]
            cw = sum(1 for x in c_st if x < 1.0)
            ww = sum(1 for x in w_st if x < 1.0)
            ftw = sum(1 for x in c_ft if x < 1.0)
            print(
                f"  {a:24s} cpu={med(cpus):7.1f} vsStk={med(c_st):.4f}[{min(c_st):.4f},{max(c_st):.4f}]({cw}/7) "
                f"vsFT={med(c_ft):.4f}[{min(c_ft):.4f},{max(c_ft):.4f}]({ftw}/7) "
                f"| wall={med(walls):7.1f}({med(w_st):.4f},{ww}/7) "
                f"| rss={med(rsss) / 1024:5.1f}MiB(vsStk={med(r_st):.4f},vsFT={med(r_ft):.4f})"
            )


def main():
    """Run all Track I, Track II, and Amendment 1 Rescue analyses."""
    score_track1()
    score_suite(
        "TRACK II FROZEN PROTOCOL (7 ARMS)",
        "track2",
        [
            "Stock",
            "Flat-Lanes",
            "Side1-Eq-Lanes",
            "Side1-Cover-Lanes",
            "Side1-Cover-G32-Lanes",
            "Flat-Tour",
            "Side1-Cover-G32-Tour",
        ],
    )
    score_suite(
        "AMENDMENT 1 RESCUE (9 ARMS)",
        "rescue",
        [
            "Stock",
            "Flat-Lanes",
            "Flat-G32-Lanes",
            "Side1-Eq-G32-Lanes",
            "Side1-CoverFix-Lanes",
            "Flat-Tour",
            "Flat-G32-Tour",
            "Side1-Eq-G32-Tour",
            "Side1-CoverFix-G32-Tour",
        ],
    )


if __name__ == "__main__":
    main()
