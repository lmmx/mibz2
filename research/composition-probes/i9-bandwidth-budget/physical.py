"""i9 sustainable-bandwidth calibration (decoder-composition--i9-bandwidth-budget): run and score.

    python3 physical.py run DIR      build bw.c, record the machine, run the frozen grid, score
    python3 physical.py score DIR    score DIR/runs.jsonl again (no measurement)

The grid, validity conditions, statistics and the rule are frozen in README.md before any i9 data.
Standard library only.
"""

import json
import math
import os
import platform
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

# ---- the frozen grid (README.md, "Grid")
MIB_PER_THREAD = 64
STREAM_GIB_PER_CELL = 4
CHASE_LOG2_ACCESSES = 21
ROUNDS = 7
SEED = 20261207
THREADS = [1, 2, 4, 6, 8, 10, 12, 16, 20]
KERNELS = [
    "read",
    "write",
    "ntwrite",
    "copy",
    "ntcopy",
    "memcpy",
    "chase1",
    "chase4",
    "chase16",
    "chase32",
]

# ---- the frozen reading (README.md, "Rule")
JUDGED_THREADS = [8, 10]
DECISION_THREADS = 10
SPREAD_MAX = 1.25
DESTINATION_S = 0.08388
DECODED_BYTES = 838_800_784
CURRENT_TRAFFIC_GB = 3.0  # the floor run's all-real decode (decoder-composition lead 7)
PREDICT_READ_GBPS = (30.0, 38.0)
PREDICT_NT_GAIN_MIN = 1.4
PREDICT_RANDOM_RATIO = (0.3, 0.6)
NT_LEVER_LO = 1.2
# no cell can exceed DRAM: dual-channel DDR4-2666 peaks at 42.7 GB/s (amendment 1, README.md)
PLAUSIBLE_MAX_GBPS = 50.0

# two-sided 95% t critical values by degrees of freedom
T95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    11: 2.201,
    12: 2.179,
    13: 2.160,
    14: 2.145,
    15: 2.131,
    19: 2.093,
    29: 2.045,
}


def t95(df):
    """Two-sided 95% t critical value (the next tabulated df down, so never too narrow)."""
    keys = [k for k in T95 if k <= df]
    return T95[max(keys)] if keys else float("inf")


def load(path):
    """Parse runs.jsonl; return the rows (malformed lines raise)."""
    rows = []
    for line in Path(path).read_text().splitlines():
        if line.strip():
            rows.append(json.loads(line))
    return rows


def roster_problems(rows):
    """Everything that keeps the roster from being exactly the frozen grid."""
    problems = []
    seen = {}
    for r in rows:
        key = (r["round"], r["kernel"], r["threads"])
        if key in seen:
            problems.append(f"duplicate cell {key}")
        seen[key] = r
        if (
            r["kernel"] not in KERNELS
            or r["threads"] not in THREADS
            or not 0 <= r["round"] < ROUNDS
        ):
            problems.append(f"cell outside the grid {key}")
        if not (r.get("seconds", 0) > 0 and r.get("logical_bytes", 0) > 0):
            problems.append(f"cell without time or bytes {key}")
    for rnd in range(ROUNDS):
        for k in KERNELS:
            for t in THREADS:
                if (rnd, k, t) not in seen:
                    problems.append(f"missing cell {(rnd, k, t)}")
    return problems


def gbps(r):
    return r["logical_bytes"] / r["seconds"] / 1e9


def cells(rows):
    """{(kernel, threads): {median, min, max, spread, n, by_round}} over logical GB/s."""
    out = {}
    for k in KERNELS:
        for t in THREADS:
            rs = [r for r in rows if r["kernel"] == k and r["threads"] == t]
            if not rs:
                continue
            v = [gbps(r) for r in rs]
            secs = [r["seconds"] / r["logical_bytes"] for r in rs]  # seconds per byte, size-free
            out[(k, t)] = {
                "median": statistics.median(v),
                "min": min(v),
                "max": max(v),
                "spread": max(secs) / min(secs),
                "n": len(v),
                "by_round": {r["round"]: gbps(r) for r in rs},
            }
    return out


