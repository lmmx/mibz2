#!/usr/bin/env python3
"""The cache-or-traffic run (README.md): the in-memory pool on five cores beside a decode, beside held cache and beside moved memory."""
import argparse
import datetime
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(ROOT / "research/cost-map/recalibration"), str(HERE)]
import measure as shared  # noqa: E402
import score  # noqa: E402

PLAN = score.PLAN
shared.PLAN["files"].update(json.loads((ROOT / "research/explorations/critical-path-model/i9/plan.json").read_text())["files"])
FILES = shared.PLAN["files"]
LIFE = 120  # seconds of processor time a neighbour's processor may take: should this process be killed outright, they end by themselves


def build(work: Path) -> Path:
    tree = work / "release"
    if tree.exists():
        subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(tree)], check=True)
    shared.sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, PLAN["commit"])
    shutil.copy2(HERE / "driver.rs", tree / "examples/ct_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = shared.toolchain_of(PLAN["release"])
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "ct_driver"], cwd=tree, env=env, check=True)
    return tree / "target/release/examples/ct_driver"


def ticks(pid: int) -> float:
    """seconds of processor time of a live process, all its threads"""
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")


class Beside:
    """One neighbour process on its own processors, working before the measured process starts and until after it ends"""

    def __init__(self, command: list[str] | None, log: Path):
        self.command, self.log, self.proc = command, log, None

    def __enter__(self):
        try:
            return self.start()
        except BaseException:  # (a signal's exit too: `with` does not call __exit__ for these)
            self.__exit__()
            raise

    def start(self):
        if self.command:
            cpus = PLAN["beside_cpus"]
            with open(self.log, "w") as f:
                self.proc = subprocess.Popen(["prlimit", f"--cpu={LIFE * len(cpus)}", "taskset", "-c", ",".join(map(str, cpus)), *self.command], stdout=f)
            until = time.monotonic() + 60
            while not self.log.read_text().count("\n"):  # (its first timed call has ended, or its buffers are in place)
                if time.monotonic() > until or self.proc.poll() is not None:
                    raise SystemExit("VOID: the neighbour did not start")
                time.sleep(0.02)
            self.from_ = (time.monotonic(), ticks(self.proc.pid))
        return self

    def report(self) -> dict:
        alive = self.proc is not None and self.proc.poll() is None
        busy = (ticks(self.proc.pid) - self.from_[1]) / (time.monotonic() - self.from_[0]) if alive else 0.0
        first = self.log.read_text().splitlines()[0] if alive else ""
        return {"beside_alive": alive, "beside_busy": busy, "beside_route": json.loads(first)["route"] if first.startswith("{") else None}

    def __exit__(self, *_):
        if self.proc:
            self.proc.kill()
            self.proc.wait()


def measured(*command) -> list[dict]:
    env = os.environ | {"BESIDE_CPUS": ",".join(map(str, PLAN["beside_cpus"]))}
    return [json.loads(x) for x in shared.sh("taskset", "-c", PLAN["cpus"], *command, env=env).splitlines()]


def cover(exe: Path, log: Path) -> dict:
    """a holder of far more than the cache has, by itself: how much of what it reads from memory its own miss count sees"""
    with Beside([str(exe), "hold", str(len(PLAN["beside_cpus"])), str(1024 * PLAN["cover_mib"])], log):
        probe = measured(exe, "probe", PLAN["probe_ms"])[0]
    if PLAN.get("rehearsal"):
        probe |= {"reads": 64_000_000, "writes": 0, "l3_hit": 0, "l3_miss": 0, "beside_miss": 900_000}
    if any(probe[n] is None for n in score.COUNTS):
        raise SystemExit("VOID: a counter is missing")
    return {"arm": "cover", "probe": probe}


