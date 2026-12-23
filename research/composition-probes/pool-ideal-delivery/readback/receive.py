"""Verify a returned pool diagnostic, then prepare its rows for independent review."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import analyse
import build
import study
from analyse import digest, require, same

PIN = "6874d0bf1d927eeb85b67949dd9ce24fdcefdff0"
RECIPE = "bench-pool-ideal-delivery"
CANDIDATE = "research/pool-ideal-delivery"
OUTPUT = "pool-ideal-delivery"
FILES = {
    "cell/plan.json",
    "cell/summary.json",
    "cell/collected.txt",
    "cell/raw_runs.jsonl",
    "cell/normalized_rows.jsonl",
    "cell/host.json",
    "score.json",
    "attempt.json",
    "commit.txt",
    "outcome.txt",
    "toolchain.txt",
}


def git(*args: str) -> bytes:
    """Read the local repository, never dispatch a run or mutate a ref."""
    return subprocess.check_output(["git", *args], cwd=build.ROOT)


def receipt(tip: str, *, failed: bool = False) -> dict:
    """Check the exact attempt and its three immutable records on evidence."""
    prefix = f"receipts/{RECIPE}/"
    files = git("ls-tree", "-r", "--name-only", tip, "--", prefix).decode().splitlines()
    attempts = {Path(p).parent.name for p in files}
    require(len(attempts) == 1, f"expected exactly one attempt at {tip}, got {sorted(attempts)}")
    base = attempts.pop()
    require(bool(re.fullmatch(r"[0-9]{8}T[0-9]{6}Z-" + PIN[:12], base)), "wrong attempt")
    attempt = f"{RECIPE}/{base}"
    records = {}
    for key in ("started", "ended", "evidence"):
        path = f"receipts/{attempt}/{key}.json"
        require(path in files, f"no {key} receipt for {attempt}")
        value = json.loads(git("show", f"{tip}:{path}"))
        require(value["event"] == key and same(value["schema"], 1), "invalid receipt")
        require(value["attempt"] == attempt, "different attempts")
        if key != "evidence":
            require(value["recipe"] == RECIPE and value["pin"] == PIN, "different recipe or pin")
        if key != "ended":
            require(value["repo"] == "lmmx/mibz2", "wrong repository")
        records[key] = value
    start, end, proof = (records[k] for k in ("started", "ended", "evidence"))
    require(start["branch"] == CANDIDATE and start["args"] == "", "unexpected queue arguments")
    require("i9-10900K" in start["host"] and start["expect_seconds"] == 1800, "wrong host or cap")
    require(start["started_at"] == end["started_at"], "mismatched receipt start")
    if failed:
        require(type(end["exit"]) is int and end["exit"] > 0, "expected failed exit")
        require(end["outcome"] == "failed", "expected failed attempt")
    else:
        require(same(end["exit"], 0) and end["outcome"] == "passed", "failed attempt")
    require(digest(proof["evidence_commit"], 40), "bad archive commit")
    require(digest(proof["sha256"]), "bad archive digest")
    require(re.fullmatch(OUTPUT + r"/run-[0-9]{8}T[0-9]{6}Z", proof["run"]), "bad run path")
    require(proof["bundle"] == proof["run"] + ".tar.gz", "bad bundle path")
    return proof


def bundle(tip: str, proof: dict) -> bytes:
    """Require both the receipt digest and the archive's committed sidecar."""
    commit, path = proof["evidence_commit"], proof["bundle"]
    git("merge-base", "--is-ancestor", commit, tip)
    data = git("show", f"{commit}:{path}")
    actual = hashlib.sha256(data).hexdigest()
    require(actual == proof["sha256"] and len(data) == proof["size"], "bundle integrity")
    check = git("show", f"{commit}:{path}.sha256").decode().split()
    require(check == [actual, Path(path).name], "archive sidecar")
    return data


def extract(data: bytes, run: str, dest: Path, *, failed: bool = False):
    """Read named regular files into fixed paths, without extracting archive paths."""
    selected = {f"{Path(run).name}/{name}": name for name in FILES}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        seen = set()
        for member in archive:
            if member.name not in selected:
                continue
            file = selected[member.name]
            require(file not in seen and member.isfile(), "repeated or nonregular member")
            require(member.size < 50 * 1024 * 1024, "oversized member")
            require(member.size > 0 or (failed and file.startswith("cell/")), "empty member")
            source = archive.extractfile(member)
            require(source is not None, "unreadable member")
            path = dest / file
            path.parent.mkdir(exist_ok=True, parents=True)
            with path.open("xb") as out:
                out.write(source.read())
            seen.add(file)
        required = {"commit.txt", "toolchain.txt", "outcome.txt"} if failed else FILES
        require(required <= seen, f"missing files {sorted(required - seen)}")


