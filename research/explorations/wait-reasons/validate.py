#!/usr/bin/env python3
"""The dry run of `bench-wait-reasons-i9` (bench/ab_recipe_ci.py): no timing decides anything here. The tests pass, both builds
take the instrument and compile, and every lever and sink gives one output for a file made here."""
import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import run  # noqa: E402

spec = importlib.util.spec_from_file_location("recalibration_validate", run.ROOT / "research/cost-map/recalibration/validate.py")
shared_validate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shared_validate)


def main() -> None:
    subprocess.run([sys.executable, "-B", str(HERE / "test_score.py")], check=True)
    for sha in run.PLAN["builds"].values():
        subprocess.run(["git", "-C", str(run.ROOT), "fetch", "-q", "--no-tags", "origin", sha], check=True)
    (run.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=run.ROOT / "target") as t:
        work, hashes, blocks = Path(t), {}, {}
        try:
            path, facts = shared_validate.trial(work)
            for name in run.PLAN["builds"]:
                exe = run.build(work, name)
                for lever, how in run.PLAN["levers"].items():
                    for sink in run.PLAN["sinks"]:
                        for c in run.call(exe, path, facts["out"], how, sink, 2):
                            if hashes.setdefault("", c["hash"]) != c["hash"]:
                                raise SystemExit(f"{name} {lever} {sink}: an output differs")
                            if bool(c["threads"]) != (how["env"].get("WAITS_RECORD") != "0"):
                                raise SystemExit(f"{name} {lever} {sink}: spans for {len(c['threads'])} threads")
                            if c["threads"]:
                                got = sum(x["spans"].get("decode", [0])[0] for x in c["threads"])
                                run.score.whole(c, how["workers"], blocks.setdefault("", got))
                                run.score.reasons(run.score.account(c))
                    print(f"{name} {lever}: the same output", flush=True)
        finally:
            for name in run.PLAN["builds"]:
                subprocess.run(["git", "-C", str(run.ROOT), "worktree", "remove", "--force", str(work / name)], capture_output=True)
    print("bench-wait-reasons-i9: valid")


if __name__ == "__main__":
    main()