def paired_ratio(c, num, den, t):
    """Geometric-mean paired ratio num/den at t threads over rounds, with its 95% t-interval."""
    a, b = c.get((num, t)), c.get((den, t))
    if not a or not b:
        return None
    rounds = sorted(set(a["by_round"]) & set(b["by_round"]))
    logs = [math.log(a["by_round"][r] / b["by_round"][r]) for r in rounds]
    if len(logs) < 2:
        return None
    m = statistics.mean(logs)
    h = t95(len(logs) - 1) * statistics.stdev(logs) / math.sqrt(len(logs))
    return {"ratio": math.exp(m), "lo": math.exp(m - h), "hi": math.exp(m + h), "n": len(logs)}


def score(rows, selftest_ok=True):
    """The frozen reading of one bundle's rows: a dict, and a list of report lines."""
    problems = roster_problems(rows)
    if not selftest_ok:
        problems.insert(0, "SELFTEST did not pass")
    c = cells(rows)
    void = [
        f"{k}@{t} spread {c[(k, t)]['spread']:.3f}"
        for k in KERNELS
        for t in JUDGED_THREADS
        if (k, t) in c and c[(k, t)]["spread"] > SPREAD_MAX
    ]
    implausible = [
        f"{k}@{t} {c[(k, t)]['max']:.1f} GB/s"
        for (k, t) in c
        if c[(k, t)]["max"] > PLAUSIBLE_MAX_GBPS
    ]
    problems += [f"above the DRAM peak (instrument defect): {x}" for x in implausible]
    valid = not problems and not void
    T = DECISION_THREADS

    def med(k, t=T):
        return c[(k, t)]["median"] if (k, t) in c else float("nan")

    read = med("read")
    nt = paired_ratio(c, "ntwrite", "write", T)
    ntc = paired_ratio(c, "ntcopy", "copy", T)
    rnd = paired_ratio(c, "chase32", "read", T)
    res = {
        "valid": valid,
        "problems": problems,
        "void_cells": void,
        "read_gbps_10t": read,
        "budget_gb_per_decode": {k: med(k) * DESTINATION_S for k in KERNELS if (k, T) in c},
        "best": {
            k: max(
                ((c[(k, t)]["median"], t) for t in THREADS if (k, t) in c),
                default=(float("nan"), 0),
            )
            for k in KERNELS
        },
        # one 838.8 MB output written once at each store kind's 10T rate; copies move it twice
        "output_floor_ms": {
            "write": DECODED_BYTES / (med("write") * 1e9) * 1e3,
            "ntwrite": DECODED_BYTES / (med("ntwrite") * 1e9) * 1e3,
            "copy": 2 * DECODED_BYTES / (med("copy") * 1e9) * 1e3,
            "ntcopy": 2 * DECODED_BYTES / (med("ntcopy") * 1e9) * 1e3,
            "memcpy": 2 * DECODED_BYTES / (med("memcpy") * 1e9) * 1e3,
        },
        "nt_gain": nt,
        "ntcopy_gain": ntc,
        "random_ratio": rnd,
    }
    # frozen consequences (README.md, "Rule"); reported only when the bundle is VALID
    res["q1_read_fits_current_traffic"] = read * DESTINATION_S >= CURRENT_TRAFFIC_GB
    res["q2_nt_lever"] = bool(nt and nt["lo"] > NT_LEVER_LO)
    res["predictions"] = {
        "read_in_band": PREDICT_READ_GBPS[0] <= read <= PREDICT_READ_GBPS[1],
        "nt_gain_at_least": bool(nt and nt["ratio"] >= PREDICT_NT_GAIN_MIN),
        "random_in_band": bool(
            rnd and PREDICT_RANDOM_RATIO[0] <= rnd["ratio"] <= PREDICT_RANDOM_RATIO[1]
        ),
    }
    return res, report(res, c)


