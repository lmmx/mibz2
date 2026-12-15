"""Recover only an authenticated, completed atomic comparison at the reviewed pin."""

import argparse
import hashlib
import io
import json
import re
import subprocess
import tarfile
from pathlib import Path
from tempfile import TemporaryDirectory

import gap_score as score
from gap_score import need
from stage import ALL, ROOT

RECIPE = "bench-paired-gap-endpoint"
BRANCH = "research/paired-gap-endpoint"
FILES = {
    "commit.txt",
    "toolchain.txt",
    "host.json",
    "lscpu.txt",
    "lscpu-e.txt",
    "attempt.json",
    "build.json",
    "outcome.txt",
    "score.json",
    *(f"stress-{x}.json" for x in ALL),
    *(
        f"{cell}/{name}"
        for cell in ("single", "transfer")
        for name in ("summary.json", "plan.json", "raw_runs.jsonl")
    ),
}


def git(*args):
    """Read a pinned local ref."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def receipt(tip, pin):
    """Require one completed attempt and its three receipts at this pin."""
    files = (
        git("ls-tree", "--name-only", "-r", tip, "--", "receipts/" + RECIPE + "/")
        .decode()
        .splitlines()
    )
    bases = {str(Path(f).parent) for f in files}
    need(len(bases) == 1, "missing or multiple attempts")
    base = bases.pop()
    need(
        re.fullmatch("receipts/" + RECIPE + r"/[0-9]{8}T[0-9]{6}Z-" + pin[:12], base),
        "attempt path",
    )
    records = []
    for event in ("started", "ended", "evidence"):
        r = json.loads(git("show", f"{tip}:{base}/{event}.json"))
        need(r["schema"] == 1 and r["event"] == event and r["attempt"] == base[9:], "attempt")
        if event != "evidence":
            need(r["pin"] == pin and r["recipe"] == RECIPE, "role or recipe")
        if event != "ended":
            need(r["repo"] == "lmmx/mibz2", "repo")
        records.append(r)
    start, end, proof = records
    need(
        start["branch"] == BRANCH and not start["args"] and "i9-10900K" in start["host"],
        "host/branch",
    )
    need(
        start["expect_seconds"] == 900 and start["started_at"] == end["started_at"],
        "attempt mismatch",
    )
    need(
        not start.get("cooperative") and end["exit"] == 0 and end["outcome"] == "passed",
        "unsuccessful attempt",
    )
    need(re.fullmatch(r"paired-gap-endpoint/run-[0-9]{8}T[0-9]{6}Z", proof["run"]), "run name")
    need(proof["bundle"] == proof["run"] + ".tar.gz", "bundle path")
    return proof


def recover(tip, proof):
    """Authenticate the archived bytes both ways before reading fixed names."""
    ref = proof["evidence_commit"]
    path = proof["bundle"]
    need(re.fullmatch("[a-f0-9]{40}", ref), "archive commit")
    git("merge-base", "--is-ancestor", ref, tip)
    data = git("show", f"{ref}:{path}")
    sha = hashlib.sha256(data).hexdigest()
    need(sha == proof["sha256"] and len(data) == proof["size"], "digest")
    need(git("show", f"{ref}:{path}.sha256").decode().split() == [sha, Path(path).name], "sidecar")
    return data


def check(data, run, pin):
    """Extract only ordinary bounded members to fresh fixed paths and rescore."""
    selected = {Path(run).name + "/" + x: x for x in FILES}
    with TemporaryDirectory() as tmp, tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        dest = Path(tmp)
        seen = set()
        for m in tar:
            if m.name not in selected:
                continue
            name = selected[m.name]
            need(name not in seen and m.isfile() and 0 < m.size < 50 * 1024 * 1024, "bad member")
            fp = tar.extractfile(m)
            need(fp is not None, "unreadable member")
            (dest / name).parent.mkdir(parents=True, exist_ok=True)
            (dest / name).write_bytes(fp.read())
            seen.add(name)
        need(seen == FILES, "incomplete archive")
        need((dest / "commit.txt").read_text().strip() == pin, "unexpected archive pin")
        need((dest / "toolchain.txt").read_text().startswith("rustc 1.99.1 "), "toolchain")
        result = score.read(dest, pin, True)
        need(result == score.load(dest / "score.json"), "score mismatch")
        need((dest / "outcome.txt").read_text().strip() == result["decision"], "disposition")
        return result


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("pin")
    args = a.parse_args()
    need(git("rev-parse", "HEAD").decode().strip() == args.pin, "run at reviewed head")
    need(not git("status", "--porcelain"), "clean checkout required")
    tip = git("rev-parse", "origin/evidence").decode().strip()
    proof = receipt(tip, args.pin)
    result = check(recover(tip, proof), proof["run"], args.pin)
    print(json.dumps({"receipt": proof, "score": result, "evidence_head": tip}, indent=2))
