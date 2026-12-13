"""One bounded, ordered-loan mechanism trial. No network or privilege changes."""

import bz2
import hashlib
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

HERE = Path(__file__).resolve().parent
ARMS = "RBIGCPFS"
INPUT = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"
EVENTS = ["uncore_imc/data_reads/", "uncore_imc/data_writes/"]
UNITS = {"": 64, "B": 1, "KiB": 1024, "MiB": 2**20, "GiB": 2**30}
N = 838800784
FOLD = 2207528678264994632
MODEL = "i9-10900K"


def require(ok, what):
    if not ok:
        raise ValueError(what)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def schedule(r, arms=ARMS):
    order = list(arms)
    random.Random(2026121209 + r).shuffle(order)
    return order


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


def check_host(host):
    require(MODEL in host["model"] and "GenuineIntel" in host["vendor"], "processor")
    require(host["rust"].startswith("rustc 1.99.1 "), "toolchain")
    require(len(set(host["cpus"])) == 20, "affinity")
    require(not host["dirty"], "dirty worktree")


def invoke(p, arm):
    p.stdin.write(arm + "\n")
    p.stdin.flush()
    result = []
    for a in arm:
        line = p.stdout.readline().split()
        require(len(line) == 8 and line[0] == a, f"driver reply {line}")
        row = dict(
            zip(
                ("ns", "wait", "bytes", "fold", "groups", "loans", "temp"),
                map(int, line[1:]),
            )
        )
        row["arm"] = a
        check_row(row, a)
        result.append(row)
    return result


def check_row(x, a):
    require(x["arm"] == a and x["bytes"] == N and x["fold"] == FOLD, "parity")
    require(x["groups"] == (933 if a in "GPFS" else 1724), "group count")
    require(0 <= x["wait"] <= x["ns"] and 0 < x["ns"] < 900 * 10**9, "elapsed time")
    require(
        x["loans"] > 0 and (x["temp"] == 0 if a in "CPFS" else x["temp"] > 0), "scratch"
    )


def parse_imc(text):
    counts = {}
    for line in text.splitlines():
        fields = [s.strip() for s in line.split(",")]
        if len(fields) < 3 or fields[2] not in EVENTS:
            continue
        require(len(fields) >= 5 and fields[1] in UNITS, "bad IMC fields")
        value = float(fields[0]) * UNITS[fields[1]]
        require(
            fields[2] not in counts and math.isfinite(value) and value >= 0, "bad count"
        )
        require(float(fields[4]) == 100, "IMC multiplexed")
        counts[fields[2]] = value
    require(set(counts) == set(EVENTS), "missing IMC counters")
    return sum(counts.values())


def counter_sample(p, arm):
    # The child handshakes only after perf starts counting. Wall scores
    # are collected separately, without instrumentation.
    cmd = [
        "perf",
        "stat",
        "-a",
        "-x,",
        "-e",
        ",".join(EVENTS),
        "--",
        "bash",
        "-c",
        "echo ready; read -r line",
    ]
    with sp.Popen(cmd, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True) as c:
        require(c.stdout.readline().strip() == "ready", "perf handshake")
        begin = time.monotonic()
        if arm:
            rows = invoke(p, arm * 8)
        else:
            time.sleep(0.25)
            rows = []
        dt = time.monotonic() - begin
        _, stderr = c.communicate("end\n", timeout=10)
        require(c.returncode == 0, f"perf exit {c.returncode}")
    return {"seconds": dt, "perf": stderr, "rows": rows}


def counter_score(rows):
    expected = [(i, a) for i in range(1, 4) for a in schedule(i, "IGCPRB")]
    require([(r["round"], r["arm"]) for r in rows] == expected, "incomplete IMC panel")
    by_arm = {a: [] for a in "IGCPRB"}
    for r in rows:
        a, idle, busy = r["arm"], r["idle"], r["busy"]
        require(not idle["rows"] and len(busy["rows"]) == 8, "IMC repeats")
        for x in busy["rows"]:
            check_row(x, a)
        require(0 < idle["seconds"] < 900 and 0 < busy["seconds"] < 900, "counter time")
        rate = parse_imc(idle["perf"]) / idle["seconds"]
        total = parse_imc(busy["perf"]) - rate * busy["seconds"]
        require(total >= 0, "negative corrected total")
        by_arm[a].append(total / 8e9)
    return {a: round(median(v), 4) for a, v in by_arm.items()}


