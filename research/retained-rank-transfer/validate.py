"""Validate the frozen ab commands without decoding and test the decision boundaries."""
import hashlib
import json
from pathlib import Path
import subprocess

from score import DIGEST, PLAN, ROOT, compare, coop, measure


def smoke(plan):
    batches = []
    for i in range(plan["batches"]):
        samples = [
            dict(round=r, file=f, threads=t, arm=a, position=k, hash=DIGEST,
                 cpu=1., wall=1., rss_kb=1024, termination="success")
            for r, f, t, a, k in measure.expected_cells(plan, measure.batch_rounds(plan, i))
        ]
        batches.append(dict(index=i, machine={}, samples=samples))
    for default, aligned, expected in (
        (1., 1., "STOP"), (.99, .999, "KEEP"), (.98, 1., "STOP"), (.991, .95, "STOP")
    ):
        for b in batches:
            for s in b["samples"]:
                name = s["arm"].split("@")[0]
                s["wall"] = {"rank": default, "rank32": aligned}.get(name, 1.)
        assert compare(plan, batches)["verdict"] == expected
    batches[0]["samples"][1]["hash"] = "damaged"
    try:
        compare(plan, batches)
    except measure.MeasureError:
        return
    raise ValueError("accepted a damaged cell")


def validate():
    plan = json.loads(PLAN.read_bytes())
    coop.validate(plan)
    errors = measure.validate_measure(plan)
    if errors:
        raise ValueError(errors)
    for path, digest in {**plan["sources"], **plan["measure"]["builds"]}.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"{path} differs from the registration")
    child = (Path(__file__).parent / "child.sh").read_text().splitlines()
    for key, role in [("BASE", "baseline"), ("RANK", "candidate")]:
        if f"{key}={plan['roles'][role]}" not in child:
            raise ValueError(f"{role} pin differs from the plan")
    m = plan["measure"]
    if m["threads"] != [10] or [a.split("@")[0] for a in m["arms"]] != [
        "base", "rank", "base32", "rank32"
    ]:
        raise ValueError("unexpected registration grid")
    smoke(plan)
    measure.prepare_batch(plan)
    for i in range(plan["batches"]):
        rounds = measure.batch_rounds(plan, i)
        subprocess.run([
            m["ab"], "validate", "run", "target/retained-dry.jsonl",
            "--arms", ",".join(m["arms"]), "--threads", ",".join(map(str, m["threads"])),
            "--round-start", str(rounds.start), "--rounds", str(len(rounds)),
            *m["args"], *m["files"]
        ], check=True, cwd=ROOT)
    print("validated registered arm builds, global rounds and scoring rule")


if __name__ == "__main__":
    validate()
