"""Read a pinned receipt from a locally fetched evidence branch and replay its gate."""

from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

from score import score

PARENT = "bench-retained-rank-stack-x4-default-i9"
PARENT_PIN = "274223792c2c95458e660e33a7be8a3f9be3497b"
RECIPE = "bench-representation-constructors-i9"


def git(*args):
    """Read a locally fetched Git object or fail."""
    return subprocess.check_output(["git", *args], cwd=Path(__file__).resolve().parent)


def require(ok, label):
    """Reject unverifiable evidence even under optimized Python."""
    if not ok:
        raise ValueError(label)


def receipt(recipe, pin, tip):
    """Verify one ended attempt and return its original or recomputed prices."""
    require(re.fullmatch("[0-9a-f]{40}", pin), "need exact pin")
    path = "receipts/" + recipe
    files = git("ls-tree", "--full-tree", "-r", "--name-only", tip, path).decode().splitlines()
    attempts = {f.split("/")[2] for f in files if f.split("/")[2].endswith("-" + pin[:12])}
    require(
        len(attempts) == 1, f"expected one attempt for {recipe} at {pin}, found {len(attempts)}"
    )
    attempt = recipe + "/" + attempts.pop()
    for event in ("started", "ended", "evidence"):
        f = f"receipts/{attempt}/{event}.json"
        require(f in files, f"missing {event}")
        obj = json.loads(git("show", f"{tip}:{f}"))
        require(obj["event"] == event and obj["attempt"] == attempt, event)
        if event != "evidence":
            require(obj["pin"] == pin and obj["recipe"] == recipe, "wrong pin or recipe")
        if event == "ended":
            require(obj["exit"] == 0, "unsuccessful attempt")
    commit = obj["evidence_commit"]
    require(re.fullmatch("[0-9a-f]{40}", commit), "invalid evidence commit")
    git("merge-base", "--is-ancestor", commit, tip)
    data = git("show", f"{commit}:{obj['bundle']}")
    require(
        len(data) == obj["size"] and sha256(data).hexdigest() == obj["sha256"], "bundle mismatch"
    )
    result = {k: obj[k] for k in ("attempt", "evidence_commit", "sha256", "bundle")}
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as tar:

        def member(name):
            matches = [m for m in tar if m.isfile() and Path(m.name).name == name]
            require(len(matches) == 1 and matches[0].size < 1000000, name)
            return tar.extractfile(matches[0]).read()

        require(member("commit.txt").decode().strip() == pin, "bundle pin")
        if recipe == PARENT:
            s = json.loads(member("score.json"))
            require(
                s["verdict"] == "PASS" and s["rounds"] == 40 and not s["hard_failures"], "parent"
            )
            result["parent"] = {k: s[k] for k in ("cand_med_ms", "base_med_ms", "gmean", "ci95")}
        else:
            require(member("outcome.txt").strip() == b"exit=0", "incomplete")
            with tempfile.TemporaryDirectory() as d:
                for b in ("default", "jcc32"):
                    for suffix in (".tsv", ".check"):
                        (Path(d) / (b + suffix)).write_bytes(member(b + suffix))
                result["laws"] = score(Path(d))
                require(result["laws"] == json.loads(member("laws.json")), "score mismatch")
    return result


if __name__ == "__main__":
    tip = git("rev-parse", "origin/evidence").decode().strip()
    if len(sys.argv) != 2:
        sys.exit("usage: receipts.py parent|FULL_READY_SHA")
    parent = sys.argv[1] == "parent"
    print(
        json.dumps(
            receipt(PARENT if parent else RECIPE, PARENT_PIN if parent else sys.argv[1], tip),
            indent=2,
        )
    )