def fmt_ratio(x):
    return "n/a" if not x else f"{x['ratio']:.3f} [{x['lo']:.3f}, {x['hi']:.3f}] (n={x['n']})"


def report(res, c):
    L = []
    L.append("i9 sustainable-bandwidth calibration (decoder-composition--i9-bandwidth-budget)")
    L.append(f"verdict: {'VALID' if res['valid'] else 'INVALID'}")
    for p in res["problems"][:20]:
        L.append(f"  roster: {p}")
    for v in res["void_cells"]:
        L.append(f"  void (spread > {SPREAD_MAX}): {v}")
    L.append("")
    L.append("logical GB/s, median [min..max] over rounds, spread = slowest/fastest round")
    L.append("kernel    " + "".join(f"{t:>9}T" for t in THREADS))
    for k in KERNELS:
        L.append(
            f"{k:<10}"
            + "".join(
                f"{c[(k, t)]['median']:>10.2f}" if (k, t) in c else f"{'-':>10}" for t in THREADS
            )
        )
    L.append("")
    L.append("spread at the judged thread counts")
    for k in KERNELS:
        L.append(
            f"  {k:<9}"
            + "  ".join(f"{t}T {c[(k, t)]['spread']:.3f}" for t in JUDGED_THREADS if (k, t) in c)
        )
    L.append("")
    L.append(
        f"Q1 read at 10T: {res['read_gbps_10t']:.2f} GB/s; x 83.88 ms = {res['read_gbps_10t'] * DESTINATION_S:.2f} GB per decode "
        f"(current all-real traffic ~{CURRENT_TRAFFIC_GB} GB fits: {res['q1_read_fits_current_traffic']})"
    )
    L.append(
        f"Q2 ntwrite/write at 10T (paired): {fmt_ratio(res['nt_gain'])}; ntcopy/copy: {fmt_ratio(res['ntcopy_gain'])}; "
        f"NT lever (lower bound > {NT_LEVER_LO}): {res['q2_nt_lever']}"
    )
    L.append(f"Q3 chase32/read at 10T (paired): {fmt_ratio(res['random_ratio'])}")
    L.append("")
    L.append(
        "budget at 83.88 ms, GB per decode at 10T: "
        + ", ".join(f"{k} {v:.2f}" for k, v in res["budget_gb_per_decode"].items())
    )
    L.append(
        "best thread count per kernel: "
        + ", ".join(f"{k} {v[0]:.2f}@{v[1]}T" for k, v in res["best"].items())
    )
    L.append(
        "838.8 MB output floor at 10T rates, ms: "
        + ", ".join(f"{k} {v:.1f}" for k, v in res["output_floor_ms"].items())
    )
    L.append(
        "predictions (frozen): " + ", ".join(f"{k} {v}" for k, v in res["predictions"].items())
    )
    return L


def findings_rows(res):
    """findings.tsv rows for the investigation record."""
    rows = [["quantity", "value", "lo", "hi", "note"]]
    rows.append(["read_gbps_10t", f"{res['read_gbps_10t']:.2f}", "", "", "median logical GB/s"])
    for k, v in res["budget_gb_per_decode"].items():
        rows.append([f"budget_gb_{k}_10t", f"{v:.3f}", "", "", "GB per decode at 83.88 ms"])
    for k, v in res["output_floor_ms"].items():
        rows.append(
            [f"output_floor_ms_{k}_10t", f"{v:.2f}", "", "", "838.8 MB output at this rate"]
        )
    for name in ("nt_gain", "ntcopy_gain", "random_ratio"):
        x = res[name]
        if x:
            rows.append(
                [
                    name,
                    f"{x['ratio']:.4f}",
                    f"{x['lo']:.4f}",
                    f"{x['hi']:.4f}",
                    "paired geometric mean, 95% t",
                ]
            )
    rows.append(["verdict", "VALID" if res["valid"] else "INVALID", "", "", ""])
    return rows


def sh(cmd, **kw):
    return subprocess.run(cmd, shell=True, text=True, capture_output=True, **kw).stdout


