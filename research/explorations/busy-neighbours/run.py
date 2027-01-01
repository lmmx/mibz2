#!/usr/bin/env python3
"""The busy-neighbours run (README.md): a four-thread decode alone, beside spinning cores and beside another decode, against ten threads."""
import argparse
import datetime
import json
import os
import shutil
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
DRIVER = ROOT / "research/explorations/service-cost-transfer/driver.rs"
shared.PLAN["files"].update(json.loads((ROOT / "research/explorations/critical-path-model/i9/plan.json").read_text())["files"])
FILES = shared.PLAN["files"]


def build(work: Path) -> Path:
    tree = work / "release"
    if tree.exists():
        subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(tree)], check=True)
    shared.sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, PLAN["commit"])
    shutil.copy2(DRIVER, tree / "examples/sct_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = shared.toolchain_of(PLAN["release"])
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "sct_driver"], cwd=tree, env=env, check=True)
    return tree / "target/release/examples/sct_driver"


def ticks(pid: int) -> float:
    """seconds of processor time of a live process, all its threads"""
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")


class Beside:
    """Neighbours on their own processors, working before the measured process starts and until after it ends"""

    def __init__(self, kind: str | None, command: list[str], log: Path):
        self.kind, self.command, self.log, self.procs = kind, command, log, []

    def __enter__(self):
        cpus = PLAN["beside_cpus"]
        if self.kind == "spin":
            self.procs = [subprocess.Popen(["taskset", "-c", str(c), "sh", "-c", "while :; do :; done"]) for c in cpus]
            time.sleep(0.2)
        elif self.kind == "decode":
            with open(self.log, "w") as f:
                self.procs = [subprocess.Popen(["taskset", "-c", ",".join(map(str, cpus)), *self.command], stdout=f)]
            until = time.monotonic() + 60
            while not self.log.read_text().count("\n"):  # (its first timed call has ended)
                if time.monotonic() > until or self.procs[0].poll() is not None:
                    self.__exit__()
                    raise SystemExit("VOID: the neighbour did not start")
                time.sleep(0.02)
        self.from_ = (time.monotonic(), sum(ticks(p.pid) for p in self.procs))
        return self

    def report(self) -> dict:
        alive = all(p.poll() is None for p in self.procs)
        busy = (sum(ticks(p.pid) for p in self.procs) - self.from_[1]) / (time.monotonic() - self.from_[0]) if alive and self.procs else 0.0
        return {"beside_alive": alive, "beside_busy": busy}

    def __exit__(self, *_):
        for p in self.procs:
            p.kill()
            p.wait()


def cell(exe: Path, paths: dict[str, Path], contract: str, arm: str, file: str, hashes: dict, log: Path) -> dict:
    how = PLAN["arms"][arm]

    def command(calls, contract=contract):
        return [str(exe), str(paths[file]), contract, str(how["threads"]), str(calls), str(FILES[file]["out"])]

    # (the neighbour is the in-memory reader for every contract: `decode_parallel`'s driver stops between calls to hash)
    with Beside(how["beside"], command(1_000_000, "memory"), log) as b:
        pin = ["taskset", "-c", how["cpus"]] if how["cpus"] else []
        got = [json.loads(x) for x in shared.sh(*pin, *command(PLAN["calls"][str(how["threads"])])).splitlines() if x.startswith("{")]
        beside = b.report()
    if {r["hash"] for r in got} != {hashes.setdefault(file, got[0]["hash"])}:
        raise SystemExit(f"VOID: {contract} {arm} {file}: an output differs")
    return {"contract": contract, "arm": arm, "file": file, "ms": [r["ms"] for r in got], "cpu": [r["cpu"] for r in got], **beside}


def small_machine() -> None:
    """a rehearsal on four processors: two for the decoder, two for its neighbours"""
    PLAN["beside_cpus"], PLAN["beside_busy"] = [2, 3], {"spin": 2.0, "decode": 1.9}
    for how in PLAN["arms"].values():
        how["cpus"] = {"0-4": "0-1", "0-9": "0-3", None: None}[how["cpus"]]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/busy-neighbours")
    ap.add_argument("--rounds", type=int, default=PLAN["rounds"])
    ap.add_argument("--small-machine", action="store_true")
    a = ap.parse_args()
    if a.small_machine:
        small_machine()
    a.work.mkdir(parents=True, exist_ok=True)
    paths, exe = shared.corpora(a.work / "corpora", tuple(PLAN["files"])), build(a.work)
    (a.out / "run.json").write_text(json.dumps({
        "schema": 1, "commit": PLAN["commit"], "recipe_commit": shared.sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(), "rehearsal": a.small_machine or a.rounds != PLAN["rounds"],
        "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"), "machine": shared.machine(), "binary_sha256": shared.sha256(exe)}, indent=1) + "\n")
    jobs = [(c, x, f) for c, arms in PLAN["cells"].items() for f in PLAN["files"] for x in arms]
    hashes: dict = {}
    with open(a.out / "rows.jsonl", "w") as out:
        for r in range(a.rounds):
            at = r * 7 % len(jobs)
            for c, x, f in (jobs[at:] + jobs[:at])[:: 1 if r % 2 == 0 else -1]:
                out.write(json.dumps({"round": r, **cell(exe, paths, c, x, f, hashes, a.out / "beside.log")}) + "\n")
                out.flush()
            print(f"round {r + 1}", flush=True)
    (a.out / "beside.log").unlink(missing_ok=True)
    verdict = score.main(a.out)
    (a.out / "outcome.txt").write_text(("REHEARSAL: " if a.small_machine or a.rounds != PLAN["rounds"] else "") + verdict + "\n")
    print((a.out / "report.txt").read_text())


if __name__ == "__main__":
    main()
