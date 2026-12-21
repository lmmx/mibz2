"""Verify the i9 receipts against their immutable batch bundles, then run the frozen scorer.

Run from the repository root after fetching the evidence branch. No network, builds, retiming
or file edits. Only the complete dispatcher grid gets a verdict. --check-v5 exercises the
archive reader on the published factorial example without scoring it as dispatcher data.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent / "i9"))
import score  # noqa: E402
from build import RECIPE, ROOT, require  # noqa: E402

V5 = "bench-factorial-v5-i9/20261221T093449Z-1b0559ded49b"
V5_HEAD = "1b0559ded49b8db768ea1b15fd95e8f22ece7794"
V5_BUNDLE = "58a9c9570bed7d68d3668c000e614971c43ab3abc6b6e6fe3e586d15183d2a42"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def receipt(tip, attempt, pin, event):
    row = json.loads(git("show", f"{tip}:receipts/{attempt}/{event}.json"))
    require(row["event"] == event and row["attempt"] == attempt, event + " identity")
    require("lane" not in row and row["schema"] == 1, event + " lane or schema")
    # receipt.sh end records the recipe and pin but has no repository field.
    if event != "ended":
        require(row["repo"] == "lmmx/mibz2", event + " source")
    require(row.get("pin", row.get("head")) == pin, event + " pin")
    return row


def unpack(dest, tip, batch, stem):
    commit = batch["evidence_commit"]
    require(re.fullmatch("[0-9a-f]{40}", commit), "bundle commit")
    git("merge-base", "--is-ancestor", commit, tip)
    payload = git("show", f"{commit}:{batch['bundle']}")
    require(len(payload) == batch["size"], "bundle length")
    require(hashlib.sha256(payload).hexdigest() == batch["sha256"], "bundle digest")
    path = dest / (stem + ".tar.gz")
    path.write_bytes(payload)
    with tarfile.open(path, mode="r:gz") as archive:
        names = set()
        for m in archive.getmembers():
            parts = Path(m.name).parts
            require((m.isfile() or m.isdir()) and parts and parts[0] == stem
                    and ".." not in parts, "unexpected archive member")
            require(parts not in names, "duplicate archive member")
            names.add(parts)
        archive.extractall(dest, filter="data")
    return dest / stem, path


def verify_batch(directory, receipt_row, pin, count):
    event = receipt_row["event"]
    done = json.loads((directory / "completeness.json").read_bytes())
    internal = json.loads((directory / "batch_receipt.json").read_bytes())
    for field in ("attempt", "registration", "completeness"):
        require(done[field] == internal[field] == receipt_row[field], "batch " + field)
    require(done["batch"] == receipt_row["index"] and done["batches"] == count, "batch number")
    # The published occupancy includes submission. Internal occupancy precedes it.
    for field in ("index", "effort_seconds", "active_started_at", "active_ended_at",
                  "batch_seconds", "overran"):
        require(receipt_row[field] == internal[field], "inner receipt " + field)
    require(not internal["overran"], "incomplete batch")
    raw = (directory / (event + ".json")).read_bytes()
    digest = (directory / (event + ".sha256")).read_text().strip()
    require(hashlib.sha256(raw).hexdigest() == digest, "internal batch hash")
    data = json.loads(raw)
    require(data["identity"]["pin"] == pin, "inner pin")
    require(data["identity"]["registration"] == internal["registration"], "inner registration")
    for field in ("effort_seconds", "index", "active_started_at", "active_ended_at"):
        require(data[field] == internal[field], "inner data " + field)
    return raw


def read(attempt, pin):
    require(re.fullmatch(r"bench-[a-z0-9-]+/\d{8}T\d{6}Z-[a-f0-9]{12}", attempt), "attempt")
    recipe, slug = attempt.split("/")
    require(recipe == RECIPE or (attempt == V5 and pin == V5_HEAD), "unexpected recipe")
    require(re.fullmatch(r"[a-f0-9]{40}", pin) and slug.endswith(pin[:12]), "pin")
    tip = git("rev-parse", "origin/evidence").decode().strip()
    start, end, final = (receipt(tip, attempt, pin, e) for e in ("started", "ended", "evidence"))
    require(end["exit"] == 0 and end["outcome"] == "passed", "attempt failed")
    require(start["started_at"] == end["started_at"], "start time")
    require(start["cooperative"] and start["purpose"] == "comparative-development", "purpose")
    require(start["recipe"] == end["recipe"] == recipe and not start["args"], "invocation")
    require("i9-10900K" in start["host"], "wrong workstation")
    plan = json.loads(git("show", f"{pin}:bench/cooperative/{recipe}.json"))
    for field in ("purpose", "investigation", "batch_seconds", "budget_seconds",
                  "investigation_budget_seconds", "batches"):
        require(plan[field] == start[field], "registration " + field)
    count = plan["batches"]
    require(final["completeness"] == "final" and final["batches"] == count, "incomplete")
    require(score.coop.registration_digest(plan) == start["registration"] == final["registration"],
            "wrong plan")
    require(score.coop.roles(plan, pin) == start["roles"] == final["roles"], "wrong roles")
    with tempfile.TemporaryDirectory() as work:
        batches = []
        for i in range(count):
            event = f"batch-{i:04d}"
            row = receipt(tip, attempt, pin, event)
            require(row["index"] == i and row["registration"] == final["registration"], "batch")
            require(row["batch_seconds"] == plan["batch_seconds"], "batch allowance")
            require(row["completeness"] == ("final" if i + 1 == count else "partial"), "state")
            stem = slug + "-" + event
            require(row["bundle"] == f"{recipe}/{stem}.tar.gz", "bundle path")
            directory, tarball = unpack(Path(work), tip, row, stem)
            batches.append(verify_batch(directory, row, pin, count))
        for key in ("bundle", "sha256", "evidence_commit", "size", "registration", "head"):
            require(row[key] == final[key], "final vs last " + key)
        require(json.loads((directory / "plan.json").read_bytes()) == plan, "archived plan")
        require(json.loads((directory / "identity.json").read_bytes())["pin"] == pin, "head")
        for j, earlier in enumerate(batches):
            require((directory / f"batch-{j:04d}.json").read_bytes() == earlier, "changed batch")
        verified = score.coop.verify_bundle(tarball)
        for field in ("roles", "registration", "batches"):
            require(verified[field] == final[field], "bundle " + field)
        effort = sum(json.loads(t)["effort_seconds"] for t in batches)
        require(effort <= plan["budget_seconds"], "over budget")
        out = dict(attempt=attempt, pin=pin, registration=final["registration"], roles=final["roles"],
                   sha256=final["sha256"], evidence_commit=final["evidence_commit"],
                   bundle=final["bundle"], host=start["host"], batches=count, effort_seconds=effort,
                   started_at=start["started_at"], ended_at=end["ended_at"],
                   sample_count=sum(len(json.loads(t)["samples"]) for t in batches))
        if recipe == RECIPE:
            require(plan["investigation"] == "decoder-composition--post-mtf-dispatch", "investigation")
            out["result"] = score.score(directory, pin)
            require(out["sample_count"] == out["result"]["samples"], "scored count")
        else:
            require(out["sha256"] == V5_BUNDLE and out["sample_count"] == 6144, "v5 fixture")
        return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("attempt", nargs="?")
    parser.add_argument("--pin", help="reviewed ready head, all 40 hex digits")
    parser.add_argument("--check-v5", action="store_true")
    opts = parser.parse_args()
    if opts.check_v5 and not (opts.attempt or opts.pin):
        print(json.dumps(read(V5, V5_HEAD), indent=2))
    elif opts.attempt and opts.attempt.startswith(RECIPE + "/") and opts.pin and not opts.check_v5:
        print(json.dumps(read(opts.attempt, opts.pin), indent=2))
    else:
        parser.error("supply the dispatch attempt and --pin, or --check-v5 alone")
