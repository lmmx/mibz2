"""Effect of a cut at fixed storage, then the price of gathering in two regimes."""

import bz2
import importlib.util
import json
import math
import os
from pathlib import Path
import random
import shutil
from statistics import median
import subprocess as sp
import sys
import time

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "islands", HERE.parent / "island-loans-i9" / "physical.py"
)
old = importlib.util.module_from_spec(spec)
spec.loader.exec_module(old)
require = old.require

ARMS = "EKUFSTRGWJ"
PANEL = "EFRGWJ"
FIELDS = "ns wait bytes fold ends out offsets scratch read credit work verify".split()
TIMES = "ns wait read cpu credit work verify".split()
CONTRASTS = {
    "interaction": ("RJ", "GW"),
    "R-G": ("R", "G"),
    "W-J": ("W", "J"),
    "S-T": ("S", "T"),
    "K-E": ("K", "E"),
    "U-E": ("U", "E"),
    "F-E": ("F", "E"),
    "F-U": ("F", "U"),
    "F-K": ("F", "K"),
    "F-U-K+E": ("FE", "UK"),
    "S-F": ("S", "F"),
    "R-S": ("R", "S"),
    "G-T": ("G", "T"),
}


def schedule():
    """Balance positions and ordered adjacent pairs for the first ten rounds."""
    rng = random.Random(12121658)
    arms = list(ARMS)
    rng.shuffle(arms)
    orders = [
        "".join(arms[(j + x) % 10] for x in (0, 1, 9, 2, 8, 3, 7, 4, 6, 5)) for j in range(10)
    ]
    rng.shuffle(orders)
    rng.shuffle(arms)
    return orders + ["".join(arms), "".join(reversed(arms))]


def validate(row, arm):
    """Reject any row that violates the data, timing or storage contract."""
    require(row["arm"] == arm and arm in ARMS, "arm")
    require(all(type(row[k]) is int for k in FIELDS), "integer fields")
    require((row["bytes"], row["fold"], row["ends"]) == (old.N, old.FOLD, 48), "parity")
    require(0 < row["ns"] < 600 * 10**9 and 0 <= row["wait"] <= row["ns"], "wall")
    require(0 < row["read"] <= row["ns"] - row["wait"], "reader time")
    require(
        0 < row["verify"] <= row["work"] and 0 <= row["credit"] <= 9 * row["ns"] - row["work"],
        "worker times",
    )
    require(row["out"] > 0 and row["offsets"] > 0, "loan capacity")
    require(row["scratch"] > 0 if arm in "TGJ" else row["scratch"] == 0, "gather scratch")


def invoke(child, arms):
    """Exchange one command and check every driver response."""
    child.stdin.write(arms + "\n")
    child.stdin.flush()
    rows = []
    for a in arms:
        cols = child.stdout.readline().split()
        require(len(cols) == 1 + len(FIELDS), "driver line")
        row = dict(zip(FIELDS, map(int, cols[1:]), strict=True))
        row["arm"] = cols[0]
        validate(row, a)
        rows.append(row)
    return rows


def counter(child, arm):
    """Record one quiet or four active loads inside a system counter interval."""
    # Separate wall and DRAM passes. Handshake inside the perf interval.
    cmd = [
        "perf",
        "stat",
        "-a",
        "-x,",
        "-e",
        ",".join(old.EVENTS),
        "--",
        "bash",
        "-c",
        "echo ready; read -r line",
    ]
    with sp.Popen(cmd, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True) as c:
        require(c.stdout.readline().strip() == "ready", "perf handshake")
        start = time.monotonic()
        if arm:
            try:
                rows = invoke(child, arm * 4)
            except ValueError as exc:
                raise RuntimeError("driver failure during counters") from exc
        else:
            time.sleep(0.25)
            rows = []
        dt = time.monotonic() - start
        _, text = c.communicate("end\n", timeout=10)
        require(c.returncode == 0, "perf exit")
    return {"seconds": dt, "perf": text, "rows": rows}


def panel():
    """Return the separate, fixed set of IMC observations."""
    return [(i, a) for i in range(1, 4) for a in old.schedule(i, PANEL)]


