"""One child per call. All phases use the same executable for a given build."""

import argparse
import csv
import gzip
import hashlib
import os
import resource
import subprocess
import time
from pathlib import Path

P = Path(__file__).resolve().parent
TARGET = "wikidata-x4"
CASES = [r.split("\t") for r in (P / "data/inputs.tsv").read_text().splitlines()]
SIZES = {r[0]: int(r[2]) for r in CASES}
FIELDS = (
    "phase layout file workers round seq build extra prep mode exact ns minor major uticks "
    "sticks rss_kb size fallback hash total_user_us total_sys_us process_ns throttled_us steal_ticks trace"
).split()
# Williams design balances every ordered transition across a four-round period.
ORDER = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]]


def binary(work, variant, layout):
    return work / f"{variant}-{layout}/release/examples/c4probe"


def us():
    return int(
        dict(x.split() for x in Path("/sys/fs/cgroup/cpu.stat").read_text().splitlines())[
            "throttled_usec"
        ]
    )


def steal():
    return int(Path("/proc/stat").read_text().splitlines()[0].split()[8])


def sha(f):
    with f.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def layouts(i):
    return "JD" if i % 2 else "DJ"


def schedule(phase):
    # phase, layout, file, workers, round, build, treatment, mode, compare bytes
    if phase in ("main", "over"):
        w, rounds = (4, 12) if phase == "main" else (10, 8)
        for i in range(rounds):
            for layout in layouts(i):
                key = (i + 2 * (layout == "J")) % 4
                jobs = [("diagnostic", a) for a in ORDER[key]]
                jobs.insert(0 if (i + (layout == "J")) % 2 == 0 else 4, ("stock", 0))
                for variant, a in jobs:
                    yield layout, TARGET, w, i, variant, a, "direct", i == 0
    elif phase == "dose":
        for i in range(12):
            for layout in layouts(i):
                for a in [0, 1] if (i + (layout == "J")) % 2 == 0 else [1, 0]:
                    yield layout, TARGET, 4, i, "dose", a, "direct", i == 0
    elif phase == "guards":
        for i in range(8):
            for name in SIZES:
                if name == TARGET:
                    continue
                for w in [4, 10] if name == "wikidata" else [4]:
                    for layout in layouts(i):
                        yield layout, name, w, i, "stock", 0, "direct", i == 0
    elif phase == "checks":
        for name in SIZES:
            for layout in "DJ":
                for w in [1, 2, 4, 10]:
                    if w not in (4, 10) or w == 10 and name not in ("wikidata", TARGET):
                        yield layout, name, w, 0, "stock", 0, "direct", True
                    if w in (4, 10):
                        yield layout, name, w, 0, "stock", 0, "public", True
                if name != TARGET:
                    for a in [0, 1]:
                        yield layout, name, 4, 0, "diagnostic", a, "direct", True
    elif phase == "verify":
        for variant in ("stock", "diagnostic"):
            for layout in "DJ":
                for name in ("text", "runs", "wikidata-h06"):
                    for mode in ("grow", "limited", "refuse"):
                        yield layout, name, 4, 0, variant, int(variant == "diagnostic"), mode, True


def run(args, phase, index, job, hashes):
    layout, name, w, i, variant, a, mode, exact = job
    env = os.environ.copy()
    env.pop("C4_EXTRA", None)
    env.pop("C4_PREP", None)
    if a & 1:
        env["C4_EXTRA"] = "1"
    if a & 2:
        env["C4_PREP"] = str(SIZES[name])
    exe = binary(args.work, variant, layout)
    cmd = [str(exe), str(args.inputs / (name + ".bz2")), str(w), mode]
    if exact:
        cmd.append(str(args.inputs / name))
    start = resource.getrusage(resource.RUSAGE_CHILDREN)
    throttled = us()
    stolen = steal()
    begin = time.monotonic_ns()
    child = subprocess.run(cmd, capture_output=True, env=env, timeout=150)
    elapsed = time.monotonic_ns() - begin
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    throttle = us() - throttled
    stolen = steal() - stolen
    if child.returncode or child.stdout.startswith(b"ERROR"):
        raise RuntimeError((job, child.returncode, child.stdout, child.stderr[-1200:]))
    fields = child.stdout.decode().split()
    assert len(fields) == 9 and int(fields[6]) == SIZES[name], (job, fields)
    if mode == "direct":
        assert int(fields[7]) == 0, (job, fields)
    assert hashes.setdefault(name, fields[8]) == fields[8], (job, fields)
    path = "-"
    if variant in ("diagnostic", "dose"):
        assert b" return " in child.stderr
        path = f"traces/{phase}-{index:03d}.gz"
        (args.output / path).write_bytes(gzip.compress(child.stderr, compresslevel=4, mtime=0))
    else:
        assert not child.stderr
    return [
        phase,
        layout,
        name,
        w,
        i,
        index,
        variant,
        a & 1,
        a >> 1,
        mode,
        int(exact),
        *fields,
        round((end.ru_utime - start.ru_utime) * 1e6),
        round((end.ru_stime - start.ru_stime) * 1e6),
        elapsed,
        throttle,
        stolen,
        path,
    ]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("work", type=Path)
    ap.add_argument("inputs", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument(
        "phases", nargs="+", choices=["main", "over", "guards", "checks", "verify", "dose"]
    )
    args = ap.parse_args()
    (args.output / "traces").mkdir(exist_ok=True, parents=True)
    hashes = {}
    for name, compressed, _, decoded in CASES:
        assert sha(args.inputs / (name + ".bz2")) == compressed
        assert sha(args.inputs / name) == decoded
    for phase in args.phases:
        jobs = list(schedule(phase))
        out = args.output / (phase + ".tsv")
        with out.open("x", buffering=1) as f:
            table = csv.writer(f, delimiter="\t", lineterminator="\n")
            table.writerow(FIELDS)
            for index, job in enumerate(jobs):
                row = run(args, phase, index, job, hashes)
                assert len(row) == len(FIELDS)
                table.writerow(row)
                if not index % 10 or index + 1 == len(jobs):
                    print(
                        time.strftime("%T", time.gmtime()),
                        phase,
                        index + 1,
                        len(jobs),
                        " ".join(str(x) for x in job),
                        row[11],
                        flush=True,
                    )


if __name__ == "__main__":
    main()