def run(out, smoke):
    host = {
        "smoke": smoke,
        "cpus": sorted(os.sched_getaffinity(0)),
        "rust": sp.check_output(["rustc", "-V"], text=True).strip(),
        "pin": sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        "dirty": sp.check_output(
            ["git", "status", "--porcelain", "--untracked-files=no"], text=True
        ),
    }
    cpu = Path("/proc/cpuinfo").read_text().splitlines()
    for key, label in (("model", "model name"), ("vendor", "vendor_id")):
        host[key] = next(x.split(":", 1)[1].strip() for x in cpu if x.startswith(label))
    if not smoke:
        check_host(host)
    source = Path("corpora/wikidata.bz2")
    data = source.read_bytes()
    require(sha(data) == INPUT, "pinned corpus")
    raw = bz2.decompress(data)
    require(sha(raw) == RAW, "libbzip2 oracle")
    host.update(input=INPUT, raw=RAW)
    sp.run(
        ["cargo", "build", "--release", "--locked", "--lib", "--offline"], check=True
    )
    exe = out / "islands"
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
            str(HERE / "main.rs"),
            "-o",
            str(exe),
        ],
        check=True,
    )
    host["exe"] = sha(exe.read_bytes())
    (out / "host.json").write_text(json.dumps(host, indent=2))
    oracle = out / "oracle.raw"
    oracle.write_bytes(raw)
    with sp.Popen(
        [str(exe), str(source), str(oracle)], stdin=sp.PIPE, stdout=sp.PIPE, text=True
    ) as p:
        require(p.stdout.readline().strip() == "verified", "parity and warmup")
        oracle.unlink()
        with (out / "wall.jsonl").open("w") as f:
            for r in range(1, (2 if smoke else 12) + 1):
                for a in schedule(r):
                    temp = temperature()
                    row = invoke(p, a)[0]
                    row.update(round=r, before=temp)
                    print(json.dumps(row), file=f, flush=True)
        if not smoke and shutil.which("perf"):
            try:
                with (out / "imc.jsonl").open("w") as f:
                    for i in range(1, 4):
                        for a in schedule(i, "IGCPRB"):
                            idle = counter_sample(p, "")
                            parse_imc(idle["perf"])
                            busy = counter_sample(p, a)
                            print(
                                json.dumps(
                                    {"round": i, "arm": a, "idle": idle, "busy": busy}
                                ),
                                file=f,
                                flush=True,
                            )
            except (OSError, ValueError, sp.SubprocessError) as e:
                print("IMC unavailable", e)
        p.stdin.close()
        require(p.wait(timeout=15) == 0, "driver failed")
    (out / "complete").write_text(host["pin"] + "\n")


def score(host, rows, smoke=False):
    if not smoke:
        check_host(host)
    require(
        host["smoke"] is smoke and host["input"] == INPUT and host["raw"] == RAW,
        "mode/input",
    )
    rounds = 2 if smoke else 12
    expected = [(r, a) for r in range(1, rounds + 1) for a in schedule(r)]
    require([(x["round"], x["arm"]) for x in rows] == expected, "wall grid or order")
    cells = {a: [] for a in ARMS}
    for x in rows:
        a = x["arm"]
        check_row(x, a)
        if not smoke:
            require(x["before"] is not None and 0 < x["before"] < 120, "temperature")
        cells[a].append(x)
    if smoke:
        return ["SMOKE ONLY: full parity and grid passed"]
    temps = {a: median(x["before"] for x in z) for a, z in cells.items()}
    require(
        all(abs(t - temps["I"]) <= 5 for t in temps.values()), "temperature difference"
    )
    wall = {a: [x["ns"] / 1e6 for x in z] for a, z in cells.items()}
    result = ["arm median_ms min max wait_ms temp_C below_62.19 below_40 below_30"]
    for a, v in wall.items():
        wait = median(x["wait"] for x in cells[a]) / 1e6
        result.append(
            f"{a} {median(v):.4f} {min(v):.4f} {max(v):.4f} {wait:.4f} {temps[a]:.2f} "
            + " ".join(str(sum(t < c for t in v)) for c in (62.19, 40, 30))
        )
    ratios = {}
    for a, b in [
        ("P", "I"),
        ("G", "I"),
        ("C", "I"),
        ("I", "R"),
        ("P", "R"),
        ("F", "P"),
        ("S", "P"),
        ("IP", "GC"),
    ]:
        v = sorted(
            math.prod(wall[x][i] for x in a) / math.prod(wall[x][i] for x in b)
            for i in range(12)
        )
        ratios[a + b] = v
        result.append(f"{a}/{b} {median(v):.5f} [{v[2]:.5f}, {v[9]:.5f}]")
    opportunity = ratios["PI"][9] < 0.85
    result.append(f"material opportunity {opportunity}")
    for c in (62.19, 40, 30):
        cross = median(wall["P"]) < c and sum(t < c for t in wall["P"]) >= 8
        result.append(f"lower destination at {c} ms {opportunity and cross}")
    return result


def report(out, smoke=False):
    def load(name):
        return [json.loads(s) for s in (out / name).read_text().splitlines()]

    host = json.loads((out / "host.json").read_text())
    require((out / "complete").read_text().strip() == host["pin"], "driver completion")
    if not smoke:
        require((out / "commit.txt").read_text().strip() == host["pin"], "pin mismatch")
    lines = score(host, load("wall.jsonl"), smoke)
    if not smoke:
        try:
            lines.append("repeated IMC GB " + str(counter_score(load("imc.jsonl"))))
        except (OSError, KeyError, ValueError, TypeError) as e:
            lines.append(f"IMC unavailable: {type(e).__name__}")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    _, mode, path = sys.argv
    out = Path(path)
    require(mode in ("smoke", "run", "score"), "unknown mode")
    if mode == "smoke":
        out.mkdir()
    if mode != "score":
        run(out, mode == "smoke")
    text = report(out, mode == "smoke")
    if mode != "score":
        (out / "outcome.txt").write_text(text)
    print(text, end="")
