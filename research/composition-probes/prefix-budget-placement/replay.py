"""Verify the returned i9 evidence at the exact run pin, then replay the frozen scorer."""

import hashlib
import io
import json
import subprocess as sp
import sys
import tarfile
import tempfile
from pathlib import Path

PIN = "efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96"
COMMIT = "02f06ceb6f2936b5209e15e102db653f9bbeb3b3"
DIGEST = "ea0ef372bd25ff06f504ffcbe11a50607604c05fa63ae2169885faf5acc3cd68"
REG = "1223eb540efcc5d8484fb2fac185546a8701d1a79872fe798ec785008f7508c6"
RECIPE = "bench-prefix-budget-placement-i9"
ATTEMPT = RECIPE + "/20261215T213743Z-efc1abc5cc8e"
STUDY = "research/composition-probes/prefix-budget-placement"


def git(*args):
    return sp.check_output(["git", *args])


def receipt(key):
    r = json.loads(git("show", f"origin/evidence:receipts/{ATTEMPT}/{key}.json"))
    assert r["attempt"] == ATTEMPT and r["event"] == key
    return r


def archive(r, index, dest):
    key = f"{ATTEMPT}-batch-{index:04d}.tar.gz"
    revision = r["evidence_commit"]
    assert r["bundle"] == key and r["head"] == PIN and r["registration"] == REG
    git("merge-base", "--is-ancestor", revision, "origin/evidence")
    raw = git("show", f"{revision}:{key}")
    assert len(raw) == r["size"] and hashlib.sha256(raw).hexdigest() == r["sha256"]
    assert git("show", f"{revision}:{key}.sha256").decode().split() == [r["sha256"], Path(key).name]
    directory = Path(key).name.removesuffix(".tar.gz")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for item in tf:
            assert item.isfile() or item.isdir()
            path = Path(item.name)
            assert path.parts[0] == directory and ".." not in path.parts
        tf.extractall(dest, filter="data")
    return dest / directory


def replay(dest):
    assert __debug__ and git("rev-parse", "HEAD").decode().strip() == PIN
    sys.path.insert(0, STUDY)
    import physical as frozen

    plan = json.loads(frozen.REG.read_text())
    assert frozen.coop.registration_digest(plan) == REG
    end, final = receipt("ended"), receipt("evidence")
    assert end["pin"] == PIN and end["exit"] == 0 and end["outcome"] == "passed"
    assert final["completeness"] == "final" and final["batches"] == 2
    assert final["evidence_commit"] == COMMIT and final["sha256"] == DIGEST
    assert final["roles"] == plan["roles"]
    total = 0
    binaries = None
    for index in (0, 1):
        key = f"batch-{index:04d}"
        entry = receipt(key)
        assert entry["index"] == index and not entry["overran"]
        if index == 1:
            for k in ["bundle", "registration", "evidence_commit", "sha256", "head", "size"]:
                assert entry[k] == final[k]
        tree = archive(entry, index, dest)
        raw = (tree / (key + ".json")).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == (tree / (key + ".sha256")).read_text()
        if index == 0:
            first = raw
        else:
            assert (tree / "batch-0000.json").read_bytes() == first
        row = json.loads(raw)
        assert 0 < row["effort_seconds"] == entry["effort_seconds"] <= plan["batch_seconds"]
        total += row["effort_seconds"]
        assert len(row["samples"]) == 240 and all(not s["err"] for s in row["samples"])
        machine = row["machine"]
        env = machine["env"]
        assert env["cores"] == 10 and sorted(env["cpus_allowed"]) == list(range(20))
        assert env["cpu_quota"]["state"] == "unlimited" and machine["host"] == "louis-3xs"
        assert binaries is None or binaries == machine["executables"]
        binaries = machine["executables"]
    assert total <= plan["budget_seconds"] == plan["investigation_budget_seconds"] == 2400
    sp.run([sys.executable, "-B", f"{STUDY}/physical.py", tree, PIN], check=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Use normal Python with assertions enabled.")
    with tempfile.TemporaryDirectory() as td:
        replay(Path(td))
