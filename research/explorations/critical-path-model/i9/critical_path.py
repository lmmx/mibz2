#!/usr/bin/env python3
"""The critical-path run on the i9 (../README.md): four parts, all against `../frozen.json`.

- walls: the unmodified release, every contract and worker count, on the calibration's x4 and the three held-out files
- interventions: `held.patch`'s build, each change beside the same build with nothing changed
- copies: 1 to 10 processes of one-thread `decode`, a core each, which share memory and no schedule
- account: the release again, with every thread's time on and off a processor

It changes no setting of the machine's and writes only to its own folder. `score.py` reads it.
"""
import argparse
import collections
import datetime
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent), str(ROOT / "research/cost-map/recalibration")]
import measure as shared  # noqa: E402  (the release's corpora and machine record)
import predict  # noqa: E402

PLAN = json.loads((HERE / "plan.json").read_text())
FROZEN = json.loads((HERE.parent / "frozen.json").read_text())
FILES = {**shared.PLAN["files"], **PLAN["files"]}
CHANGES = {i["id"]: i for i in predict.INTERVENTIONS}
ENV = {"limit": ("HELD_LIMIT", lambda v: round(100 * v)), "scan_us": ("HELD_SCAN_US", int), "work_us": ("HELD_WORK_US", int), "consume_us": ("HELD_CONSUME_US", int)}


def build(work: Path, patch: bool) -> Path:
    """The release's tree at its tag with this run's driver in it, and `held.patch` on it or nothing"""
    tree = work / ("held" if patch else "release")
    if tree.exists():
        subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(tree)], check=True)
    shared.sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, PLAN["commit"])
    if patch:
        shared.sh("git", "-C", tree, "apply", HERE.parent / "held.patch")
    shutil.copy2(HERE / "driver.rs", tree / "examples/cp_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = shared.toolchain_of(PLAN["release"])
    if os.environ.get("CP_CORES"):
        env["RUSTFLAGS"] = "--cfg recal_machine"  # rehearsal off the i9 only
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "cp_driver"], cwd=tree, env=env, check=True)
    changed = shared.sh("git", "-C", tree, "status", "--porcelain", "--", "src", "Cargo.toml", "build.rs", ".cargo")
    if bool(changed) != patch:
        raise SystemExit(f"VOID: the tree is not what it should be: {changed or 'nothing changed'}")
    return tree / "target/release/examples/cp_driver"


class Calls:
    def __init__(self, out: Path, files: dict[str, Path], perf: str):
        self.out, self.files, self.perf, self.hash = out, files, perf, {}

    def command(self, exe: Path, contract: str, threads: int, file: str, calls: int) -> list[str]:
        cores = [os.environ["CP_CORES"]] if os.environ.get("CP_CORES") else []
        return [str(exe), str(self.files[file]), contract, str(threads), str(calls), str(FILES[file]["out"]), *cores]

    def read(self, text: str, file: str) -> list[dict]:
        rows = [json.loads(x) for x in text.splitlines() if x.startswith("{")]
        want = self.hash.setdefault(file, FILES[file].get("hash") or (rows[0]["hash"] if rows else None))
        if not rows or any(r["hash"] != want for r in rows):
            raise SystemExit(f"VOID: {file}: an output differs")
        return rows

    def run(self, exe, contract, threads, file, calls, change=None) -> list[dict]:
        env = dict(os.environ)
        for k, v in (change or {}).items():
            name, form = ENV[k]
            env[name] = str(form(v))
        return self.read(shared.sh(*self.command(exe, contract, threads, file, calls), env=env), file)


SWITCH = re.compile(r"^\s*(.*?)\s+(\d+)\s+(\d+)\.(\d{9}):\s+PERF_RECORD_(SWITCH (IN|OUT)( preempt)?|EXIT|FORK\(\d+:(\d+)\))")