def run(out):
    out = Path(out)
    binary = out / "bw"
    subprocess.run(
        ["cc", "-O2", "-Wall", "-Wextra", "-pthread", "-o", str(binary), str(HERE / "bw.c")],
        check=True,
    )
    env = {
        "uname": platform.uname()._asdict(),
        "cc": sh("cc --version | head -1").strip(),
        "bw_sha256": sh(f"sha256sum {binary}").split()[0],
        "bw_c_sha256": sh(f"sha256sum {HERE / 'bw.c'}").split()[0],
        "lscpu": sh("lscpu"),
        "meminfo": sh("head -5 /proc/meminfo"),
        "thp": sh("cat /sys/kernel/mm/transparent_hugepage/enabled 2>/dev/null"),
        "governor": sh(
            "cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor 2>/dev/null | sort | uniq -c"
        ),
        "no_turbo": sh("cat /sys/devices/system/cpu/intel_pstate/no_turbo 2>/dev/null"),
        "loadavg_before": sh("cat /proc/loadavg"),
        "dimms": sh(
            "command -v dmidecode >/dev/null && dmidecode -t memory 2>/dev/null | grep -E 'Speed|Size' | sort | uniq -c"
        ),
        "grid": {
            "mib_per_thread": MIB_PER_THREAD,
            "stream_gib_per_cell": STREAM_GIB_PER_CELL,
            "chase_log2_accesses": CHASE_LOG2_ACCESSES,
            "rounds": ROUNDS,
            "seed": SEED,
            "threads": THREADS,
            "kernels": KERNELS,
        },
    }
    st = subprocess.run([str(binary), "SELFTEST"], text=True, capture_output=True)
    (out / "selftest.txt").write_text(st.stdout + st.stderr)
    print(st.stdout.strip())
    if st.returncode != 0 or "SELFTEST PASS" not in st.stdout:
        (out / "outcome.txt").write_text("INVALID: SELFTEST failed\n")
        return 1
    cmd = [
        str(binary),
        "RUN",
        str(MIB_PER_THREAD),
        str(STREAM_GIB_PER_CELL),
        str(CHASE_LOG2_ACCESSES),
        str(ROUNDS),
        str(SEED),
        ",".join(map(str, THREADS)),
        ",".join(KERNELS),
    ]
    env["command"] = cmd
    with open(out / "runs.jsonl", "w") as f:
        p = subprocess.run(cmd, stdout=f, stderr=subprocess.PIPE, text=True, timeout=3600)
    print(p.stderr.strip())
    env["loadavg_after"] = sh("cat /proc/loadavg")
    env["bw_exit"] = p.returncode
    (out / "env.json").write_text(json.dumps(env, indent=1) + "\n")
    if p.returncode != 0:
        (out / "outcome.txt").write_text(f"INVALID: bw exited {p.returncode}\n")
        return 1
    return score_dir(out)


def score_dir(out):
    out = Path(out)
    selftest_ok = (
        "SELFTEST PASS" in (out / "selftest.txt").read_text()
        if (out / "selftest.txt").exists()
        else False
    )
    res, lines = score(load(out / "runs.jsonl"), selftest_ok)
    (out / "report.txt").write_text("\n".join(lines) + "\n")
    (out / "score.json").write_text(json.dumps(res, indent=1, default=str) + "\n")
    (out / "findings.tsv").write_text("\n".join("\t".join(r) for r in findings_rows(res)) + "\n")
    print("\n".join(lines))
    (out / "outcome.txt").write_text(lines[1] + "\n")
    return 0  # the verdict is in outcome.txt; a completed reading is not a failed run


def main(argv):
    if len(argv) != 3 or argv[1] not in ("run", "score"):
        print(__doc__)
        return 2
    if not shutil.which("cc") and argv[1] == "run":
        print("cc not found")
        return 2
    return run(argv[2]) if argv[1] == "run" else score_dir(argv[2])


if __name__ == "__main__":
    sys.exit(main(sys.argv))
