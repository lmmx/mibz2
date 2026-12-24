"""Run from the repository root after fetching the archived evidence commit."""

from collections import defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import PurePosixPath
from statistics import geometric_mean
import subprocess
import tarfile


EVIDENCE = "d82e1a34b9f585a8873306fcd06397b03f9111a7"


def git(*args):
    return subprocess.check_output(["git", *args])


def compare(rows, corpus):
    rounds = defaultdict(list)
    for row in rows:
        if row["arm"].endswith("/ab-recovery_base"):
            continue
        if row["corpus"] == corpus and row["threads"] == 10:
            rounds[row["round"]].append(row)
    orders = {"candidate": [], "base": []}
    if not rounds:
        return "missing cell"
    for pair in rounds.values():
        if len(pair) != 2:
            return f"unavailable: {len(pair)} arms in a round"
        candidate = [row for row in pair if row["arm"] == "mibz2"]
        base = [row for row in pair if row["arm"].startswith("mibz2@")]
        if len(candidate) != 1 or len(base) != 1:
            return "unavailable: unidentified arms"
        first = "candidate" if pair[0] is candidate[0] else "base"
        orders[first].append(candidate[0]["wall"] / base[0]["wall"])
    fields = [
        f"{len(ratios):2d} {geometric_mean(ratios):.4f}" if ratios else " 0      -"
        for ratios in orders.values()
    ]
    pooled = geometric_mean(orders["candidate"] + orders["base"])
    return f"{fields[0]}  {fields[1]}  {pooled:.4f}"


paths = git("ls-tree", "-r", "--name-only", EVIDENCE, "release-preflight").decode().splitlines()
print("bundle            corpus     cand-first   base-first   pooled")
for path in (p for p in paths if p.endswith(".tar.gz")):
    blob = git("show", f"{EVIDENCE}:{path}")
    expected = git("show", f"{EVIDENCE}:{path}.sha256").decode().split()[0]
    if sha256(blob).hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch for {path}")
    with tarfile.open(fileobj=BytesIO(blob), mode="r:gz") as bundle:
        (name,) = [m for m in bundle.getnames() if PurePosixPath(m).name == "runs.jsonl"]
        rows = [json.loads(line) for line in bundle.extractfile(name)]
    for corpus in ("text", "wikidata"):
        stamp = PurePosixPath(path).name.removesuffix(".tar.gz")
        print(f"{stamp}  {corpus:9s}  {compare(rows, corpus)}")
