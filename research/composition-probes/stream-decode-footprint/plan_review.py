"""Read-only, offline cross-check of the separate v2 plan as it stood at the handoff.

No builds, measured evidence, executions of the child, PR verdict or queue action.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from stage import BASE, ROOT, SOURCES

PLAN_HEAD = "f164396a467b07d4279bc398a60cb9c0d91f29f6"
REG = "bench/cooperative/bench-streaming-8gbs-v2-i9.json"
PROBE = "research/composition-probes/streaming-8gbs/i9-v2"
FIRST = "7cd5ba61c667f8ca0e67d969c1356f7a295a3368"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def unpack(root, rev, paths):
    root.mkdir()
    subprocess.run(["tar", "-x", "-C", root], input=git("archive", rev, "--", *paths), check=True)


def inventory(tmp):
    plan = json.loads(git("show", PLAN_HEAD + ":" + REG))
    m = plan["measure"]
    base, candidate = (plan["roles"][name] for name in ["baseline", "candidate"])
    print("registration", PLAN_HEAD, "baseline", base, "candidate", candidate)
    assert not git("diff", "--name-only", BASE, base, "--", "src", "Cargo.toml", "Cargo.lock")
    assert not git("diff", "--name-only", base, candidate, "--", "src/placed/contiguous.rs")
    assert not git("diff", "--name-only", FIRST, candidate, "--", "src/open.rs",
                   "src/open/out_tail_tour.rs", "src/runs/ranks.rs")
    files = {**plan["sources"], **m["builds"], **m["files"]}
    for path, digest in files.items():
        data = ((ROOT / path).read_bytes() if path == "corpora/wikidata.bz2"
                else git("show", PLAN_HEAD+":"+path))
        assert sha256(data).hexdigest() == digest, path
    print(len(files), "registered sources, wrapper and file digests match")
    unpack(tmp/"pin", PLAN_HEAD, [REG, PROBE, "bench/cooperative.py", "bench/coop_measure.py",
                                  "frontier/tools/experiment_lifecycle.py"])
    sys.path.insert(0, str(tmp/"pin"/PROBE))
    # Isolate the scorer from local names. Only the published synthetic grid runs.
    import validate
    import arms
    import score
    assert score.PLAN == tmp/"pin"/REG and arms.BASE == base
    print("digest", score.coop.registration_digest(plan))
    score.coop.validate(plan)
    assert not score.measure.validate_measure(plan)
    validate.cases(plan)
    print("registered synthetic cases passed")
    source = tmp/"stock"
    unpack(source, base, SOURCES)
    assert arms.identity(source) == arms.IDENTITY["stock"]
    patch, = [p for p in plan["sources"] if p.endswith(".patch")]
    subprocess.run(["git", "apply", "-"], cwd=source, check=True,
                   input=git("show", PLAN_HEAD+":"+patch))
    unpack(tmp/"role", candidate, SOURCES)
    assert arms.identity(source) == arms.identity(tmp/"role") == arms.IDENTITY["cand"]
    print("base + pinned patch reproduces the candidate's source identity")
    return plan, validate, score


def exercise(plan, validate, score):
    def wall(arm, key, threads, _round):
        if arm.startswith("cand-") and threads == 10:
            return 0.030 if key == "wikidata" else 0.049
        return 0.040 if key == "wikidata" else 0.050

    def last(arm, key, threads, _round, seconds):
        if key == "text" and threads == 10:
            return 0.048 if arm.startswith("cand-") else 0.044
        return seconds * 0.98

    rows = validate.grid(plan, wall, last)
    intact = score.score(plan, rows)
    assert intact["verdict"] == "LOSS"
    print("synthetic text last-byte 48 vs 44 ms, wall 49 vs 50 ms", intact["verdict"])
    n = 0
    for batch in rows:
        for r in batch["samples"]:
            if Path(r["file"]).stem == "text" and r["threads"] == 10:
                del r["last_byte_s"]
                n += 1
    assert n == 360
    print(n, "text spans omitted, same synthetic grid", score.score(plan, rows)["verdict"])
    rows = validate.grid(plan, wall)
    sample = rows[0]["samples"][0]
    # A real 4.040 ms wall rounded to 4 places in seconds and an earlier EOF to 6.
    sample.update(wall=0.0040, last_byte_s=0.004020)
    try:
        score.score(plan, rows)
    except ValueError as e:
        assert "impossible last_byte_s" in str(e)
        print("4.040 ms wall, 4.020 ms EOF at ab precision", "rejected")
    else:
        print("differently rounded times accepted")


def first_receipt():
    from receipts import read_batches

    rows = [sample for _, sample in read_batches()]
    drops = [r["wall"] - r["last_byte_s"] for r in rows]
    assert len(drops) == 4608 and all(r["last_byte_s"] > 0 for r in rows)
    assert min(drops) >= -1e-6
    print("first attempt", len(rows), "complete EOF spans, minimum wall minus EOF in us",
          round(min(drops)*1e6, 2))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        exercise(*inventory(Path(d)))
    first_receipt()
