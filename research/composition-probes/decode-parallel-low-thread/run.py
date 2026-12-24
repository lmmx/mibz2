#!/usr/bin/env python3
"""run.py ROWS BUILDDIR CORPORA PLAN FIRST:END SETTLE: one process at a time.

Each round runs every cell once, and a cell's arms back to back in `order`. Appends one JSON line a
process: the probe's, with the process's wall (spawn to exit) and CPU, and the CPUs that other
processes used meanwhile. `errors` as PLAN runs the damaged inputs instead, once.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = "research/composition-probes"
SMALL = {
    "text": f"{HERE}/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "runs": f"{HERE}/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "pattern": f"{HERE}/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    "onebyte": f"{HERE}/middle-workers-open/onebyte.bz2",
    "random": "research/pooled-division/corpora/random.bz2",
    "records": "research/pooled-division/corpora/records.bz2",
}
WIKI = ["wikidata", "distinct-331", "wikidata-x4"]
PINNED = [f"p{t}" for t in range(1, 6)]  # one CPU a core, as many as threads
SHARED = [f"u{t}" for t in range(2, 8)]  # every CPU of the machine
ADMITTED = PINNED + SHARED
GUARDS = ["p6", "p10", "u1", "u8", "u10"]  # routes the change leaves alone
LATE = ["p1", "p4", "u3", "u6"]
ARMS = {"shipped": ("base", "api"), "pool": ("pool", "api"), "reader": ("base", "reader")}


def files(cell: str, c: Path) -> list[Path]:
    if cell == "small-32":
        return sorted((c / "small").glob("*.bz2"))
    if cell == "distinct-331":
        return [c / "seq" / "b250.bz2"]
    return [Path(SMALL[cell]) if cell in SMALL else c / f"{cell.removesuffix(', damaged')}.bz2"]


def plan(name: str) -> dict:
    """(placement, cell) -> (arms, laps)"""
    both, three = ["shipped", "pool"], ["shipped", "pool", "reader"]
    cells = {}
    if name == "jcc32":
        return {
            (p, c): (both, 3 if c == "wikidata" else 6)
            for p in ADMITTED
            for c in ("wikidata", "text")
        }
    if name != "guards":
        for p in ADMITTED:
            for c in ["wikidata", "distinct-331", *(["wikidata-x4"] if int(p[1:]) > 3 else [])]:
                cells[p, c] = (three, 3)
            cells[p, "text"] = (three, 6)
            for c in ["runs", "pattern", "onebyte", "random", "records"]:
                cells[p, c] = (both, 6)
            cells[p, "small-32"] = (both, 2)
        for p in LATE:
            cells[p, "wikidata, damaged"] = (both, 3)
    for p in GUARDS:
        cells[p, "wikidata" if p == "u1" else "wikidata-x4"] = (both, 3)
        cells[p, "text"] = (both, 6)
    if name == "i9":
        cells = {k: v for k, v in cells.items() if k[0] not in GUARDS}
    if name == "smoke":
        few = ("p1", "p4", "u3", "u6", "u10")
        cells = {k: (a, 1) for k, (a, _) in cells.items() if k[0] in few}
    if name == "vm":
        cells = {k: v for k, v in cells.items() if k[0] in ("p1", "p2", "p3", "p4", "u2", "u3")}
    return cells


def order(arms: list[str], r: int) -> list[str]:
    """Round pairs: a rotation, then the same one reversed, so over an even number of rounds every
    arm runs before every other exactly half the time."""
    k = r // 2 % len(arms)
    turned = arms[k:] + arms[:k]
    return turned[::-1] if r % 2 else turned


def cores() -> list[str]:
    """The first CPU of each physical core"""
    said = subprocess.run(["lscpu", "-p=CPU,CORE"], capture_output=True, text=True, check=True)
    first: dict = {}
    for line in said.stdout.splitlines():
        if line and line[0] != "#":
            cpu, core = line.split(",")[:2]
            first.setdefault(core, cpu)
    return list(first.values())


def prefix(p: str, on: list[str], vm: bool) -> tuple[list[str], dict]:
    t, env = int(p[1:]), dict(os.environ)
    if p[0] == "p":
        assert vm or len(on) >= t, f"{p} on {len(on)} cores"
        return ["taskset", "-c", ",".join(on[:t])], env
    if vm:
        env["LT_SHARED"] = "1"
    return [], env


def busy() -> float:
    v = [int(x) for x in Path("/proc/stat").read_text().split("\n")[0].split()[1:9]]
    return (sum(v) - v[3] - v[4]) / os.sysconf("SC_CLK_TCK")


def main() -> None:
    out, bins, c = (Path(a) for a in sys.argv[1:4])
    name = sys.argv[4]
    vm, on = name in ("smoke", "vm", "vm-errors"), cores()
    suffix = "-jcc32-bin" if name == "jcc32" else "-bin"
    if name.endswith("errors"):
        few = [c / "small" / "s00.bz2", c / "small" / "s31.bz2", Path(SMALL["runs"])]
        with out.open("a") as f:
            for p in ADMITTED + GUARDS:
                cmd, env = prefix(p, on, vm)
                for exe in ("base", "pool"):
                    x = [*cmd, bins / f"{exe}-bin", "errors", p[1:], *few]
                    said = subprocess.run(x, env=env, capture_output=True, text=True, check=True)
                    f.write(
                        json.dumps(json.loads(said.stdout) | {"placement": p, "build": exe}) + "\n"
                    )
        return
    begin, end = (int(x) for x in sys.argv[5].split(":"))
    settle, cells = float(sys.argv[6]), plan(name)
    keys = list(cells)
    with out.open("a") as f:
        for r in range(begin, end):
            at = r * 7 % len(keys)
            for p, cell in keys[at:] + keys[:at]:
                arms, laps = cells[p, cell]
                cmd, env = prefix(p, on, vm)
                for arm in order(arms, r):
                    time.sleep(settle)
                    exe, mode = ARMS[arm]
                    if cell.endswith("damaged"):
                        mode = "late"
                    x = [*cmd, bins / f"{exe}{suffix}", mode, p[1:], str(laps), *files(cell, c)]
                    b, t = busy(), time.monotonic()
                    child = subprocess.Popen(x, stdout=subprocess.PIPE, env=env)
                    text = child.stdout.read()
                    _, code, u = os.wait4(child.pid, 0)
                    child.returncode = os.waitstatus_to_exitcode(code)
                    wall, cpu = time.monotonic() - t, u.ru_utime + u.ru_stime
                    if child.returncode:
                        sys.exit(f"{p} {cell} {arm}: exit {child.returncode}")
                    row = json.loads(text) | {
                        "build": "jcc32" if name == "jcc32" else "default",
                        "arm": arm,
                        "placement": p,
                        "cell": cell,
                        "round": r,
                        "files": [x.stem for x in files(cell, c)],
                        "wall_ms": round(wall * 1e3, 2),
                        "cpu_ms": round(cpu * 1e3, 1),
                        "others_busy": round(max(0.0, (busy() - b - cpu) / wall), 3),
                    }
                    f.write(json.dumps(row) + "\n")
                    f.flush()


if __name__ == "__main__":
    main()