def validate(run: Path) -> dict:
    """Run the original analysis at the registered pin and check the archived disposition."""
    require((run / "commit.txt").read_text().strip() == PIN, "wrong archive commit")
    require((run / "toolchain.txt").read_text().startswith("rustc 1.99.1 "), "wrong toolchain")
    attempt = json.loads((run / "attempt.json").read_text())
    require(attempt["cell"] == "i9" and 0 < attempt["seconds"] < 1790, "wrong cell or time")
    score = analyse.score(run / "cell", "i9", PIN)
    require(same(score, json.loads((run / "score.json").read_text())), "score differs")
    value = {
        "direct": score["direct"],
        "complementary": score["complementary"],
        "priority": score["prioritise"],
        "compare_wake": score["advance_wake_to_production_comparison"],
    }
    outcome = "VALID DIAGNOSTIC " + json.dumps(value, sort_keys=True)
    require((run / "outcome.txt").read_text().strip() == outcome, "different disposition")
    return score


def failure_report(run: Path, proof: dict, tip: str) -> dict:
    """Record exactly what survived a failed wrapper, without scoring any arm."""
    require((run / "commit.txt").read_text().strip() == PIN, "wrong archive commit")
    outcome = (run / "outcome.txt").read_text().strip()
    require(outcome and outcome.splitlines()[0] == proof["outcome"], "different receipt outcome")
    raw = run / "cell/raw_runs.jsonl"
    return {
        "state": "failed attempt, no verdict, do not rerun",
        "recipe_pin": PIN,
        "evidence_tip": tip,
        "receipt": proof,
        "outcome": outcome,
        "toolchain": (run / "toolchain.txt").read_text().strip(),
        "available": {k: build.sha(run / k) for k in sorted(FILES) if (run / k).is_file()},
        "raw_lines": len(raw.read_bytes().splitlines()) if raw.exists() else None,
    }


def prepare(out: Path, *, failed: bool = False):
    """Write either a verified review package or a distinct failed-attempt report."""
    for name, sha in build.inputs().items():
        path = (build.HERE / name).relative_to(build.ROOT)
        require(hashlib.sha256(git("show", f"{PIN}:{path}")).hexdigest() == sha, "probe drift")
    tip = git("rev-parse", "--verify", "origin/evidence^{commit}").decode().strip()
    proof = receipt(tip, failed=failed)
    data = bundle(tip, proof)
    with TemporaryDirectory() as temp:
        run = Path(temp)
        extract(data, proof["run"], run, failed=failed)
        if failed:
            report = failure_report(run, proof, tip)
            out.mkdir(parents=True, exist_ok=False)
            (out / "failure.json").write_text(json.dumps(report, indent=2) + "\n")
            return report
        score = validate(run)
        require(proof["outcome"] == (run / "outcome.txt").read_text().strip(), "receipt outcome")
        rows = (run / "cell/normalized_rows.jsonl").read_bytes()
        routes = score["arms"]["none"]["routes"]
        label = (
            "Wikidata x4 (0b820d14), i9-10900K, compact in-memory reader, 10T unpinned, "
            f"9 workers / 36 slots. Open routes per 1724 blocks, tour {routes[0]}, "
            f"four lanes {routes[1]}, scalar {routes[2]}."
        )
        review = {
            "state": "awaiting independent raw-control review",
            "baseline": build.BASE,
            "fingerprint": build.PERFORMANCE,
            "recipe_pin": PIN,
            "evidence_tip": tip,
            "receipt": proof,
            "label": label,
            "parts": list(study.FACTORS),
            "raw_sha256": build.sha(run / "cell/raw_runs.jsonl"),
            "rows_sha256": hashlib.sha256(rows).hexdigest(),
            "priority": score["prioritise"],
            "compare_wake": score["advance_wake_to_production_comparison"],
        }
        out.mkdir(parents=True, exist_ok=False)
        (out / "normalized_rows.jsonl").write_bytes(rows)
        (out / "review.json").write_text(json.dumps(review, indent=2) + "\n")
        (out / "score.json").write_text(json.dumps(score, indent=2, sort_keys=True) + "\n")
        return review


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("out", type=Path)
    cli.add_argument("--inspect-failure", action="store_true", help="audit a failed attempt only")
    args = cli.parse_args()
    print(json.dumps(prepare(args.out, failed=args.inspect_failure), indent=2))
