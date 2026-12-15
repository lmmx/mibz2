"""Frozen paired-reader diagnostic and offline score. No changes to the stock source."""

import bz2
import hashlib
import json
import os
import random
import subprocess as sp
import sys
import time
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
BASE = HERE.parents[2] / "target" / "sentinel-tour"
MODES = "SCT"
ROUTES = ("seq", "w3", "d10")
ROUNDS = 12
PRIMARY = "T"
FIELDS = "mode route ms ticks hwm bytes blocks fold workers lazy window calls tours visits capacity".split()
INPUT = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


def require(v, m):
    if not v:
        raise ValueError(m)


def sha(s):
    return hashlib.sha256(s).hexdigest()


def call(*cmd):
    return sp.check_output(cmd, text=True, timeout=180).strip()


def schedule():
    rng = random.Random(2026121211)
    for b in range(ROUNDS // len(MODES)):
        order = {}
        for route in ROUTES:
            v = list(MODES)
            rng.shuffle(v)
            order[route] = v
        for i in range(len(MODES)):
            r = b * len(MODES) + i + 1
            routes = list(ROUTES)
            rng.shuffle(routes)
            for route in routes:
                v = order[route]
                for j, m in enumerate(v[i:] + v[:i]):
                    yield (r, route, j, m)


def temperature():
    values = []
    for d in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (d / "name").read_text().strip() != "coretemp":
                continue
            for label in d.glob("temp*_label"):
                if label.read_text().startswith("Package"):
                    values.append(
                        int((d / label.name.replace("_label", "_input")).read_text())
                        / 1000
                    )
        except (OSError, ValueError):
            continue
    return max(values, default=None)


def check_host(h):
    require(not h["smoke"] and not h["dirty"], "smoke or dirty checkout")
    require("i9-10900K" in h["model"] and h["vendor"] == "GenuineIntel", "processor")
    require(h["rust"].startswith("rustc 1.99.1 "), "toolchain")
    require(len(set(h["cpus"])) == 20, "affinity")
    require(h["input"] == INPUT and h["raw"] == RAW, "input")
    require(
        len(h["pin"]) == 40 and all(c in "0123456789abcdef" for c in h["pin"]), "pin"
    )
    require(
        all(len(h[b]) == 64 for b in ("stock", "paired")) and h["stock"] != h["paired"],
        "binary hashes",
    )
    require(h["tick_hz"] > 0, "clock")


def check(x, route, m, smoke=False):
    require((x["route"], x["mode"]) == (route, m), "command mismatch")
    require(
        (x["bytes"], x["blocks"], x["fold"]) == (838800784, 1724, 2207528678264994632),
        "parity",
    )
    if not smoke or route != "d10":
        got = (x["workers"], x["lazy"], x["window"])
        require(
            got
            == {"seq": (0, "false", 0), "w3": (3, "true", 12), "d10": (8, "true", 32)}[
                route
            ],
            f"route changed {got}",
        )
    if not smoke or route != "d10" or x["calls"] > 0:
        require(x["calls"] == (0 if m == "S" else 932), "admission")
        expected = (932, 106270324) if m == "T" else (0, 0)
        require((x["tours"], x["visits"]) == expected, "engagement")
        if m == "T":
            require(0 < x["capacity"], "tape reservation")
        else:
            require(x["capacity"] == 0, "unexpected reservation")
    require(0 < x["ms"] < 180000 and x["ticks"] > 0 and x["hwm"] > 0, "invalid sample")


def run(out, smoke):
    out.mkdir(parents=True, exist_ok=True)
    source = Path("corpora/wikidata.bz2")
    data = source.read_bytes()
    require(sha(data) == INPUT, "compressed SHA-256")
    raw = bz2.decompress(data)
    require(sha(raw) == RAW, "raw SHA-256")
    h = dict(
        smoke=smoke,
        cpus=sorted(os.sched_getaffinity(0)),
        rust=call("rustc", "-vV"),
        pin=call("git", "rev-parse", "HEAD"),
        dirty=call("git", "status", "--porcelain", "--untracked-files=no"),
        input=INPUT,
        raw=RAW,
        tick_hz=os.sysconf("SC_CLK_TCK"),
    )
    lines = Path("/proc/cpuinfo").read_text().splitlines()
    for k, tag in (("model", "model name"), ("vendor", "vendor_id")):
        h[k] = next(s.split(":", 1)[1].strip() for s in lines if s.startswith(tag))
    sp.run([sys.executable, "-B", HERE / "build.py"], check=True)
    for b in ("stock", "paired"):
        h[b] = sha((BASE / b).read_bytes())
    (out / "host.json").write_text(json.dumps(h, indent=2) + "\n")
    if not smoke:
        check_host(h)
    ref = BASE / "wiki.raw"
    ref.write_bytes(raw)
    del data, raw

    def point(r, route, j, m):
        binary = BASE / ("stock" if m == "S" else "paired")
        before = temperature()
        t = time.time()
        args = [ref] if r == 0 else []
        line = call(binary, m, route, source, *args)
        x = dict(zip(FIELDS, line.split("\t"), strict=True))
        for k in set(x) - {"route", "mode", "ms", "lazy"}:
            x[k] = int(x[k])
        x.update(ms=float(x["ms"]), round=r, order=j, before=before, epoch=t)
        check(x, route, m, smoke)
        return x

    with (out / "verify.jsonl").open("x") as f:
        for route in ROUTES:
            for j, m in enumerate(MODES):
                print(json.dumps(point(0, route, j, m)), file=f, flush=True)
    ref.unlink()
    with (out / "measure.jsonl").open("x") as f:
        for r, route, j, m in schedule():
            if smoke and r > 1:
                break
            print(json.dumps(point(r, route, j, m)), file=f, flush=True)
    if smoke:
        print("SMOKE ONLY, no physical verdict")
        return
    report = read(out)
    (out / "outcome.txt").write_text(report + "\n")
    print(report)


def score(h, v, rows):
    check_host(h)
    vv = [(0, route, j, m) for route in ROUTES for j, m in enumerate(MODES)]
    for data, pairs in ((v, vv), (rows, list(schedule()))):
        require(len(data) == len(pairs), "length")
        for x, (r, route, j, m) in zip(data, pairs, strict=True):
            require((x["round"], x["order"]) == (r, j), "schedule")
            check(x, route, m)
    require(all(0 < x["before"] < 120 for x in rows), "package sensor")
    report = [
        f"pin {h['pin']}",
        f"process tick rate {h['tick_hz']} Hz",
        "within-round ratios, order statistics 3 to 10",
    ]
    for route in ROUTES:

        def series(m, k):
            return [x[k] for x in rows if x["mode"] == m and x["route"] == route]

        def pair(m, d, k="ms"):
            return sorted(
                x / y for x, y in zip(series(m, k), series(d, k), strict=True)
            )

        def band(v):
            return f"{median(v):.5f} [{v[2]:.5f}, {v[9]:.5f}] {sum(x < 1 for x in v)}/{len(v)} wins"

        report.append(route)
        for m in MODES:
            temp = median(series(m, "before"))
            require(abs(temp - median(series("C", "before"))) <= 5, "package imbalance")
            cpu = 1000 * median(series(m, "ticks")) / h["tick_hz"]
            wall = series(m, "ms")
            report.append(
                f"{m} ms {median(wall):.4f} range {min(wall):.4f} to {max(wall):.4f} cpu-ms {cpu:.1f} peak-KiB {median(series(m, 'hwm')):.0f} max-tape-B {max(series(m, 'capacity'))} temp {temp:.1f}"
            )
            if m != "S":
                report.append(f"{m}/S {band(pair(m, 'S'))}")
            if m == "T":
                report.append(
                    f"{m}/C {band(pair(m, 'C'))} CPU {band(pair(m, 'C', 'ticks'))} RSS {band(pair(m, 'C', 'hwm'))}"
                )
        if route == "d10":
            for m in ("C", "S"):
                v = pair(PRIMARY, m)
                report.append(
                    f"primary {PRIMARY}/{m} median <=0.97 and upper <1 {median(v) <= 0.97 and v[9] < 1}"
                )
            success = all(
                median(pair(PRIMARY, m)) <= 0.97 and pair(PRIMARY, m)[9] < 1
                for m in "CS"
            )
            memory = all(median(pair(PRIMARY, m, "hwm")) <= 1.08 for m in "CS")
            report.append(
                f"primary {PRIMARY} wall {success} RSS {memory} continue {success and memory}"
            )
    return "\n".join(report)


def read(out):
    def load(name):
        return [
            json.loads(x) for x in (out / (name + ".jsonl")).read_text().splitlines()
        ]

    h = json.loads((out / "host.json").read_text())
    require((out / "commit.txt").read_text().strip() == h["pin"], "pin provenance")
    return score(h, load("verify"), load("measure"))


if __name__ == "__main__":
    kind, folder = sys.argv[1:]
    require(kind in ("run", "smoke", "score"), "command")
    if kind == "score":
        print(read(Path(folder)))
    else:
        run(Path(folder), kind == "smoke")