def account(lines, calls: list[tuple[int, int]]) -> list[dict]:
    """Each call's threads by role: ms on a processor, ms off it waiting, ms off it while able to run; and the
    call's head (to the first decoding thread) and tail (from the last thread but the caller's leaving)."""
    spans, state, names = collections.defaultdict(list), {}, {}
    for line in lines:
        m = SWITCH.match(line)
        if not m:
            continue
        name, tid, at = m[1], int(m[2]), int(m[3]) * 10**9 + int(m[4])
        names[tid] = name
        if m[8]:
            state[int(m[8])] = ("able", at)  # made, not yet run
            continue
        was = state.get(tid)
        if was:
            spans[tid].append((was[1], at, was[0]))
        state[tid] = ("on", at) if m[6] == "IN" else ("able" if m[7] else "gone" if m[5] == "EXIT" else "off", at)
    caller, got = min(names), []
    for t0, t1 in calls:
        roles = collections.defaultdict(lambda: collections.Counter())
        first, last, left = t1, t0, []
        named = any(names[t] == "mibz2-scan" and any(b > t0 and a < t1 for a, b, _ in s) for t, s in spans.items())
        for tid, s in spans.items():
            inside = [(max(a, t0), min(b, t1), k) for a, b, k in s if b > t0 and a < t1 and k != "gone"]
            on = [x for x in inside if x[2] == "on"]
            if not on:
                continue
            name = names[tid]
            # the streaming route names its workers; beside them are its input's feeder and the copiers
            role = "caller" if tid == caller else "scanner" if name == "mibz2-scan" else "worker" if named == name.startswith("mibz2-") and name != "mibz2-read" else "helper"
            r = roles[role]
            r["threads"] += 1
            for a, b, k in inside:
                r[k] += (b - a) / 1e6
            if role == "worker":
                left.append((on[0][0], on[-1][1], sum(b - a for a, b, _ in on) / 1e6))
        # the search's threads are gone before the decoding threads start
        decoding = [x for x in left if x[1] - x[0] > 0.3 * (t1 - t0)]
        if decoding:
            first, last = min(x[0] for x in decoding), max(x[1] for x in decoding)
        got.append({"ms": (t1 - t0) / 1e6, "head": (first - t0) / 1e6, "tail": (t1 - last) / 1e6,
                    "roles": {k: dict(v) for k, v in roles.items()}})
    return got


def trace(c: Calls, exe, contract, threads, file, calls) -> list[dict]:
    data = c.out / "perf.data"
    text = shared.sh(c.perf, "record", "-q", "--switch-events", "-e", "cpu-clock", "-F", "100", "-k", "CLOCK_MONOTONIC", "-o", data, "--", *c.command(exe, contract, threads, file, calls))
    rows = c.read(text, file)
    lines = shared.sh(c.perf, "script", "-i", data, "--ns", "--show-switch-events", "--show-task-events", "--show-lost-events", "-F", "comm,tid,time,event", stderr=subprocess.DEVNULL)
    data.unlink()
    if "PERF_RECORD_LOST" in lines:
        raise SystemExit("VOID: the scheduler's record lost events")
    return account(lines.splitlines(), [(r["t0"], r["t1"]) for r in rows])


