"""Atomic release experiment. No perf privileges requested. Run from repo root."""

import bz2
import gzip
import importlib.util
import json
import math
import os
import random
import shutil
import subprocess as sp
import sys
import time
from pathlib import Path
from statistics import median

from build import BASE, HERE, OLD, build
from timeline import describe, require


def load_module(path):
    """Use the previous diagnostic's checked utilities at this pin."""
    spec = importlib.util.spec_from_file_location(path.parent.name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


paid = load_module(OLD / "physical.py")
islands = load_module(HERE.parent / "island-loans-i9" / "physical.py")
SOURCE = Path("corpora/wikidata.bz2")
CELLS = ("LC", "LT", "RC", "RT")
FIELDS = "ns ticks hwm calls tours visits capacity distinct store".split()


def schedule():
    """Give each cell each position and each ordered neighbour once per group."""
    rng = random.Random(121214)
    for g in range(4):
        cells = list(CELLS)
        rng.shuffle(cells)
        for i, order in enumerate(("0132", "1203", "2310", "3021")):
            for j in order:
                yield 4 * g + i + 1, cells[int(j)]


def check_host(h, pin):
    """Reject out-of-contract measurement environments."""
    require(not h["smoke"] and not h["dirty"], "not a clean target run")
    require(h["pin"] == pin and len(pin) == 40 and set(pin) <= set("0123456789abcdef"), "pin")
    require(
        "i9-10900K" in h["model"]
        and h["vendor"] == "GenuineIntel"
        and h["cpus"] == list(range(20)),
        "host",
    )
    require(h["rust"].startswith("rustc 1.99.1 ") and h["hz"] > 0, "toolchain or clock")
    require(h["input"] == paid.INPUT and h["raw"] == paid.RAW and len(h["binary"]) == 64, "pins")


def check_point(row, r, cell):
    """Check arm identity, route engagement and positive readings."""
    require((row["round"], row["cell"]) == (r, cell), "order")
    require(all(type(row[k]) is int for k in FIELDS), "not integral")
    require(0 < row["ns"] < 180e9 and min(row["ticks"], row["hwm"], row["store"]) > 0, "sample")
    require(row["capacity"] >= 0, "capacity")
    require(row["distinct"] == 431 and row["calls"] == 932, "coverage")
    require(
        (row["tours"], row["visits"], row["capacity"] > 0)
        == ((932, 106270324, True) if cell.endswith("T") else (0, 0, False)),
        "engagement",
    )


def cmd(cell, smoke=False, verify="-", trace="-"):
    """Construct a single fresh reader process invocation."""
    return [BASE / "driver", cell, SOURCE, "smoke" if smoke else "target", verify, trace]


def counter(p=None):
    """Count controller traffic during idle or six already warmed passes."""
    # Separate unprivileged panel following the island trial's perf handshake.
    args = [
        "perf",
        "stat",
        "-a",
        "-x,",
        "-e",
        ",".join(islands.EVENTS),
        "--",
        "bash",
        "-c",
        "echo ready; read -r line",
    ]
    with sp.Popen(args, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True) as c:
        require(c.stdout.readline().strip() == "ready", "perf unavailable")
        begin = time.monotonic()
        if p is None:
            time.sleep(0.25)
        else:
            print("go", file=p.stdin, flush=True)
            require(p.stdout.readline().strip() == "complete", "counter child")
        dt = time.monotonic() - begin
        _, stderr = c.communicate("end\n", timeout=10)
        require(c.returncode == 0, "perf exit")
    return dict(seconds=dt, perf=stderr)


def counters(out):
    """Collect an optional separate controller panel without elevation."""
    if not shutil.which("perf"):
        return
    with (out / "traffic.jsonl").open("x") as f:
        for r, cell in list(schedule())[:12]:
            idle = counter()
            islands.parse_imc(idle["perf"])
            with sp.Popen(
                cmd(cell, trace="counter"), stdin=sp.PIPE, stdout=sp.PIPE, text=True
            ) as p:
                require(p.stdout.readline().strip() == "ready", "counter warm")
                busy = counter(p)
                p.communicate("exit\n", timeout=10)
                require(p.returncode == 0, "worker exit")
            print(json.dumps(dict(round=r, cell=cell, idle=idle, busy=busy)), file=f, flush=True)


def traffic(rows):
    """Return idle-adjusted decimal GB for each pass-equivalent."""
    require(len(rows) == 12, "counter count")
    values = {c: [] for c in CELLS}
    for row, (r, cell) in zip(rows, list(schedule())[:12], strict=True):
        require((row["round"], row["cell"]) == (r, cell), "counter order")
        a, b = row["idle"], row["busy"]
        require(0 < a["seconds"] < 720 and 0 < b["seconds"] < 720, "counter time")
        net = (
            islands.parse_imc(b["perf"])
            - islands.parse_imc(a["perf"]) * b["seconds"] / a["seconds"]
        )
        require(math.isfinite(net) and net > 0, "counter correction")
        values[cell].append(net / 6e9)
    return values


def run(out, smoke):
    """Validate bytes before measurement and persist observations before scoring."""
    out.mkdir(parents=True, exist_ok=True)
    data = SOURCE.read_bytes()
    require(paid.sha(data) == paid.INPUT, "compressed hash")
    raw = bz2.decompress(data)
    require(paid.sha(raw) == paid.RAW, "raw hash")
    build()
    cpu = Path("/proc/cpuinfo").read_text().splitlines()

    def find(tag):
        return next(s.split(":", 1)[1].strip() for s in cpu if s.startswith(tag))

    h = dict(
        smoke=smoke,
        pin=paid.call("git", "rev-parse", "HEAD"),
        dirty=paid.call("git", "status", "--porcelain", "--untracked-files=no"),
        rust=paid.call("rustc", "-vV"),
        cpus=sorted(os.sched_getaffinity(0)),
        hz=os.sysconf("SC_CLK_TCK"),
        model=find("model name"),
        vendor=find("vendor_id"),
        input=paid.INPUT,
        raw=paid.RAW,
        binary=paid.sha((BASE / "driver").read_bytes()),
    )
    (out / "host.json").write_text(json.dumps(h, indent=2) + "\n")
    if not smoke:
        check_host(h, (out / "commit.txt").read_text().strip())
    ref = BASE / "raw"
    ref.write_bytes(raw)
    del data, raw
    with (out / "rows.jsonl").open("x") as f:
        for r, c in [(0, c) for c in CELLS] + list(schedule()):
            if smoke and r not in (0, 1, 13):
                continue
            trace = BASE / "events" if r > 12 else None
            if trace:
                trace.unlink(missing_ok=True)
            temp = paid.temperature()
            words = paid.call(*cmd(c, smoke, ref if r == 0 else "-", trace or "-")).split()
            row = dict(
                zip(FIELDS, map(int, words[1:]), strict=True), round=r, cell=words[0], temp=temp
            )
            check_point(row, r, c)
            print(json.dumps(row), file=f, flush=True)
            if trace:
                with gzip.open(out / f"{r}-{c}.gz", "wb") as dest:
                    dest.write(trace.read_bytes())
                if smoke:
                    describe(trace)
                trace.unlink()
    ref.unlink()
    if smoke:
        return
    try:
        counters(out)
    except (OSError, ValueError, sp.SubprocessError) as e:
        print("traffic unavailable", e)
    (out / "outcome.txt").write_text(score(out))


def wall(rows, hz):
    """Compute interactions within rounds before taking order statistics."""
    by = {(row["round"], row["cell"]): row for row in rows}

    def series(key, unit):
        return [[by[r, c][key] / unit for c in CELLS] for r in range(1, 13)]

    times = series("ns", 1e6)
    cpu = series("ticks", hz / 1000)

    def stats(xs):
        return [median(xs), sorted(xs)[2], sorted(xs)[9]]

    def summary(xs):
        return dict(zip(CELLS, map(stats, zip(*xs, strict=True)), strict=True))

    res = {"ms": summary(times), "cpu_ms": summary(cpu), "hwm_KiB": summary(series("hwm", 1))}
    for i, prefix in [(0, "live"), (2, "replay")]:
        res[prefix + "_ratio"] = stats([x[i + 1] / x[i] for x in times])
        res[prefix + "_saving_ms"] = stats([x[i] - x[i + 1] for x in times])
        res[prefix + "_cpu_saving"] = stats([x[i] - x[i + 1] for x in cpu])
    gain = stats([c - d - a + b for a, b, c, d in times])
    res["gain_ms"] = gain
    res["log_interaction"] = stats([math.log((d / c) / (b / a)) for a, b, c, d in times])
    res["mismatch_reproduced"] = res["live_cpu_saving"][0] >= 60 and res["live_saving_ms"][0] < 5
    positive = gain[0] >= 5 and gain[1] > 0 and res["replay_saving_ms"][1] > 0
    res["interaction"] = "material" if positive else "unsupported" if gain[2] < 5 else "unresolved"
    res["gap_to_10GBps_ms"] = {c: v[0] - 83.8800784 for c, v in res["ms"].items()}
    return res


def score(out):
    """Validate and rescore one archived experiment without access to hardware."""
    h = json.loads((out / "host.json").read_text())
    check_host(h, (out / "commit.txt").read_text().strip())
    rows = list(map(json.loads, (out / "rows.jsonl").read_text().splitlines()))
    plan = [(0, c) for c in CELLS] + list(schedule())
    require(len(rows) == len(plan), "incomplete grid")
    for row, (r, c) in zip(rows, plan, strict=True):
        check_point(row, r, c)
        require(row["temp"] is not None and 0 < row["temp"] < 120, "temperature")
    require(len({x["store"] for x in rows}) == 1, "store changed")
    measured = rows[4:52]
    temps = {c: median(x["temp"] for x in measured if x["cell"] == c) for c in CELLS}
    require(max(temps.values()) - min(temps.values()) <= 5, "temperature imbalance")
    result = wall(measured, h["hz"])
    result["temperature"] = temps
    try:
        traces = {c: [] for c in CELLS}
        for row in rows[52:]:
            r, c = row["round"], row["cell"]
            with gzip.open(out / f"{r}-{c}.gz", "rt") as src:
                traces[c].append(describe(src))
        ratios = {
            c: median(x["ns"] for x in rows[52:] if x["cell"] == c) / 1e6 / result["ms"][c][0]
            for c in CELLS
        }
        result["trace_ratio"] = ratios
        require(all(0.90 <= v <= 1.10 for v in ratios.values()), "trace perturbation")
        result["trace_ms"] = {
            c: {k: median(d[k] for d in ds) for k in ds[0]} for c, ds in traces.items()
        }
        result["trace_paired_ms"] = {
            a + "-" + b: {
                k: median(x[k] - y[k] for x, y in zip(traces[a], traces[b], strict=True))
                for k in traces[a][0]
            }
            for a, b in [("LT", "LC"), ("LT", "RT"), ("RT", "RC")]
        }
        d = result["trace_paired_ms"]
        lt = result["trace_ms"]["LT"]
        result["diagnostic_flags"] = {
            "earlier_release": result["interaction"] == "material"
            and d["LT-LC"]["empty"] >= 50
            and d["LT-RT"]["empty"] >= 50,
            "scheduler": d["LT-LC"]["worker_runnable"] >= 50,
            "consumer": lt["fold"] > lt["return"] / 2 or lt["slot"] > lt["return"] / 4,
        }
    except (ValueError, KeyError, TypeError, OSError, EOFError) as e:
        result["trace_withheld"] = str(e)
    try:
        result["GB_per_pass"] = traffic(
            list(map(json.loads, (out / "traffic.jsonl").read_text().splitlines()))
        )
    except (OSError, ValueError, KeyError, TypeError):
        result["GB_per_pass"] = "unavailable"
    return json.dumps(result, indent=2, sort_keys=True) + "\n"


if __name__ == "__main__":
    kind, path = sys.argv[1:]
    if kind == "score":
        print(score(Path(path)), end="")
    else:
        require(kind in ("run", "smoke"), "command")
        run(Path(path), kind == "smoke")
