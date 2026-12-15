"""Statistical analyzer for Experiments 1-3 of simd-cert-adaptive-two-lane-entropy."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

RES_DIR = Path(__file__).resolve().parent / "results"


def load_tsv(name):
    p = RES_DIR / name
    if not p.exists():
        return []
    with p.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(vals):
    return statistics.median(vals) if vals else 0.0


def paired_ratio(rows, key_fn, arm_a, arm_b, metric):
    by_key = defaultdict(dict)
    for r in rows:
        by_key[key_fn(r)][r["arm"]] = float(r[metric])
    ratios = []
    wins = 0
    for k, d in sorted(by_key.items()):
        if arm_a in d and arm_b in d and d[arm_b] > 0:
            ratio = d[arm_a] / d[arm_b]
            ratios.append(ratio)
            if d[arm_a] < d[arm_b]:
                wins += 1
    ratios.sort()
    if not ratios:
        return (0.0, 0.0, 0.0, 0, 0)
    lo = ratios[min(1, len(ratios) - 1)]
    hi = ratios[max(0, len(ratios) - 2)]
    return (med(ratios), lo, hi, wins, len(ratios))


def analyze_exp1():
    rows = load_tsv("exp1_discovery.tsv")
    if not rows:
        return
    print("## Experiment 1: Block-Boundary Discovery (M0..M4)\n")
    for mode in ["warm", "cold64"]:
        print(f"### Mode: {mode}")
        print("| Corpus | M0_pooled (ms / GB/s) | M1_f4_block (ms / GB/s) | M2_swar_2b (ms / GB/s) | M3_avx2_2b (ms / GB/s) | M4_avx2_3b (ms / GB/s) | M3/M0 speedup | M3/M1 speedup | Cold checks (M1/M3/M4) |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---|")
        for corpus in ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
            sub = [r for r in rows if r["mode"] == mode and r["corpus"] == corpus]
            if not sub:
                continue
            def stat(arm):
                a = [r for r in sub if r["arm"] == arm]
                return med([float(x["exec_ms"]) for x in a]), med([float(x["gb_s_exec"]) for x in a]), int(float(a[0]["cold_checks"])) if a else 0
            m0 = stat("M0_pooled")
            m1 = stat("M1_f4_block")
            m2 = stat("M2_swar_2b")
            m3 = stat("M3_avx2_2b")
            m4 = stat("M4_avx2_3b")
            sp0 = m0[0] / m3[0] if m3[0] > 0 else 0
            sp1 = m1[0] / m3[0] if m3[0] > 0 else 0
            print(
                f"| `{corpus}` | {m0[0]:.2f} / {m0[1]:.2f} | {m1[0]:.2f} / {m1[1]:.2f} | {m2[0]:.2f} / {m2[1]:.2f} | **{m3[0]:.2f} / {m3[1]:.2f}** | **{m4[0]:.2f} / {m4[1]:.2f}** | **{sp0:.2f}x** | **{sp1:.2f}x** | {m1[2]}/{m3[2]}/{m4[2]} |"
            )
        print()


def analyze_exp2():
    rows = load_tsv("exp2_entropy.tsv")
    if not rows:
        return
    print("## Experiment 2: Paid Full-Stream Entropy Acquisition (E0..E5)\n")
    print("| Corpus | E0_serial exec ms | E1_1L/E0 | E2_2L_all/E0 (wins) | **E3_2L_adapt7/E0 (wins)** | E4_2L_adapt6/E0 | E5_2L_adapt8/E0 | Disc ms (E3) | Pairs 2L (E3/E2) |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for corpus in ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        sub = [r for r in rows if r["corpus"] == corpus]
        if not sub:
            continue
        e0_ms = med([float(r["exec_ms"]) for r in sub if r["arm"] == "E0_serial"])
        r1 = paired_ratio(sub, lambda r: r["round"], "E1_cert_1l", "E0_serial", "exec_ms")
        r2 = paired_ratio(sub, lambda r: r["round"], "E2_cert_2l_all", "E0_serial", "exec_ms")
        r3 = paired_ratio(sub, lambda r: r["round"], "E3_cert_2l_adapt7", "E0_serial", "exec_ms")
        r4 = paired_ratio(sub, lambda r: r["round"], "E4_cert_2l_adapt6", "E0_serial", "exec_ms")
        r5 = paired_ratio(sub, lambda r: r["round"], "E5_cert_2l_adapt8", "E0_serial", "exec_ms")
        disc3 = med([float(r["disc_ms"]) for r in sub if r["arm"] == "E3_cert_2l_adapt7"])
        p3 = int(sub[[i for i, r in enumerate(sub) if r["arm"] == "E3_cert_2l_adapt7"][0]]["pairs2l"])
        p2 = int(sub[[i for i, r in enumerate(sub) if r["arm"] == "E2_cert_2l_all"][0]]["pairs2l"])
        print(
            f"| `{corpus}` | {e0_ms:.2f} | {r1[0]:.4f} | {r2[0]:.4f} ({r2[3]}/{r2[4]}) | **{r3[0]:.4f} [{r3[1]:.4f},{r3[2]:.4f}] ({r3[3]}/{r3[4]})** | {r4[0]:.4f} | {r5[0]:.4f} | {disc3:.2f} | {p3}/{p2} |"
        )
    print()


def analyze_exp3():
    rows = load_tsv("exp3_e2e.tsv")
    if not rows:
        return
    print("## Experiment 3: End-to-End Composed Decoders (BZ, BZ2L, P0, CP1, CP2)\n")
    for backend in ["stock", "ft"]:
        print(f"### Backend: {backend} (`wikidata_x4.bz2`)")
        print("| W | Arm | CPU ms (med) | CPU vs P0 (wins) | CPU vs BZ (wins) | Wall ms (med) | RSS MiB | RSS vs BZ | TTFC ms | Disc ms | WorkIdle ms | Pairs2L | Helped |")
        print("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for w in ["1", "2", "3", "8"]:
            sub = [r for r in rows if r["backend"] == backend and r["corpus"] == "wikidata_x4.bz2" and r["w"] == w]
            if not sub:
                continue
            bz_rss = med([float(r["rss_kib"]) for r in sub if r["arm"] == "BZ"])
            seen_arms = []
            for r in sub:
                if r["arm"] not in seen_arms:
                    seen_arms.append(r["arm"])
            for arm in seen_arms:
                a = [r for r in sub if r["arm"] == arm]
                cpu = med([float(r["ru_cpu_ms"]) for r in a])
                wall = med([float(r["wall_ms"]) for r in a])
                rss = med([float(r["rss_kib"]) for r in a])
                ttfc = med([float(r["ttfc_ms"]) for r in a])
                disc = med([float(r["disc_ms"]) for r in a])
                idle = med([float(r["work_idle_ms"]) for r in a])
                p2l = int(med([float(r["pairs2l"]) for r in a]))
                hlp = int(med([float(r["helped"]) for r in a]))
                rp0 = paired_ratio(sub, lambda r: r["round"], arm, "P0", "ru_cpu_ms")
                rbz = paired_ratio(sub, lambda r: r["round"], arm, "BZ", "ru_cpu_ms")
                rss_r = rss / bz_rss if bz_rss > 0 else 0
                print(
                    f"| {w} | `{arm}` | {cpu:.1f} | {rp0[0]:.4f} ({rp0[3]}/{rp0[4]}) | {rbz[0]:.4f} ({rbz[3]}/{rbz[4]}) | {wall:.1f} | {rss/1024:.1f} | {rss_r:.3f}x | {ttfc:.2f} | {disc:.2f} | {idle:.1f} | {p2l} | {hlp} |"
                )
        print()

    print("### Secondary Guard Corpora (`ft`, W=2)")
    print("| Corpus | Arm | CPU ms | CPU vs P0 | CPU vs BZ | Wall ms | RSS MiB | Pairs2L |")
    print("|---|---|---:|---:|---:|---:|---:|---:|")
    for corpus in ["text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        sub = [r for r in rows if r["backend"] == "ft" and r["corpus"] == corpus and r["w"] == "2"]
        if not sub:
            continue
        for arm in ["BZ", "BZ2L", "P0", "CP1", "CP2"]:
            a = [r for r in sub if r["arm"] == arm]
            if not a:
                continue
            cpu = med([float(r["ru_cpu_ms"]) for r in a])
            wall = med([float(r["wall_ms"]) for r in a])
            rss = med([float(r["rss_kib"]) for r in a])
            p2l = int(med([float(r["pairs2l"]) for r in a]))
            rp0 = paired_ratio(sub, lambda r: r["round"], arm, "P0", "ru_cpu_ms")
            rbz = paired_ratio(sub, lambda r: r["round"], arm, "BZ", "ru_cpu_ms")
            print(
                f"| `{corpus}` | `{arm}` | {cpu:.1f} | {rp0[0]:.4f} ({rp0[3]}/{rp0[4]}) | {rbz[0]:.4f} ({rbz[3]}/{rbz[4]}) | {wall:.1f} | {rss/1024:.1f} | {p2l} |"
            )
    print()


def analyze_exp1_r1():
    rows = load_tsv("exp1_r1_discovery.tsv")
    if not rows:
        return
    print("## Experiment 1-R1 (Attempt 2): Multi-Iteration Process-CPU Block-Boundary Discovery\n")
    for mode in ["warm", "cold64"]:
        print(f"### Mode: {mode} (net CPU = (arm_ru_cpu - M_noop_ru_cpu) / reps)")
        print("| Corpus | M0_pooled (ms / GB/s) | M0_inline (ms / GB/s) | M1_f4_block (ms / GB/s) | M2_swar_2b (ms / GB/s) | M3_avx2_2b (ms / GB/s) | M4_avx2_3b (ms / GB/s) | M3/M0_pooled | M3/M0_inl | M3/M1 |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for corpus in ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
            sub = [r for r in rows if r["mode"] == mode and r["corpus"] == corpus]
            if not sub:
                continue
            by_r = defaultdict(dict)
            nbytes = int(sub[0]["bytes"])
            reps = int(sub[0]["reps"])
            for r in sub:
                by_r[r["round"]][r["arm"]] = float(r["ru_cpu_ms"])
            def stat(arm):
                nets = []
                for rd, d in sorted(by_r.items()):
                    if arm in d and "M_noop" in d:
                        net_per_rep = max(1e-6, (d[arm] - d["M_noop"]) / reps)
                        nets.append(net_per_rep)
                m = med(nets)
                gbs = (nbytes / 1e6) / m if m > 0 else 0.0
                return m, gbs
            m0 = stat("M0_pooled")
            m0i = stat("M0_pooled_inline")
            m1 = stat("M1_f4_block")
            m2 = stat("M2_swar_2b")
            m3 = stat("M3_avx2_2b")
            m4 = stat("M4_avx2_3b")
            sp0 = m0[0] / m3[0] if m3[0] > 0 else 0
            sp0i = m0i[0] / m3[0] if m3[0] > 0 else 0
            sp1 = m1[0] / m3[0] if m3[0] > 0 else 0
            print(
                f"| `{corpus}` | {m0[0]:.2f} / {m0[1]:.2f} | {m0i[0]:.2f} / {m0i[1]:.2f} | {m1[0]:.2f} / {m1[1]:.2f} | {m2[0]:.2f} / {m2[1]:.2f} | **{m3[0]:.2f} / {m3[1]:.2f}** | **{m4[0]:.2f} / {m4[1]:.2f}** | **{sp0:.2f}x** | **{sp0i:.2f}x** | **{sp1:.2f}x** |"
            )
        print()


def analyze_exp2_r1():
    rows = load_tsv("exp2_r1_entropy.tsv")
    if not rows:
        return
    print("## Experiment 2-R1 (Attempt 2): Zero-Spill 2-Lane + Rolling Cross-Runt Pairing (E0..E6)\n")
    print("| Corpus | E0_serial exec ms | E1_1L/E0 | **E2_2l_all_r1/E0 (wins)** | E3_2l_adapt7_r1/E0 | **E6_2l_sel_r1/E0 (wins)** | Disc ms (E2) | Pairs 2L (E2/E6) |")
    print("|---|---:|---:|---:|---:|---:|---:|---|")
    for corpus in ["wikidata_x4.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        sub = [r for r in rows if r["corpus"] == corpus]
        if not sub:
            continue
        e0_ms = med([float(r["exec_ms"]) for r in sub if r["arm"] == "E0_serial"])
        r1 = paired_ratio(sub, lambda r: r["round"], "E1_cert_1l", "E0_serial", "exec_ms")
        r2 = paired_ratio(sub, lambda r: r["round"], "E2_2l_all_r1", "E0_serial", "exec_ms")
        r3 = paired_ratio(sub, lambda r: r["round"], "E3_2l_adapt7_r1", "E0_serial", "exec_ms")
        r6 = paired_ratio(sub, lambda r: r["round"], "E6_2l_sel_r1", "E0_serial", "exec_ms")
        disc2 = med([float(r["disc_ms"]) for r in sub if r["arm"] == "E2_2l_all_r1"])
        p2 = int(sub[[i for i, r in enumerate(sub) if r["arm"] == "E2_2l_all_r1"][0]]["pairs2l"])
        p6 = int(sub[[i for i, r in enumerate(sub) if r["arm"] == "E6_2l_sel_r1"][0]]["pairs2l"])
        print(
            f"| `{corpus}` | {e0_ms:.2f} | {r1[0]:.4f} | **{r2[0]:.4f} [{r2[1]:.4f},{r2[2]:.4f}] ({r2[3]}/{r2[4]})** | {r3[0]:.4f} | **{r6[0]:.4f} [{r6[1]:.4f},{r6[2]:.4f}] ({r6[3]}/{r6[4]})** | {disc2:.2f} | {p2}/{p6} |"
        )
    print()


def analyze_exp3_r1():
    rows = load_tsv("exp3_r1_e2e.tsv")
    if not rows:
        return
    print("## Experiment 3-R1 (Attempt 2): No-Extra-Scratch CertPool + Zero-Spill Paired 2L Workers (`ft`)\n")
    print("### Primary `wikidata_x4.bz2` (`ft`)")
    print("| W | Arm | CPU ms (med) | CPU vs P0 (wins) | CPU vs BZ (wins) | Wall ms (med) | RSS MiB | RSS vs P0 | TTFC ms | Disc ms | Pairs2L |")
    print("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for w in ["1", "2", "3", "8"]:
        sub = [r for r in rows if r["corpus"] == "wikidata_x4.bz2" and r["w"] == w]
        if not sub:
            continue
        p0_rss = med([float(r["rss_kib"]) for r in sub if r["arm"] == "P0"])
        for arm in ["BZ", "BZ_2W", "P0", "CP1_r1", "CP2_r1", "CP2_sel_r1"]:
            a = [r for r in sub if r["arm"] == arm]
            if not a:
                continue
            cpu = med([float(r["ru_cpu_ms"]) for r in a])
            wall = med([float(r["wall_ms"]) for r in a])
            rss = med([float(r["rss_kib"]) for r in a])
            ttfc = med([float(r["ttfc_ms"]) for r in a])
            disc = med([float(r["disc_ms"]) for r in a])
            p2l = int(med([float(r["pairs2l"]) for r in a]))
            rp0 = paired_ratio(sub, lambda r: r["round"], arm, "P0", "ru_cpu_ms")
            rbz = paired_ratio(sub, lambda r: r["round"], arm, "BZ", "ru_cpu_ms")
            rss_r = rss / p0_rss if p0_rss > 0 else 0
            print(
                f"| {w} | `{arm}` | {cpu:.1f} | {rp0[0]:.4f} ({rp0[3]}/{rp0[4]}) | {rbz[0]:.4f} ({rbz[3]}/{rbz[4]}) | {wall:.1f} | {rss/1024:.1f} | {rss_r:.3f}x | {ttfc:.2f} | {disc:.2f} | {p2l} |"
            )
    print()

    print("### Secondary Guard Corpora (`ft`, W=2)")
    print("| Corpus | Arm | CPU ms | CPU vs P0 (wins) | CPU vs BZ (wins) | Wall ms | RSS MiB | RSS vs P0 | Pairs2L |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for corpus in ["text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"]:
        sub = [r for r in rows if r["corpus"] == corpus and r["w"] == "2"]
        if not sub:
            continue
        p0_rss = med([float(r["rss_kib"]) for r in sub if r["arm"] == "P0"])
        for arm in ["BZ", "P0", "CP1_r1", "CP2_r1", "CP2_sel_r1"]:
            a = [r for r in sub if r["arm"] == arm]
            if not a:
                continue
            cpu = med([float(r["ru_cpu_ms"]) for r in a])
            wall = med([float(r["wall_ms"]) for r in a])
            rss = med([float(r["rss_kib"]) for r in a])
            p2l = int(med([float(r["pairs2l"]) for r in a]))
            rp0 = paired_ratio(sub, lambda r: r["round"], arm, "P0", "ru_cpu_ms")
            rbz = paired_ratio(sub, lambda r: r["round"], arm, "BZ", "ru_cpu_ms")
            rss_r = rss / p0_rss if p0_rss > 0 else 0
            print(
                f"| `{corpus}` | `{arm}` | {cpu:.1f} | {rp0[0]:.4f} ({rp0[3]}/{rp0[4]}) | {rbz[0]:.4f} ({rbz[3]}/{rbz[4]}) | {wall:.1f} | {rss/1024:.1f} | {rss_r:.3f}x | {p2l} |"
            )
    print()


if __name__ == "__main__":
    analyze_exp1()
    analyze_exp2()
    analyze_exp3()
    analyze_exp1_r1()
    analyze_exp2_r1()
    analyze_exp3_r1()
