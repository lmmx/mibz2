"""Validate the frozen ab commands without decoding and test policy decision boundaries."""

import hashlib
import json
from pathlib import Path
import subprocess

from score import CORPORA, PLAN, ROOT, compare, coop, measure


def _make_batches(plan, wall_fn, rss_fn=None):
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, a, k in measure.expected_cells(plan, measure.batch_rounds(plan, i)):
            stem = Path(f).stem
            name = a.split("@")[0]
            w = wall_fn(stem, t, name, r)
            rss = rss_fn(stem, t, name) if rss_fn else 102400
            samples.append(
                dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=a,
                    position=k,
                    hash=CORPORA[stem]["digest"],
                    cpu=float(t) * w,
                    wall=w,
                    rss_kb=rss,
                    termination="success",
                )
            )
        batches.append(dict(index=i, machine={}, samples=samples))
    return batches


def smoke(plan):
    """Exercise PROMOTE, rule 1/2/3/4 HOLD boundaries, and damaged-hash rejection."""
    # 1. Clean 4% Wikidata gain across both builds -> PROMOTE
    b_ok = _make_batches(
        plan,
        lambda f, _t, name, r: (
            (0.96 + (r % 2) * 0.002) if (f == "wikidata" and name.startswith("rank")) else 1.0
        ),
    )
    res_ok = compare(plan, b_ok)
    assert res_ok["verdict"] == "PROMOTE", res_ok

    # 2. Flat (no primary gain) -> HOLD (rule 1)
    b_flat = _make_batches(plan, lambda _f, _t, _name, _r: 1.0)
    assert compare(plan, b_flat)["verdict"] == "HOLD"

    # 3. Primary text regression (+1.8%) with only 4% Wikidata gain -> HOLD (owner-reserved)
    b_text_owner = _make_batches(
        plan,
        lambda f, _t, name, r: (
            (0.96 + (r % 2) * 0.001)
            if (f == "wikidata" and name.startswith("rank"))
            else ((1.018 + (r % 2) * 0.001) if (f == "text" and name.startswith("rank")) else 1.0)
        ),
    )
    assert compare(plan, b_text_owner)["verdict"] == "HOLD"

    # 3b. Delegated text regression (+1.5%) with >=5% Wikidata gain (1-hi >= 3*1.5%) -> PROMOTE
    b_text_delegated = _make_batches(
        plan,
        lambda f, _t, name, r: (
            (0.94 + (r % 2) * 0.001)
            if (f == "wikidata" and name.startswith("rank"))
            else ((1.015 + (r % 2) * 0.001) if (f == "text" and name.startswith("rank")) else 1.0)
        ),
    )
    assert compare(plan, b_text_delegated)["verdict"] == "PROMOTE"

    # 4. Secondary runs regression > +10% even with wide noisy CI straddling 1.0 -> HOLD (rule 3)
    b_runs_noisy = _make_batches(
        plan,
        lambda f, _t, name, r: (
            (0.94 + (r % 2) * 0.001)
            if (f == "wikidata" and name.startswith("rank"))
            else (
                (1.30 if r % 2 == 0 else 0.96) if (f == "runs" and name.startswith("rank")) else 1.0
            )
        ),
    )
    assert compare(plan, b_runs_noisy)["verdict"] == "HOLD"

    # 4b. Secondary runs regression +7% at 1T where primary gain is only at 10T -> HOLD (rule 3)
    b_runs_cross_t = _make_batches(
        plan,
        lambda f, t, name, r: (
            (0.80 + (r % 2) * 0.001)
            if (f == "wikidata" and t == 10 and name.startswith("rank"))
            else (
                (1.07 + (r % 2) * 0.001)
                if (f == "runs" and t == 1 and name.startswith("rank"))
                else 1.0
            )
        ),
    )
    assert compare(plan, b_runs_cross_t)["verdict"] == "HOLD"

    # 5. Peak RSS > +10% without >= 5% primary gain -> HOLD (rule 4)
    b_rss_reg = _make_batches(
        plan,
        lambda f, _t, name, r: (
            (0.96 + (r % 2) * 0.001) if (f == "wikidata" and name.startswith("rank")) else 1.0
        ),
        rss_fn=lambda f, _t, name: 120000 if (f == "runs" and name.startswith("rank")) else 102400,
    )
    assert compare(plan, b_rss_reg)["verdict"] == "HOLD"

    # 6. Damaged hash rejected by verify_grid
    b_ok[0]["samples"][1]["hash"] = "damaged"
    try:
        compare(plan, b_ok)
    except measure.MeasureError:
        return
    raise ValueError("accepted a damaged cell")


def validate():
    """Verify schema, digests, pins, scorer boundaries, and ab dry runs."""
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
    if m["threads"] != [1, 6, 8, 10] or [a.split("@")[0] for a in m["arms"]] != [
        "base",
        "rank",
        "base32",
        "rank32",
    ]:
        raise ValueError("unexpected registration grid")
    smoke(plan)
    measure.prepare_batch(plan)
    for i in range(plan["batches"]):
        rounds = measure.batch_rounds(plan, i)
        subprocess.run(
            [
                m["ab"],
                "validate",
                "run",
                "target/retained-breadth-dry.jsonl",
                "--arms",
                ",".join(m["arms"]),
                "--threads",
                ",".join(map(str, m["threads"])),
                "--round-start",
                str(rounds.start),
                "--rounds",
                str(len(rounds)),
                *m["args"],
                *m["files"],
            ],
            check=True,
            cwd=ROOT,
        )
    print("validated retained-rank-breadth arm builds, global rounds and policy scoring rule")


if __name__ == "__main__":
    validate()
