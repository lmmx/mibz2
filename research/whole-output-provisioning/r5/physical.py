#!/usr/bin/env python3
"""physical.py BUILDDIR GOOD SMALL WORKDIR: the least physical memory that suffices, by cgroup (v1).

Makes one child of this process's own memory cgroup and, in it, one group a lane; it can only narrow
the limit already in force. For each input, route and arm it finds by bisection, to 8 MiB, the least
limit under which the decodes, twice over, end as v0.5.35's do without one: the same bytes, or the very
same error. A run that does not end so must have been killed by its own group's limit, which the
group's counter shows; anything else fails the script. The limit counts all the process's memory:
the program, the input and the page cache it cannot give back. Only the groups and processes made
here are removed. Untimed.
"""

import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import Queue

MIB = 1 << 20
STEP, TOP = 8 * MIB, 2560 * MIB
ARMS = {
    "0.5.35": ("base", "api"),
    "api": ("proto", "api"),
    "into": ("proto", "into"),
    "vector": ("plain", "into"),
}
LANES = 3


def own_group() -> Path:
    for line in Path("/proc/self/cgroup").read_text().splitlines():
        _, kinds, path = line.split(":", 2)
        if kinds == "memory":
            return Path("/sys/fs/cgroup/memory") / path.lstrip("/")
    sys.exit("no version 1 memory cgroup here")


def kills(g: Path) -> int:
    return int(dict(x.split() for x in (g / "memory.oom_control").open())["oom_kill"])


def decode(bins: Path, arm: str, route: str, files: list, g: Path | None) -> tuple:
    exe, mode = ARMS[arm]
    p = subprocess.Popen(
        [bins / f"{exe}-bounded", mode, "10", "2", *files],
        env=os.environ | {"WOP_ROUTE": route},
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        preexec_fn=g and (lambda: (g / "cgroup.procs").write_text(str(os.getpid()))),
    )
    out, err = p.communicate(timeout=120)
    return p.returncode, out, err


def suffices(bins: Path, arm: str, route: str, files: list, g: Path, limit: int, want: str) -> bool:
    (g / "memory.limit_in_bytes").write_text(str(limit))
    before = kills(g)
    code, out, err = decode(bins, arm, route, files, g)
    if code == 0 and out == want:
        return True
    if code == -9 and kills(g) > before and want.startswith(out):
        return False
    sys.exit(f"{arm} {route} at {limit // MIB} MiB: exit {code}, {out[-200:]!r}, {err[-300:]!r}")


def main() -> None:
    bins, good, small, work = (Path(a) for a in sys.argv[1:5])
    subprocess.run([bins / "base-bounded", "make", work, good], check=True)
    inputs = {
        "valid: 250 MB, then 63.5 MB": [good, small],
        "cut short at 95%": [work / "cut.bz2"],
        "a bit flipped at 95%": [work / "flip.bz2"],
        "bytes after the stream": [work / "tail.bz2"],
        "a fault, then 120 bombs (6 KB)": [work / "bombs.bz2"],
        "valid, cut, valid": [good, work / "cut.bz2", small],
    }
    want = {}
    for name, files in inputs.items():
        for route in ("direct", "general"):
            for arm in ARMS:
                code, out, err = decode(bins, arm, route, files, None)
                if code or want.setdefault(name, out) != out:
                    sys.exit(f"{arm} {route}, {name}, no limit: exit {code}, {out}, {err[-300:]}")
        print(f"{name}: {want[name].splitlines()[: len(files)]}", flush=True)
    top = own_group() / f"wop-physical-{os.getpid()}"
    lanes: Queue = Queue()
    made = [top, *(top / f"lane{i}" for i in range(LANES))]

    def least(job: tuple) -> tuple:
        name, route, arm = job
        g, lo, hi, runs = lanes.get(), 0, TOP, 1
        try:
            if not suffices(bins, arm, route, inputs[name], g, hi, want[name]):
                sys.exit(f"{job}: refused at {TOP // MIB} MiB")
            while hi - lo > STEP:
                mid, runs = (lo + hi) // 2, runs + 1
                if suffices(bins, arm, route, inputs[name], g, mid, want[name]):
                    hi = mid
                else:
                    lo = mid
        finally:
            lanes.put(g)
        return job, hi // MIB, runs

    try:
        for g in made:
            g.mkdir()
            if g != top:
                lanes.put(g)
        jobs = [(n, r, a) for n in inputs for r in ("direct", "general") for a in ARMS]
        with ThreadPoolExecutor(LANES) as pool:
            rows = list(pool.map(least, jobs))
    finally:
        for g in reversed(made):
            if g.exists():
                g.rmdir()
    got = {j: m for j, m, _ in rows}
    print("\n| input | route | " + " | ".join(ARMS) + " |\n|---|---|" + "--:|" * len(ARMS))
    for n in inputs:
        for r in ("direct", "general"):
            print(f"| {n} | {r} | " + " | ".join(str(got[n, r, a]) for a in ARMS) + " |")
    print(
        f"\nMiB. {sum(r for _, _, r in rows)} runs under a limit: v0.5.35's own result, or killed by it."
    )


if __name__ == "__main__":
    main()
