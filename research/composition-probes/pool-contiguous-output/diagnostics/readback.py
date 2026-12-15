"""Verify #3430 evidence locally and invoke the frozen scorer exactly once."""

import datetime as dt
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path.cwd()
SCREEN = Path("research/composition-probes/pool-contiguous-output")
sys.path.insert(0, str(ROOT / SCREEN))
import score  # noqa: E402

PIN = "a5ae4b37e3a961a3e2a38b159eeaed4508ca7640"
RECIPE = score.RECIPE.stem
CP = score.cooperative


def git(*args):
    return subprocess.check_output(["git", *args])


def require(ok, message):
    if not ok:
        raise ValueError(message)


def receipts(ref, recipe, pin, plan):
    paths = git("ls-tree", "-r", "--name-only", ref, "--", f"receipts/{recipe}/").decode().splitlines()
    require(paths, "no receipts yet")
    attempts = {Path(p).parent.relative_to("receipts").as_posix() for p in paths}
    require(len(attempts) == 1, "expected exactly one attempt")
    attempt = attempts.pop()
    require(re.fullmatch(rf"{re.escape(recipe)}/\d{{8}}T\d{{6}}Z-{pin[:12]}", attempt), "wrong attempt")
    events = {Path(p).stem: json.loads(git("show", f"{ref}:{p}")) for p in paths if p.endswith(".json")}
    return attempt, validate(events, attempt, recipe, pin, plan)


def validate(events, attempt, recipe, pin, plan):
    life = CP.lifecycle()
    status = life.interpret(events, dt.datetime.now(dt.timezone.utc), attempt)
    require(status["cooperative"] and status["state"] == "complete", str(status))
    registration = CP.registration_digest(plan)
    count = plan["batches"]
    first, final = events["started"], events["evidence"]
    require(first["recipe"] == recipe and first["pin"] == pin, "wrong dispatched recipe or pin")
    require(first["investigation"] == plan["investigation"], "wrong investigation")
    require(first["budget_seconds"] == plan["budget_seconds"], "wrong budget")
    require(final["head"] == pin and final["completeness"] == "final", "wrong final receipt")
    for event in (first, final):
        require(event["batches"] == count and event["roles"] == plan["roles"], "wrong batch count or roles")
        require(event["registration"] == registration, "receipt registration mismatch")
    for name, event in events.items():
        require(event["attempt"] == attempt and event["event"] == name, "wrong receipt identity")
    for index in range(count):
        batch = events[f"batch-{index:04d}"]
        require(batch["head"] == pin and batch["overran"] is False, "wrong batch head or overrun")
        require(batch["batch_seconds"] == plan["batch_seconds"], "wrong batch limit")
        require(batch["run"] == f"{attempt}-batch-{index:04d}", "wrong run")
    for key in ("sha256", "bundle", "size", "evidence_commit", "run", "completeness"):
        require(final[key] == batch[key], f"final receipt disagrees with last batch on {key}")
    return final


def archive(ref, final):
    commit = final["evidence_commit"]
    require(re.fullmatch("[0-9a-f]{40}", commit), "invalid evidence commit")
    require(final["bundle"] == final["run"] + ".tar.gz", "wrong bundle")
    git("merge-base", "--is-ancestor", commit, ref)
    raw = git("show", f"{commit}:{final['bundle']}")
    require(len(raw) == final["size"] and hashlib.sha256(raw).hexdigest() == final["sha256"],
            "archive size or SHA-256 mismatch")
    return raw


def unpack(destination, raw, final):
    # Only write the scorer's named, regular files. Never extract paths or links from the archive.
    keep = {"roles.json", "identity.json", "plan.json", "completeness.json"}
    keep.update(f"batch-{i:04d}.{ext}" for i in range(final["batches"]) for ext in ("json", "sha256"))
    folder = Path(final["run"]).name
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tar:
        for member in tar:
            name = Path(member.name).name
            if name in keep:
                require(member.name == folder + "/" + name and member.isfile(), "unexpected member")
                require(name not in seen, "duplicate member")
                (destination / name).write_bytes(tar.extractfile(member).read())
                seen.add(name)
    require(keep == seen, "missing scorer file")
    comp = json.loads((destination / "completeness.json").read_bytes())
    require(comp["attempt"] == final["attempt"], "bundle and receipt refer to different attempts")


def main():
    require(not os.environ.get("COOP_MEASURE_MODULE"), "measurement module override")
    ref = git("rev-parse", "refs/remotes/origin/evidence").decode().strip()
    inputs = [
        score.RECIPE.relative_to(ROOT),
        SCREEN / "score.py",
        "bench/cooperative.py",
        "bench/coop_measure.py",
        "bench/coop_decoder.py",
        "bench/primary_tradeoff.py",
        "frontier/tools/experiment_lifecycle.py",
    ]
    for path in inputs:
        require(Path(path).read_bytes() == git("show", f"{PIN}:{path}"), f"changed local input {path}")
    plan = json.loads(score.RECIPE.read_bytes())
    attempt, final = receipts(ref, RECIPE, PIN, plan)
    raw = archive(ref, final)
    with tempfile.TemporaryDirectory() as temp:
        unpack(Path(temp), raw, final)
        cells = score.read(Path(temp), PIN)
    print(attempt, PIN, final["evidence_commit"], final["sha256"], sep="\n")
    score.report(cells)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        sys.exit(f"NO VERDICT {exc}")
