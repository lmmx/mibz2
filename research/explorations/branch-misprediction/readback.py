"""Recover the frozen branch-misprediction grid without re-running the experiment."""

import hashlib
import io
import json
import subprocess
import tarfile

PIN = "f4caecfe544a2e586b603125b50dc9cf57d13c9d"
ATTEMPT = "bench-branch-misprediction-i9/20261219T132301Z-b9ab5926c2bc"


def show(ref):
    return subprocess.check_output(["git", "show", ref])


r = json.loads(show("origin/evidence:receipts/" + ATTEMPT + "/evidence.json"))
assert r["evidence_commit"] == PIN and r["completeness"] == "final"
blob = show(PIN + ":" + r["bundle"])
digest = hashlib.sha256(blob).hexdigest()
assert digest == r["sha256"] == "d1d1b69b842c3990e27199c7342d988cd77774afbb463b3a936c54adef3c6334"
with tarfile.open(fileobj=io.BytesIO(blob)) as t:

    def read(name):
        return json.load(t.extractfile(r["run"].split("/")[-1] + "/" + name + ".json"))

    complete = read("completeness")
    plan = read("plan")
    batch = read("batch-0000")
assert plan == json.loads(show(r["head"] + ":bench/cooperative/bench-branch-misprediction-i9.json"))
assert complete["attempt"] == ATTEMPT and complete["completeness"] == "final"
assert complete["batches"] == plan["batches"] == 1
assert complete["registration"] == batch["identity"]["registration"] == r["registration"]
assert batch["identity"]["pin"] == r["head"] and plan["roles"] == r["roles"]
kb = plan["kernel_bench"]
assert batch["machine"]["corpus"] == kb["corpus"]
rows = {}
for row in batch["samples"]:
    assert row["rounds"] == 15 and row["exact_blocks"] == 233
    assert row["pin"] == r["roles"]["candidate"] and row["counters"]["available"]
    rows[row["build"], row["variant"]] = row
arms = {
    a
    for target in kb["targets"]
    for track in target.get("tracks", [target])
    for a in track["variants"]
}
assert len(rows) == len(batch["samples"]) == len(arms) * 2 == 28
print(
    "arm build vs ms ratio paired_min_bound paired_max_bound cycles_ratio misses_delta badspec_pp decision"
)
for arm in sorted(arms):
    for build in kb["builds"]:
        a = rows[build, arm]
        ref = {"default": "V6", "P": "P6", "T": "T5"}[a["track"]]
        b = rows[build, ref]
        c, d = a["counters"], b["counters"]
        cycles = c["cycles"] / d["cycles"]
        misses = c["branch_misses"] - d["branch_misses"]
        bad = c["topdown"]["bad_spec_pct"] - d["topdown"]["bad_spec_pct"]
        # The spell tracks archive pair ratios vs P0/T0 only. Do not invent pairs.
        q, p = a["paired_vs_baseline"], b["paired_vs_baseline"]
        ratio = a["median_ms"] / b["median_ms"]
        if arm in {"A", "P0", "T0", ref}:
            continue
        lo, hi = q["min"] / p["max"], q["max"] / p["min"]
        if a["baseline"] == ref:
            ratio = q["median"]
        status = "STOP" if ratio > 0.985 else "review"
        if ratio <= 0.96 and cycles < 1 and (misses < 0 or bad < 0):
            status = "confirm"
        print(
            arm,
            build,
            ref,
            a["median_ms"],
            f"{ratio:.4f} {lo:.4f} {hi:.4f} {cycles:.4f} {misses:.0f} {bad:.2f}",
            status,
        )