def cell(exe: Path, paths: dict[str, Path], arm: str, file: str, hashes: dict, log: Path) -> dict:
    how, threads = PLAN["arms"][arm], str(len(PLAN["beside_cpus"]))

    def decode(calls):
        # (on the i9 the release's own dispatch chooses the decoder; a rehearsal elsewhere has to say which)
        return [str(exe), "decode", str(paths[file]), str(PLAN["threads"]), str(calls), str(FILES[file]["out"]), *([PLAN["route"].removeprefix("pool ")] if PLAN.get("rehearsal") else [])]

    beside = {None: None, "decode": decode(1_000_000), "hold": [str(exe), "hold", threads, str(1024 * how["dose"])], "move": [str(exe), "move", threads, str(1000 * how["dose"])]}[how["kind"]]
    with Beside(beside, log) as b:
        probe = measured(exe, "probe", PLAN["probe_ms"])[0]
        calls = measured(*decode(PLAN["calls"]))
        row = {"arm": arm, "file": file, "probe": probe, "calls": calls, **b.report()}
    if {c["hash"] for c in calls} != {hashes.setdefault(file, calls[0]["hash"])}:
        raise SystemExit(f"VOID: {arm} {file}: an output differs")
    if PLAN.get("rehearsal"):
        invent(row, how)
    # (at once, not after every round)
    if any(c["route"] != PLAN["route"] for c in calls) or row["beside_route"] not in (None, PLAN["route"]):
        raise SystemExit(f"VOID: {arm} ran {calls[0]['route']} beside {row['beside_route']}, not {PLAN['route']}")
    if missing := [n for c in (probe, *calls) for n in score.COUNTS if c[n] is None]:
        raise SystemExit(f"VOID: {arm}: no count of {missing[0]}")
    return row


def invent(row: dict, how: dict) -> None:
    """made-up counts, for a rehearsal on a machine without them: they only take the scorer through its steps"""
    hold, move = (how["dose"] if how["kind"] == k else 0 for k in ("hold", "move"))
    other = 8 if how["kind"] == "decode" else 0
    for c in (row["probe"], *row["calls"]):
        own = 0 if c is row["probe"] else 6
        c |= {"reads": int((own + move + other) * c["ms"] * 7e5), "writes": int((own + move + other) * c["ms"] * 3e5), "l3_hit": 1, "l3_miss": int(1e6 * (1 + hold / 4 + other / 4)), "beside_miss": int((move + other) * c["ms"] * 1e4)}


def rehearse() -> None:
    """a rehearsal on four processors: two for the decoder, two for its neighbours"""
    PLAN.update(beside_cpus=[2, 3], cpus="0-1", least_busy=1.5, rehearsal=True)


def stop(number, _frame) -> None:
    raise SystemExit(f"stopped by signal {number}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/cache-or-traffic")
    ap.add_argument("--rounds", type=int, default=PLAN["rounds"])
    ap.add_argument("--small-machine", action="store_true")
    a = ap.parse_args()
    rehearsal = a.small_machine or a.rounds != PLAN["rounds"]
    if a.small_machine:
        rehearse()
    for n in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(n, stop)
    a.work.mkdir(parents=True, exist_ok=True)
    paths, exe = shared.corpora(a.work / "corpora", tuple(PLAN["files"])), build(a.work)
    (a.out / "run.json").write_text(json.dumps({
        "schema": 1, "commit": PLAN["commit"], "recipe_commit": shared.sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(), "rehearsal": rehearsal, "invented_counts": a.small_machine,
        "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"), "machine": shared.machine(), "binary_sha256": shared.sha256(exe)}, indent=1) + "\n")
    jobs = [(x, f) for f in PLAN["files"] for x in PLAN["arms"]]
    hashes: dict = {}
    with open(a.out / "rows.jsonl", "w") as out:
        for r in range(a.rounds):
            out.write(json.dumps({"round": r, **cover(exe, a.out / "beside.log")}) + "\n")
            at = r * 7 % len(jobs)
            for x, f in (jobs[at:] + jobs[:at])[:: 1 if r % 2 == 0 else -1]:
                out.write(json.dumps({"round": r, **cell(exe, paths, x, f, hashes, a.out / "beside.log")}) + "\n")
                out.flush()
            print(f"round {r + 1}", flush=True)
    (a.out / "beside.log").unlink(missing_ok=True)
    verdict = score.main(a.out)
    (a.out / "outcome.txt").write_text(("REHEARSAL: " if rehearsal else "") + verdict + "\n")
    print((a.out / "report.txt").read_text())


if __name__ == "__main__":
    main()
