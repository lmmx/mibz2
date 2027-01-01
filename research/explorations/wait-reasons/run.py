#!/usr/bin/env python3
"""The wait-reasons run (README.md): two instrumented builds, seven levers, two files, with and without hashing."""
import argparse
import datetime
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(ROOT / "research/cost-map/recalibration"), str(HERE)]
import instrument  # noqa: E402
import measure as shared  # noqa: E402
import score  # noqa: E402

PLAN = score.PLAN


def build(work: Path, name: str) -> Path:
    tree = work / name
    if tree.exists():
        subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(tree)], check=True)
    shared.sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, PLAN["builds"][name])
    instrument.main(tree)
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = shared.toolchain_of(PLAN["release"])
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "waits_driver"], cwd=tree, env=env, check=True)
    return tree / "target/release/examples/waits_driver"


def call(exe: Path, file: Path, out: int, lever: dict, sink: str, calls: int) -> list[dict]:
    env = {k: v for k, v in os.environ.items() if not k.startswith("WAITS_")} | lever["env"]
    text = subprocess.run([str(exe), str(file), str(lever["workers"]), str(calls), sink, str(out)], env=env, check=True, capture_output=True, text=True).stdout
    return [json.loads(x) for x in text.splitlines()]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/wait-reasons")
    ap.add_argument("--rounds", type=int, default=PLAN["rounds"])
    a = ap.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    files = shared.corpora(a.work / "corpora", tuple(PLAN["files"]))
    exe = {b: build(a.work, b) for b in PLAN["builds"]}
    (a.out / "run.json").write_text(json.dumps({
        "schema": 1, "builds": PLAN["builds"], "recipe_commit": shared.sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(), "rehearsal": a.rounds != PLAN["rounds"],
        "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"), "machine": shared.machine(), "binary_sha256": {b: shared.sha256(e) for b, e in exe.items()}}, indent=1) + "\n")
    jobs = [(b, v, f, s) for f in PLAN["files"] for s in PLAN["sinks"] for v in PLAN["levers"] for b in PLAN["builds"]]
    hashes: dict = {}
    with open(a.out / "rows.jsonl", "w") as out:
        for r in range(a.rounds):
            at = r * 13 % len(jobs)
            for b, v, f, s in (jobs[at:] + jobs[:at])[:: 1 if r % 2 == 0 else -1]:
                got = call(exe[b], files[f], shared.PLAN["files"][f]["out"], PLAN["levers"][v], s, PLAN["calls"])
                if {c["hash"] for c in got} != {hashes.setdefault(f, got[0]["hash"])}:
                    raise SystemExit(f"VOID: {b} {v} {f}: an output differs")
                out.write(json.dumps({"round": r, "build": b, "lever": v, "file": f, "sink": s, "calls": got}) + "\n")
                out.flush()
            print(f"round {r + 1}", flush=True)
    verdict = score.main(a.out)
    (a.out / "outcome.txt").write_text(("REHEARSAL: " if a.rounds != PLAN["rounds"] else "") + verdict + "\n")
    print((a.out / "report.txt").read_text())


if __name__ == "__main__":
    main()
