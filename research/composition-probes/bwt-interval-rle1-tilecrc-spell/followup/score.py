"""Frozen statistical scorer for #3481 controlled follow-up.
Computes paired geometric means and two-sided 95% Student-t CIs on log ratios across
Experiment 1 (primary 10T fresh), Experiment 2 (system-time & topology attribution),
and Experiment 3 (guards), and evaluates the exact frozen gates in followup/PROTOCOL.md."""
import csv
import math
from pathlib import Path
import statistics

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"

# Two-sided 95% Student-t critical values for df = 1..15
T95 = {
    1: 12.7062047364,
    2: 4.3026527299,
    3: 3.1824463053,
    4: 2.7764451052,
    5: 2.5705818366,
    6: 2.4469118488,
    7: 2.3646242510,
    8: 2.3060041350,
    9: 2.2621571627,
    10: 2.2281388520,
    11: 2.2009851601,
}


def load(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def val(row, metric):
    if metric == "api_ms":
        return int(row["api_ns"]) / 1e6
    if metric == "wall_ms":
        return int(row["wall_ns"]) / 1e6
    if metric == "user_ms":
        return int(row["user_us"]) / 1e3
    if metric == "sys_ms":
        return int(row["system_us"]) / 1e3
    if metric == "cpu_ms":
        return (int(row["user_us"]) + int(row["system_us"])) / 1e3
    if metric == "api_cpu_ms":
        return (int(row["user"]) + int(row["system"])) * 10.0  # 100 Hz ticks -> ms
    if metric == "rss_mib":
        return int(row["rss_kib"]) / 1024.0
    if metric == "minor":
        return float(row["minor"])
    if metric == "vol":
        return float(row["voluntary"])
    if metric == "invol":
        return float(row["involuntary"])
    raise KeyError(metric)


def paired_ratio(rows, a, b, metric):
    by_r = {}
    for r in rows:
        by_r.setdefault(int(r["round"]), {})[r["arm"]] = r
    logs = []
    wins = 0
    for rnd in sorted(by_r):
        va = val(by_r[rnd][a], metric)
        vb = val(by_r[rnd][b], metric)
        if va <= 0 or vb <= 0:
            return None
        logs.append(math.log(va / vb))
        if va < vb:
            wins += 1
    n = len(logs)
    mean = sum(logs) / n
    sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1)) if n > 1 else 0.0
    half = T95[n - 1] * sd / math.sqrt(n) if n > 1 else 0.0
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half), wins, n


def medians(rows, arms):
    out = {}
    for a in arms:
        sub = [r for r in rows if r["arm"] == a]
        if not sub:
            continue
        out[a] = {
            m: statistics.median(val(r, m) for r in sub)
            for m in ("api_ms", "wall_ms", "user_ms", "sys_ms", "cpu_ms", "rss_mib", "minor", "vol", "invol")
        }
        out[a]["load1_max"] = max(float(r["load1"]) for r in sub)
        out[a]["nr_thr_med"] = statistics.median(int(r["nr_throttled"]) for r in sub)
    return out


def fmt_pair(res):
    if res is None:
        return "n/a"
    r, lo, hi, w, n = res
    return f"{r:.4f} [{lo:.4f}, {hi:.4f}] ({w}/{n})"


