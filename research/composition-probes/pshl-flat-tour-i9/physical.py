"""Frozen PSHL Flat/Tour transfer diagnostic (`decoder-composition--pshl-flat-tour-i9`).

    python3 -B physical.py run OUT [--vm]   # build, verify, time, count; then score
    python3 -B physical.py score OUT        # the frozen rule, offline, from OUT's records

Every arm is the same driver on the same `src/`, the campaign's own overlay applied by
`build.py`. `S` is the stock whole-block pool (PSHL on today's decoder); `FT` the original
Flat x Tour reference; the rest are the campaigns' recommended compositions. The rule is in
README.md and in `score` below; `--vm` is the cloud screen: no host check, the primary cell
at four threads, fewer rounds, no IMC panel, never a physical verdict.
"""

import bz2
import hashlib
import json
import math
import os
import random
import shutil
import statistics
import subprocess as sp
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "pshl-flat-tour" / "bin"
BASE = "S"
REFERENCE = "FT"
CANDIDATES = ["OSF", "IFPT", "SLF", "CFPT", "CF", "G32"]
ARMS = [BASE, REFERENCE, *CANDIDATES]
WIKI = "corpora/wikidata.bz2"
CORPORA = {
    WIKI: "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2": "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2": "24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec",
    "research/pooled-division/corpora/random.bz2": "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",
    "research/pooled-division/corpora/records.bz2": "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b",
}
X4 = (838800784, 1724, 2207528678264994632)
# (name, corpus, copies, route); the first is primary
CELLS = [
    ("wiki_t10", WIKI, 4, "pool_t10"),
    ("wiki_t4", WIKI, 4, "pool_t4"),
    ("wiki_t20", WIKI, 4, "pool_t20"),
    ("text_t10", "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 1, "pool_t10"),
    ("runs_t10", "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", 32, "pool_t10"),
    ("random_t10", "research/pooled-division/corpora/random.bz2", 1, "pool_t10"),
    ("records_t10", "research/pooled-division/corpora/records.bz2", 1, "pool_t10"),
]
VM_CELLS = [("wiki_t4", WIKI, 4, "pool_t4"), ("text_t4", CELLS[3][1], 1, "pool_t4")]
ROUNDS, VM_ROUNDS, IMC_ROUNDS, IMC_PASSES = 12, 5, 3, 8
SEED = 20261213
EVENTS = ["uncore_imc/data_reads/", "uncore_imc/data_writes/"]
UNITS = {"": 64, "B": 1, "KiB": 1024, "MiB": 2**20, "GiB": 2**30}
DAMAGED = 24
CHILD_TIMEOUT = 300


def require(ok, what):
    """Raise ValueError(what) unless ok."""
    if not ok:
        raise ValueError(what)


def sha(b):
    """Lowercase hex SHA-256 of bytes."""
    return hashlib.sha256(b).hexdigest()


def temperature():
    """The hottest package temperature in degrees C, or None if unreadable."""
    vals = []
    for d in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (d / "name").read_text().strip() != "coretemp":
                continue
            for lab in d.glob("temp*_label"):
                if lab.read_text().startswith("Package"):
                    vals.append(int((d / lab.name.replace("_label", "_input")).read_text()) / 1000)
        except (OSError, ValueError):
            continue
    return max(vals, default=None)


def host(vm):
    """The host, toolchain and checkout record this run is bound to."""
    out = lambda *c: sp.run(c, capture_output=True, text=True, cwd=ROOT).stdout.strip()  # noqa: E731
    cpu = Path("/proc/cpuinfo").read_text()
    pick = lambda k: next(
        (l.split(":", 1)[1].strip() for l in cpu.splitlines() if l.startswith(k)), ""
    )  # noqa: E731,E741
    return {
        "vm": vm,
        "model": pick("model name"),
        "vendor": pick("vendor_id"),
        "cpus": sorted(os.sched_getaffinity(0)),
        "rust": out("rustc", "--version"),
        "pin": out("git", "rev-parse", "HEAD"),
        "dirty": bool(out("git", "status", "--porcelain", "--untracked-files=no")),
        "start": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }


def check_host(h):
    """Refuse any host but the clean registered i9 (skipped for the cloud screen)."""
    if h["vm"]:
        return
    require("i9-10900K" in h["model"] and h["vendor"] == "GenuineIntel", "processor")
    require(h["rust"].startswith("rustc 1.99.1 "), "toolchain")
    require(len(set(h["cpus"])) == 20, "affinity")
    require(not h["dirty"], "dirty checkout")
    require(len(h["pin"]) == 40, "pin")


def child(arm, corpus, copies, route, passes, raw=None):
    """One fresh process; returns (stdout lines, exit code, child CPU seconds from wait4)."""
    cmd = [str(BIN / arm), str(ROOT / corpus), str(copies), route, str(passes)]
    if raw:
        cmd.append(str(raw))
    p = sp.Popen(cmd, stdout=sp.PIPE, stderr=sp.PIPE, text=True, cwd=ROOT)
    deadline = time.monotonic() + CHILD_TIMEOUT
    while True:
        pid, status, ru = os.wait4(p.pid, os.WNOHANG)
        if pid:
            break
        if time.monotonic() > deadline:
            p.kill()
            p.wait()
            raise ValueError(f"{arm} {route} timed out")
        time.sleep(0.002)
    out, err = p.stdout.read(), p.stderr.read()
    p.returncode = os.waitstatus_to_exitcode(status)
    return out.splitlines(), p.returncode, ru.ru_utime + ru.ru_stime, err


def parse_passes(lines):
    """The driver's pass rows and its VmHWM from its stdout lines."""
    rows = []
    for ln in lines:
        f = ln.split()
        if f and f[0] == "pass":
            rows.append(
                dict(
                    zip(
                        ("i", "ns", "ticks", "bytes", "blocks", "fold", "fallback"), map(int, f[1:])
                    )
                )
            )
    hwm = [int(ln.split()[1]) for ln in lines if ln.startswith("hwm_kb ")]
    require(len(hwm) == 1, "missing hwm")
    return rows, hwm[0]


def damaged_inputs(out):
    """Deterministic truncations and payload bit flips of text x1 and Wikidata's first stream.

    Damaged BWT columns so reach every arm's inversion; S's reply is the reference.
    """
    rng = random.Random(SEED)
    srcs = [
        (ROOT / CELLS[3][1]).read_bytes(),
        (ROOT / WIKI).read_bytes()[:968019],  # w00, one whole stream (bench/wikidata.json)
    ]
    paths = []
    d = out / "damaged"
    d.mkdir(exist_ok=True)
    for i in range(DAMAGED):
        b = bytearray(srcs[i % 2])
        if i % 3 == 0:
            b = b[: rng.randrange(14, len(b))]
        else:
            for _ in range(1 + i % 4):
                bit = rng.randrange(32 * 8, len(b) * 8)
                b[bit // 8] ^= 1 << (bit % 8)
        p = d / f"d{i:02d}.bz2"
        p.write_bytes(bytes(b))
        paths.append(p.relative_to(ROOT) if p.is_relative_to(ROOT) else p)
    return paths


def verify(out, vm, log):
    """Byte exactness against libbzip2 and damaged-input parity with S.

    An arm that fails is disqualified (logged, never timed); S failing, or a missing corpus,
    voids the run.
    """
    raws = {}
    for c, want in CORPORA.items():
        data = (ROOT / c).read_bytes()
        require(sha(data) == want, f"corpus {c}")
        r = out / ("raw-" + Path(c).stem)
        r.write_bytes(bz2.decompress(data))
        raws[c] = r
    route = "pool_t4" if vm else "pool_t10"
    cells = [(WIKI, 4, route), (WIKI, 1, "seq")] + [(c, 1, route) for c in CORPORA if c != WIKI]
    bad = {}
    for arm in ARMS:
        for corpus, copies, rt in cells:
            lines, rc, _, err = child(arm, corpus, copies, rt, 1, raws[corpus])
            rows = parse_passes(lines)[0] if rc == 0 else []
            ok = rc == 0 and len(rows) == 1 and rows[0]["fallback"] == 0
            log(
                {
                    "kind": "exact",
                    "arm": arm,
                    "corpus": corpus,
                    "copies": copies,
                    "route": rt,
                    "ok": ok,
                    "rc": rc,
                    "err": err[-400:],
                    **(rows[0] if rows else {}),
                }
            )
            if not ok:
                bad.setdefault(arm, []).append(f"exact {Path(corpus).stem} {rt}")
    for p in damaged_inputs(out):
        for rt in ("seq", "pool_t4"):
            replies = {}
            for arm in ARMS:
                lines, rc, _, err = child(arm, p, 1, rt, 1)
                keep = [ln for ln in lines if not ln.startswith(("hwm_kb", "pass"))]
                keep += [" ".join(ln.split()[4:]) for ln in lines if ln.startswith("pass")]
                replies[arm] = (rc, keep, "panicked" in err)
            ref = replies[BASE]
            require(not ref[2], f"stock panicked on {p}")
            for arm, rep in replies.items():
                if rep != ref:
                    bad.setdefault(arm, []).append(f"damaged {p.name} {rt}")
            log(
                {
                    "kind": "damaged",
                    "input": p.name,
                    "route": rt,
                    "rc": ref[0],
                    "reply": ref[1],
                    "differ": sorted(a for a, rep in replies.items() if rep != ref),
                    "replies": {a: list(rep) for a, rep in replies.items() if rep != ref},
                }
            )
    require(BASE not in bad, f"stock failed verification {bad.get(BASE)}")
    for arm, what in bad.items():
        log({"kind": "disqualified", "arm": arm, "what": what})
    return set(bad)


def timed(cells, rounds, log, arms_ok):
    """Paired rounds: each cell and arm order shuffled per round, one fresh child each."""
    for r in range(1, rounds + 1):
        rng = random.Random(SEED + r)
        order = cells[:]
        rng.shuffle(order)
        for name, corpus, copies, route in order:
            arms = ARMS[:]
            rng.shuffle(arms)
            for arm in arms:
                if arm not in arms_ok:
                    continue
                t0 = temperature()
                lines, rc, cpu, err = child(arm, corpus, copies, route, 2)
                require(rc == 0, f"timed {arm} {name}: exit {rc} {err[-300:]}")
                rows, hwm = parse_passes(lines)
                require(len(rows) == 2, "passes")
                x = rows[1]
                log(
                    {
                        "kind": "timed",
                        "round": r,
                        "cell": name,
                        "arm": arm,
                        "ns": x["ns"],
                        "ticks": x["ticks"],
                        "child_cpu_s": cpu,
                        "hwm_kb": hwm,
                        "bytes": x["bytes"],
                        "blocks": x["blocks"],
                        "fold": x["fold"],
                        "fallback": x["fallback"],
                        "warm_fold": rows[0]["fold"],
                        "temp": t0,
                    }
                )


def parse_imc(text):
    """Total memory-controller bytes from perf's CSV output."""
    counts = {}
    for line in text.splitlines():
        f = [s.strip() for s in line.split(",")]
        if len(f) < 5 or f[2] not in EVENTS:
            continue
        require(f[1] in UNITS and float(f[4]) == 100, "IMC fields or multiplexing")
        counts[f[2]] = counts.get(f[2], 0.0) + float(f[0]) * UNITS[f[1]]
    require(set(counts) == set(EVENTS), "missing IMC counters")
    return sum(counts.values())


def perf_wrap(cmd):
    """Run a command under system-wide IMC counting; return (seconds, result)."""
    t0 = time.monotonic()
    p = sp.run(
        ["perf", "stat", "-a", "-x,", "-e", ",".join(EVENTS), "--", *cmd],
        capture_output=True,
        text=True,
        cwd=ROOT,
        timeout=CHILD_TIMEOUT,
    )
    return time.monotonic() - t0, p


def imc(log, arms_ok):
    """Whole-machine memory-controller bytes per decode, idle-corrected.

    Each reading is one child of one warm and IMC_PASSES timed passes on the primary cell,
    beside an idle reading of its own.
    """
    name, corpus, copies, route = CELLS[0]
    for r in range(1, IMC_ROUNDS + 1):
        arms = ARMS[:]
        random.Random(SEED + 100 + r).shuffle(arms)
        for arm in arms:
            if arm not in arms_ok:
                continue
            idle_s, idle = perf_wrap(["sleep", "0.5"])
            require(idle.returncode == 0, "perf idle")
            busy_s, busy = perf_wrap(
                [str(BIN / arm), str(ROOT / corpus), str(copies), route, str(IMC_PASSES + 1)]
            )
            require(busy.returncode == 0, f"perf busy {arm}")
            rows, _ = parse_passes(busy.stdout.splitlines())
            require(
                len(rows) == IMC_PASSES + 1
                and all((x["bytes"], x["blocks"], x["fold"]) == X4 for x in rows),
                "IMC parity",
            )
            rate = parse_imc(idle.stderr) / idle_s
            total = parse_imc(busy.stderr) - rate * busy_s
            log(
                {
                    "kind": "imc",
                    "round": r,
                    "arm": arm,
                    "busy_s": busy_s,
                    "idle_s": idle_s,
                    "bytes_per_decode": total / (IMC_PASSES + 1),
                    "decode_ns": [x["ns"] for x in rows],
                }
            )


def run(out, vm):
    """Build, verify, time and count, then score."""
    out.mkdir(parents=True, exist_ok=True)
    h = host(vm)
    check_host(h)
    recs = out / "records.jsonl"
    fh = recs.open("w")

    def log(x):
        fh.write(json.dumps(x) + "\n")
        fh.flush()

    built = sp.run(
        [sys.executable, "-B", str(HERE / "build.py"), *ARMS],
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    (out / "build.log").write_text(built.stdout + built.stderr)
    require(built.returncode == 0, "build")
    h["binaries"] = {a: sha((BIN / a).read_bytes()) for a in ARMS}
    require(len(set(h["binaries"].values())) == len(ARMS), "arms must differ")
    (out / "host.json").write_text(json.dumps(h, indent=1))
    bad = verify(out, vm, log)
    arms_ok = [a for a in ARMS if a not in bad]
    timed(VM_CELLS if vm else CELLS, VM_ROUNDS if vm else ROUNDS, log, arms_ok)
    if not vm:
        imc(log, arms_ok)
    fh.close()
    for p in out.glob("raw-*"):
        p.unlink()
    shutil.rmtree(out / "damaged", ignore_errors=True)
    score(out)


def paired(rows, cell, arm, ref, key):
    """Per-round ratios of key, arm against ref, within one cell."""
    by = {}
    for x in rows:
        if x["cell"] == cell:
            by[(x["round"], x["arm"])] = x[key]
    rounds = sorted({r for r, _ in by})
    return [by[(r, arm)] / by[(r, ref)] for r in rounds if (r, arm) in by and (r, ref) in by]


def geo_ci(ratios):
    """Geometric mean of ratios and its 95% t-interval."""
    t975 = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179]
    logs = [math.log(r) for r in ratios]
    m = statistics.fmean(logs)
    h = t975[min(len(logs) - 1, len(t975)) - 1] * statistics.stdev(logs) / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - h), math.exp(m + h)


def f4(x):
    """Four decimals, or n/a."""
    return "n/a" if x is None else f"{x:.4f}"


def score(out):
    """The frozen rule (README, Decision rule). Writes outcome.txt and summary.json."""
    h = json.loads((out / "host.json").read_text())
    recs = [json.loads(ln) for ln in (out / "records.jsonl").read_text().splitlines() if ln.strip()]
    vm = h["vm"]
    cells = VM_CELLS if vm else CELLS
    rounds = VM_ROUNDS if vm else ROUNDS
    lines, void = [], []
    timed_rows = [x for x in recs if x["kind"] == "timed"]
    dq = {x["arm"]: x["what"] for x in recs if x["kind"] == "disqualified"}
    ok_arms = [a for a in ARMS if a not in dq]
    want = {(r, c[0], a) for r in range(1, rounds + 1) for c in cells for a in ok_arms}
    got = {(x["round"], x["cell"], x["arm"]) for x in timed_rows}
    if got != want or len(timed_rows) != len(want):
        void.append("incomplete timed grid")
    exact = {(x["arm"], x["corpus"], x["route"]) for x in recs if x["kind"] == "exact"}
    if BASE in dq or len(exact) != len(ARMS) * (len(CORPORA) + 1):
        void.append("incomplete exactness")
    if sum(x["kind"] == "damaged" for x in recs) != 2 * DAMAGED:
        void.append("incomplete damaged parity")
    ref_fold = {}
    for x in timed_rows:
        if x["fallback"]:
            void.append(f"pool fallback {x['arm']} {x['cell']}")
        if x["fold"] != x["warm_fold"]:
            void.append(f"fold drift {x['arm']} {x['cell']}")
        key = x["cell"]
        ref_fold.setdefault(key, (x["bytes"], x["blocks"], x["fold"]))
        if ref_fold[key] != (x["bytes"], x["blocks"], x["fold"]):
            void.append(f"output differs {x['arm']} {x['cell']}")
        if x["cell"].startswith("wiki") and (x["bytes"], x["blocks"], x["fold"]) != X4:
            void.append(f"x4 parity {x['arm']} {x['cell']}")
    primary = cells[0][0]
    if not vm:
        temps = {
            a: [x["temp"] for x in timed_rows if x["arm"] == a and x["cell"] == primary]
            for a in ok_arms
        }
        if any(t is None for v in temps.values() for t in v):
            void.append("unreadable package temperature")
        else:
            base_t = statistics.median(temps[BASE])
            for a in ok_arms:
                if abs(statistics.median(temps[a]) - base_t) > 5:
                    void.append(f"temperature {a}")
    imc_rows = [x for x in recs if x["kind"] == "imc"]
    imc_med = {}
    if not vm:
        if len(imc_rows) != IMC_ROUNDS * len(ok_arms):
            void.append("incomplete IMC panel")
        for a in ok_arms:
            v = [x["bytes_per_decode"] for x in imc_rows if x["arm"] == a]
            imc_med[a] = statistics.median(v) if v else float("nan")
    summary = {"vm": vm, "pin": h["pin"], "void": sorted(set(void)), "disqualified": dq, "arms": {}}
    med = lambda c, a, k: statistics.median(
        [x[k] for x in timed_rows if x["cell"] == c and x["arm"] == a]
    )  # noqa: E731

    def ratio(n, a, key):
        """Median paired ratio, or None where the cell is too short for its counter."""
        if a == BASE:
            return 1
        if not n.startswith("wiki") or not all(x[key] > 0 for x in timed_rows if x["cell"] == n):
            return None
        return statistics.median(paired(timed_rows, n, a, BASE, key))

    for a in ok_arms:
        s = {}
        for c in cells:
            n = c[0]
            w = geo_ci(paired(timed_rows, n, a, BASE, "ns")) if a != BASE else (1, 1, 1)
            s[n] = {
                "wall_ms": med(n, a, "ns") / 1e6,
                "wall_ratio": w,
                "ticks_ratio": ratio(n, a, "ticks"),
                "cpu_ratio": ratio(n, a, "child_cpu_s"),
                "hwm_ratio": ratio(n, a, "hwm_kb"),
                "hwm_mib": med(n, a, "hwm_kb") / 1024,
                "wins": sum(r < 1 for r in paired(timed_rows, n, a, BASE, "ns"))
                if a != BASE
                else None,
            }
        if not vm:
            s["imc_gb"] = imc_med[a] / 1e9
            s["imc_ratio"] = imc_med[a] / imc_med[BASE]
        summary["arms"][a] = s
    verdicts = {}
    for a in [REFERENCE, *CANDIDATES]:
        if a in dq:
            verdicts[a] = "DISQUALIFIED"
            continue
        s = summary["arms"][a]
        g, lo, hi = s[primary]["wall_ratio"]
        costs = []
        if s[primary]["ticks_ratio"] is None or s[primary]["hwm_ratio"] is None:
            void.append("primary counters unreadable")
        elif s[primary]["ticks_ratio"] > 1.0 or s[primary]["cpu_ratio"] > 1.0:
            costs.append("cpu")
        if s[primary]["hwm_ratio"] is not None and s[primary]["hwm_ratio"] > 1.02:
            costs.append("rss")
        if not vm and s["imc_ratio"] > 1.02:
            costs.append("imc")
        for c in cells[1:]:
            # a cost needs both: the point estimate past tolerance and the interval above 1
            lim = 1.0 if c[0].startswith("wiki") else 1.02
            cg, clo, _ = s[c[0]]["wall_ratio"]
            if cg > lim and clo > 1.0:
                costs.append(c[0])
        if hi < 1:
            v = "PAID-WIN" if not costs else "WIN-WITH-COST(" + ",".join(costs) + ")"
        elif lo > 1:
            v = "PAID-LOSS"
        else:
            v = "UNRESOLVED"
        verdicts[a] = v
    winners = [a for a in CANDIDATES if verdicts[a] == "PAID-WIN"]
    leader = min(winners, key=lambda a: summary["arms"][a][primary]["wall_ms"]) if winners else None
    overlap = {}
    for a in winners:
        if a != leader:
            g, lo, hi = geo_ci(paired(timed_rows, primary, a, leader, "ns"))
            overlap[a] = (
                "BEHIND-LEADER" if lo > 1 else "TIED-WITH-LEADER",
                round(g, 4),
                round(lo, 4),
                round(hi, 4),
            )
    summary.update(verdicts=verdicts, leader=leader, overlap=overlap, void=sorted(set(void)))
    status = (
        "VOID: " + "; ".join(sorted(set(void)))
        if void
        else ("VM SCREEN (no physical verdict)" if vm else "VALID")
    )
    lines.append(status)
    lines.append(f"pin {h['pin']} host {h['model']}")
    lines.append(
        f"primary {primary}: base {BASE} {summary['arms'][BASE][primary]['wall_ms']:.2f} ms"
    )
    for a in [REFERENCE, *CANDIDATES]:
        if a in dq:
            lines.append(
                f"{a:5s} DISQUALIFIED {'; '.join(dq[a][:4])}{' ...' if len(dq[a]) > 4 else ''}"
            )
            continue
        s = summary["arms"][a]
        g, lo, hi = s[primary]["wall_ratio"]
        extra = f" imc {s['imc_ratio']:.4f}" if not vm else ""
        lines.append(
            f"{a:5s} {verdicts[a]:28s} wall {s[primary]['wall_ms']:.2f} ms {g:.4f} [{lo:.4f},{hi:.4f}] "
            f"wins {s[primary]['wins']}/{rounds} ticks {f4(s[primary]['ticks_ratio'])} cpu {f4(s[primary]['cpu_ratio'])} "
            f"hwm {f4(s[primary]['hwm_ratio'])}{extra} | "
            + " ".join(f"{c[0]} {s[c[0]]['wall_ratio'][0]:.4f}" for c in cells[1:])
        )
    lines.append(f"leader {leader}; overlap {json.dumps(overlap)}")
    (out / "summary.json").write_text(json.dumps(summary, indent=1))
    (out / "outcome.txt").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


def main():
    """Command-line entry point."""
    cmd, out = sys.argv[1], Path(sys.argv[2])
    if cmd == "run":
        run(out, "--vm" in sys.argv)
    elif cmd == "score":
        score(out)
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