def imc(samples):
    """Return decimal GB per decode after adjacent idle subtraction."""
    require([(r["round"], r["arm"]) for r in samples] == panel(), "incomplete counters")
    counts = {a: [] for a in PANEL}
    for sample in samples:
        idle, busy, a = sample["idle"], sample["busy"], sample["arm"]
        require(not idle["rows"] and len(busy["rows"]) == 4, "counter repeats")
        for x in busy["rows"]:
            validate(x, a)
        require(0 < idle["seconds"] < 600 and 0 < busy["seconds"] < 600, "counter seconds")
        total = (
            old.parse_imc(busy["perf"])
            - old.parse_imc(idle["perf"]) * busy["seconds"] / idle["seconds"]
        )
        require(total >= 0 and math.isfinite(total), "adjusted count")
        counts[a].append(total / 4e9)
    return {a: [round(v, 4) for v in vs] for a, vs in counts.items()}


def run(out, smoke):
    """Construct and verify the supplies once, then collect a complete grid."""
    host = {
        "smoke": smoke,
        "pin": sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        "cpus": sorted(os.sched_getaffinity(0)),
        "rust": sp.check_output(["rustc", "-V"], text=True).strip(),
        "dirty": sp.check_output(
            ["git", "status", "--porcelain", "--untracked-files=no"], text=True
        ),
    }
    cpu = Path("/proc/cpuinfo").read_text().splitlines()
    for key, label in (("model", "model name"), ("vendor", "vendor_id")):
        host[key] = next(x.split(":", 1)[1].strip() for x in cpu if x.startswith(label))
    if not smoke:
        old.check_host(host)
    source = Path("corpora/wikidata.bz2")
    data = source.read_bytes()
    require(old.sha(data) == old.INPUT, "pinned corpus")
    raw = bz2.decompress(data)
    require(old.sha(raw) == old.RAW, "libbzip2")
    sp.run(["cargo", "build", "--release", "--locked", "--lib", "--offline"], check=True)
    exe = out / "loans"
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-O",
            "-C",
            "target-cpu=skylake",
            "--extern",
            "mibz2=target/release/libmibz2.rlib",
            str(HERE / "loans.rs"),
            "-o",
            str(exe),
        ],
        check=True,
    )
    host.update(exe=old.sha(exe.read_bytes()), input=old.INPUT, raw=old.RAW)
    (out / "host.json").write_text(json.dumps(host, indent=2))
    oracle = out / "oracle.raw"
    oracle.write_bytes(raw)
    del data, raw
    with (
        (out / "supply.log").open("w") as log,
        sp.Popen(
            [str(exe), str(source), str(oracle)],
            stdin=sp.PIPE,
            stdout=sp.PIPE,
            stderr=log,
            text=True,
        ) as child,
    ):
        require(child.stdout.readline().strip() == "verified", "parity and warmup")
        oracle.unlink()
        # Linux MAKE_PROCESS_CPUCLOCK(pid, CPUCLOCK_SCHED), whole child process.
        clock = (-child.pid - 1) * 8 + 2
        with (out / "wall.jsonl").open("w") as f:
            for i, order in enumerate(schedule()[: 1 if smoke else 12], 1):
                for a in order:
                    temp = old.temperature()
                    before = time.clock_gettime_ns(clock)
                    row = invoke(child, a)[0]
                    row.update(cpu=time.clock_gettime_ns(clock) - before, round=i, before=temp)
                    print(json.dumps(row), file=f, flush=True)
        (out / "memory.txt").write_text(
            next(
                s
                for s in Path(f"/proc/{child.pid}/status").read_text().splitlines()
                if s.startswith("VmHWM:")
            )
            + "\n"
        )
        if not smoke and shutil.which("perf"):
            try:
                with (out / "imc.jsonl").open("w") as f:
                    for i, a in panel():
                        idle = counter(child, "")
                        old.parse_imc(idle["perf"])
                        busy = counter(child, a)
                        print(
                            json.dumps(dict(round=i, arm=a, idle=idle, busy=busy)),
                            file=f,
                            flush=True,
                        )
            except (ValueError, OSError, sp.SubprocessError) as e:
                print("counter panel incomplete", e)
        child.stdin.close()
        require(child.wait(timeout=15) == 0 and not child.stdout.read(), "driver completion")
    (out / "complete").write_text(host["pin"] + "\n")