def main():
    lines = []
    p1 = load(RESULTS / "exp1_primary.tsv")
    arms1 = ("S", "B", "F", "Q", "Q2", "Q3")
    lines.append("=== EXPERIMENT 1: Primary Wikidata x4 (10T service_target, fresh demand-zero, 8 rounds) ===")
    m1 = medians(p1, arms1)
    lines.append(
        f"{'Arm':4s} {'API_ms':>8s} {'Wall_ms':>8s} {'User_ms':>8s} {'Sys_ms':>7s} "
        f"{'CPU_ms':>8s} {'RSS_MiB':>8s} {'Minor':>8s} {'Vol':>6s} {'Invol':>6s} {'LoadMax':>7s}"
    )
    for a in arms1:
        x = m1[a]
        lines.append(
            f"{a:4s} {x['api_ms']:8.1f} {x['wall_ms']:8.1f} {x['user_ms']:8.1f} {x['sys_ms']:7.1f} "
            f"{x['cpu_ms']:8.1f} {x['rss_mib']:8.1f} {x['minor']:8.0f} {x['vol']:6.0f} {x['invol']:6.0f} {x['load1_max']:7.2f}"
        )
    lines.append("")
    lines.append("Paired ratios (Exp 1):")
    pairs = [
        ("B", "S"), ("F", "S"), ("Q", "S"), ("Q2", "S"), ("Q3", "S"),
        ("Q2", "Q"), ("Q3", "Q"), ("Q3", "Q2"),
        ("Q2", "B"), ("Q3", "B"), ("Q2", "F"), ("Q3", "F"),
    ]
    for a, b in pairs:
        api = paired_ratio(p1, a, b, "api_ms")
        cpu = paired_ratio(p1, a, b, "cpu_ms")
        usr = paired_ratio(p1, a, b, "user_ms")
        sys_ = paired_ratio(p1, a, b, "sys_ms")
        lines.append(
            f"  {a:2s}/{b:2s}  API={fmt_pair(api)}  CPU={fmt_pair(cpu)}  User={fmt_pair(usr)}  Sys={fmt_pair(sys_)}"
        )

    p2 = load(RESULTS / "exp2_attribution.tsv")
    att_arms = ("S", "F", "Q", "Q2", "Q3")
    lines.append("\n=== EXPERIMENT 2: System-Time & Topology Attribution (Wikidata x4) ===")
    exp2_res = {}
    for mode in ("prefault10", "fresh4", "prefault1"):
        sub = [r for r in p2 if r["mode"] == mode]
        med = medians(sub, att_arms)
        lines.append(f"\n-- Mode: {mode} --")
        lines.append(
            f"{'Arm':4s} {'API_ms':>8s} {'User_ms':>8s} {'Sys_ms':>7s} {'CPU_ms':>8s} "
            f"{'RSS_MiB':>8s} {'Minor':>8s} {'Vol':>6s} {'Invol':>6s}"
        )
        for a in att_arms:
            x = med[a]
            lines.append(
                f"{a:4s} {x['api_ms']:8.1f} {x['user_ms']:8.1f} {x['sys_ms']:7.1f} {x['cpu_ms']:8.1f} "
                f"{x['rss_mib']:8.1f} {x['minor']:8.0f} {x['vol']:6.0f} {x['invol']:6.0f}"
            )
        for a in ("F", "Q", "Q2", "Q3"):
            api = paired_ratio(sub, a, "S", "api_ms")
            usr = paired_ratio(sub, a, "S", "user_ms")
            sys_ = paired_ratio(sub, a, "S", "sys_ms")
            exp2_res[(mode, a)] = api
            lines.append(f"  {a:2s}/S  API={fmt_pair(api)}  User={fmt_pair(usr)}  Sys={fmt_pair(sys_)}")
        for a in ("Q2", "Q3"):
            vs_f = paired_ratio(sub, a, "F", "api_ms")
            vs_q = paired_ratio(sub, a, "Q", "api_ms")
            lines.append(f"  {a:2s}/F  API={fmt_pair(vs_f)}   {a:2s}/Q  API={fmt_pair(vs_q)}")

    # First-touch cost decomposition: fresh 10T (Exp1) minus prefault 10T (Exp2a)
    lines.append("\n-- First-Touch Attribution (Exp1 10T_fresh median minus Exp2 10T_prefault median) --")
    m2pf10 = medians([r for r in p2 if r["mode"] == "prefault10"], att_arms)
    for a in att_arms:
        da = m1[a]["api_ms"] - m2pf10[a]["api_ms"]
        ds = m1[a]["sys_ms"] - m2pf10[a]["sys_ms"]
        du = m1[a]["user_ms"] - m2pf10[a]["user_ms"]
        df = m1[a]["minor"] - m2pf10[a]["minor"]
        lines.append(
            f"  {a:3s}: dAPI={da:+7.1f}ms  dUser={du:+7.1f}ms  dSys={ds:+7.1f}ms  dMinor={df:+8.0f}"
        )

    p3 = load(RESULTS / "exp3_guards.tsv")
    lines.append("\n=== EXPERIMENT 3: Guard Corpora (10T service_target, 3 rounds each) ===")
    guard_ok = {"Q2": True, "Q3": True}
    for case in ("text", "random", "records", "runs"):
        sub = [r for r in p3 if r["case"] == case]
        med = medians(sub, arms1)
        lines.append(f"\n-- Guard: {case} --")
        for a in arms1:
            x = med[a]
            if a == "S":
                lines.append(
                    f"  {a:3s}: API={x['api_ms']:7.2f}ms  CPU={x['cpu_ms']:7.2f}ms  RSS={x['rss_mib']:6.1f}MiB"
                )
            else:
                ra = paired_ratio(sub, a, "S", "api_ms")
                rc = paired_ratio(sub, a, "S", "cpu_ms")
                lines.append(
                    f"  {a:3s}: API={x['api_ms']:7.2f}ms ({fmt_pair(ra)})  "
                    f"CPU={x['cpu_ms']:7.2f}ms ({fmt_pair(rc)})  RSS={x['rss_mib']:6.1f}MiB"
                )
                if a in guard_ok and (ra[0] > 1.05 or rc[0] > 1.05):
                    guard_ok[a] = False

    lines.append("\n=== FROZEN PROTOCOL GATES (followup/PROTOCOL.md) ===")
    for cand in ("Q2", "Q3"):
        r_s = paired_ratio(p1, cand, "S", "api_ms")
        r_b = paired_ratio(p1, cand, "B", "api_ms")
        r_q = paired_ratio(p1, cand, "Q", "api_ms")
        r_f = paired_ratio(p1, cand, "F", "api_ms")
        c_s = paired_ratio(p1, cand, "S", "cpu_ms")
        c_q = paired_ratio(p1, cand, "Q", "cpu_ms")
        pf1 = exp2_res[("prefault1", cand)]
        f4 = exp2_res[("fresh4", cand)]
        pf10_f = paired_ratio([r for r in p2 if r["mode"] == "prefault10"], cand, "F", "api_ms")
        f4_f = paired_ratio([r for r in p2 if r["mode"] == "fresh4"], cand, "F", "api_ms")

        dev_checks = {
            "exp1_api_le_0.95": r_s[0] <= 0.95,
            "exp1_ci_hi_lt_1.00": r_s[2] < 1.00,
            "exp1_beats_B": r_b[0] < 1.00,
            "exp1_cpu_lt_1.00": c_s[0] < 1.00,
            "non_inferior_Q": (r_q[0] <= 1.00 or c_q[0] <= 1.00),
            "guards_le_1.05": guard_ok[cand],
        }
        dev_pass = all(dev_checks.values())
        i9_checks = {
            "develop_vm": dev_pass,
            "1T_prefault_lt_0.97": pf1[0] < 0.97,
            "4T_fresh_lt_0.97": f4[0] < 0.97,
            "competitive_F_or_safe_0.94": (
                r_f[0] < 1.00 or pf10_f[0] < 1.00 or f4_f[0] < 1.00 or r_s[0] <= 0.94
            ),
        }
        i9_pass = all(i9_checks.values())
        verdict = "EARNS-I9-PACKAGE" if i9_pass else ("DEVELOP-VM" if dev_pass else "HOLD")
        lines.append(f"  {cand}: {verdict}")
        lines.append(f"    DEVELOP-VM checks: {dev_checks}")
        lines.append(f"    EARNS-I9 checks  : {i9_checks}")

    text = "\n".join(lines) + "\n"
    (RESULTS / "score.txt").write_text(text)
    print(text, end="")


if __name__ == "__main__":
    main()