def copies(c: Calls, exe, n: int, file: str, calls: int) -> dict:
    """User time and cycles a process for `calls` whole decodes, with n processes on n cores at once"""
    cpus = sorted(os.sched_getaffinity(0))[:n]
    made = []
    for i, cpu in enumerate(cpus):
        err = c.out / f"stat-{i}"
        made.append((err, subprocess.Popen(["taskset", "-c", str(cpu), c.perf, "stat", "-x,", "-o", str(err), "-e", "cycles:u,instructions:u,user_time", "--",
                                            *c.command(exe, "one", 1, file, calls)], stdout=subprocess.PIPE, text=True)))
    rows = []
    for err, p in made:
        text = p.communicate()[0]
        if p.returncode:
            raise SystemExit("VOID: a copy failed")
        r = c.read(text, file)
        stat = {x.split(",")[2]: x.split(",")[0] for x in err.read_text().splitlines() if x.count(",") > 3}
        rows.append({"ms": [x["ms"] for x in r], "stat": stat})
        err.unlink()
    return {"copies": n, "processes": rows}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/critical-path")
    ap.add_argument("--rounds", type=int, help="in place of every part's own (rehearsal)")
    ap.add_argument("--perf", default=shutil.which("perf"))
    a = ap.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    if json.loads(json.dumps(predict.frozen())) != FROZEN:
        raise SystemExit("VOID: frozen.json is not what predict.py gives")
    if not a.perf or not shared.perf_can(a.perf, "cpu-clock"):
        raise SystemExit("VOID: perf cannot be used here")
    shared.PLAN["files"].update(PLAN["files"])
    names = ("x4", "c05", *predict.HELD)
    files = shared.corpora(a.work / "corpora", names)
    exe = {False: build(a.work, False), True: build(a.work, True)}
    c, turn = Calls(a.out, files, a.perf), lambda jobs, r: (jobs[r % len(jobs):] + jobs[: r % len(jobs)])[:: 1 if r % 2 == 0 else -1]
    record = {"schema": 1, "release": PLAN["release"], "commit": PLAN["commit"], "recipe_commit": shared.sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(),
              "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"), "machine": shared.machine(),
              "frozen_sha256": shared.sha256(HERE.parent / "frozen.json"), "binaries": {("held" if k else "release"): shared.sha256(v) for k, v in exe.items()},
              "rustc": shared.sh("rustc", f"+{shared.toolchain_of(PLAN['release'])}", "-V").strip(), "rehearsal": bool(os.environ.get("CP_CORES")) or bool(a.rounds)}
    (a.out / "run.json").write_text(json.dumps(record, indent=1) + "\n")
    out = open(a.out / "rows.jsonl", "w")

    def put(**row):
        out.write(json.dumps(row) + "\n")
        out.flush()

    rounds = lambda part: a.rounds or PLAN["rounds"][part]  # noqa: E731
    calls = lambda t: PLAN["calls"][str(t)]  # noqa: E731
    cells = [(f, k, t) for f in ("x4", *predict.HELD) for k in predict.CONTRACTS for t in predict.THREADS]
    for r in range(rounds("walls")):
        for f, k, t in turn(cells, r * 7):
            put(part="walls", round=r, file=f, contract=k, threads=t, ms=[x["ms"] for x in c.run(exe[False], k, t, f, calls(t))])
        print(f"walls: round {r + 1}", flush=True)
    pairs = [(i, *cell) for i in CHANGES for cell in CHANGES[i]["cells"]]
    for r in range(rounds("interventions")):
        for n, (i, k, t, f) in enumerate(turn(pairs, r * 5)):
            both = {}
            for changed in ((False, True) if (r + n) % 2 == 0 else (True, False)):
                both[changed] = [x["ms"] for x in c.run(exe[True], k, t, f, calls(t), CHANGES[i]["change"] if changed else None)]
            put(part="interventions", round=r, id=i, contract=k, threads=t, file=f, base=both[False], changed=both[True])
        print(f"interventions: round {r + 1}", flush=True)
    for r in range(rounds("copies")):
        for n in turn([n for n in PLAN["copies"]["counts"] if n <= len(os.sched_getaffinity(0))], r):
            put(part="copies", round=r, **copies(c, exe[False], n, PLAN["copies"]["file"], PLAN["copies"]["calls"]))
        print(f"copies: round {r + 1}", flush=True)
    for r in range(rounds("account")):
        for k, t in turn([(k, t) for k in predict.CONTRACTS for t in PLAN["account"]["threads"]], r):
            put(part="account", round=r, contract=k, threads=t, file=PLAN["account"]["file"], calls=trace(c, exe[False], k, t, PLAN["account"]["file"], PLAN["account"]["calls"]))
        print(f"account: round {r + 1}", flush=True)
    out.close()
    import score
    text, verdict = score.main(a.out)
    (a.out / "report.txt").write_text(text)
    (a.out / "outcome.txt").write_text(("REHEARSAL: " if record["rehearsal"] else "") + verdict + "\n")
    print(text)


if __name__ == "__main__":
    main()