def score(host, rows, smoke=False):
    """Validate every planned cell before applying the frozen contrast."""
    require(host["smoke"] is smoke, "ineligible run mode")
    require((host["input"], host["raw"]) == (old.INPUT, old.RAW), "digest")
    if not smoke:
        old.check_host(host)
        require(host["cpus"] == list(range(20)), "affinity")
    expected = [
        (i, a) for i, order in enumerate(schedule()[: 1 if smoke else 12], 1) for a in order
    ]
    require([(x["round"], x["arm"]) for x in rows] == expected, "incomplete or reordered grid")
    cells = {a: [] for a in ARMS}
    for x in rows:
        a = x["arm"]
        validate(x, a)
        require(type(x["cpu"]) is int and 0 < x["cpu"] < 600 * 20 * 10**9, "CPU")
        if not smoke:
            require(x["before"] is not None and 0 < x["before"] < 120, "package temperature")
        cells[a].append(x)
    if smoke:
        return ["LOCAL SMOKE parity only"]
    temps = {a: median(x["before"] for x in cells[a]) for a in ARMS}
    require(max(temps.values()) - min(temps.values()) <= 5, "temperature spread")
    result = [
        "arm median_ms wait_ms read_ms cpu_ms credit_ms work_ms verify_ms temp_C max_out max_offsets max_scratch"
    ]
    for a, items in cells.items():
        vals = [median(x[k] for x in items) / 1e6 for k in TIMES]
        caps = [max(x[k] for x in items) for k in ("out", "offsets", "scratch")]
        result.append(
            a
            + " "
            + " ".join(f"{v:.4f}" for v in vals + [temps[a]])
            + " "
            + " ".join(map(str, caps))
        )
    stats = {}
    result.append("paired ms median [3,10] for elapsed, receive, read, CPU, credit, work, verify")
    for label, (pos, neg) in CONTRASTS.items():
        fields = []
        for key in TIMES:
            d = sorted(
                (sum(cells[a][i][key] for a in pos) - sum(cells[a][i][key] for a in neg))
                for i in range(12)
            )
            fields.append(f"{median(d) / 1e6:.4f} [{d[2] / 1e6:.4f},{d[9] / 1e6:.4f}]")
            if key == "ns":
                stats[label] = (median(d), d[2], d[9])
        result.append(label + " " + " ".join(fields))
    mid, low, high = stats["interaction"]
    verdict = (
        "SUPPORTED"
        if mid >= 5_000_000 and low > 0
        else "BELOW"
        if high < 5_000_000
        else "UNRESOLVED"
    )
    result.append("interaction " + verdict)
    result.append(f"strict reversal {stats['R-G'][1] > 0 and stats['W-J'][2] < 0}")
    return result


def report(out, smoke=False):
    """Recompute the report using only the returned directory."""

    def load(name):
        return [json.loads(s) for s in (out / name).read_text().splitlines()]

    host = json.loads((out / "host.json").read_text())
    require((out / "complete").read_text().strip() == host["pin"], "completion")
    require(old.sha((out / "loans").read_bytes()) == host["exe"], "executable")
    require((out / "supply.log").read_bytes() == (HERE / "supply.txt").read_bytes(), "supply")
    label, number, unit = (out / "memory.txt").read_text().split()
    require((label, unit) == ("VmHWM:", "kB") and int(number) > 0, "high water")
    if not smoke:
        require((out / "commit.txt").read_text().strip() == host["pin"], "commit")
    lines = score(host, load("wall.jsonl"), smoke)
    if not smoke:
        try:
            lines.append("IMC GB " + str(imc(load("imc.jsonl"))))
        except (OSError, KeyError, TypeError, ValueError) as e:
            lines.append(f"IMC unavailable: {type(e).__name__}")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    _, mode, path = sys.argv
    target = Path(path)
    require(mode in ("smoke", "run", "score"), "mode")
    if mode == "smoke":
        target.mkdir()
    if mode != "score":
        run(target, mode == "smoke")
    text = report(target, mode == "smoke")
    if mode != "score":
        (target / "outcome.txt").write_text(text)
    print(text, end="")
