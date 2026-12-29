"""Validate the cooperative registration, real child builds and scorer. No timing."""

import json
import os
import subprocess
import tempfile
from pathlib import Path
from prepare import HERE, PLAN, ROOT, cache_dir, check_sources, digest, generate_guards, prepared
from readback import compare, coop, measure, verify_code


def self_test(plan):
    """Exercise all four outcomes and reject a changed digest and partial batch."""
    batches = []
    for index in range(plan["batches"]):
        samples = [
            dict(
                round=r,
                file=f,
                threads=t,
                arm=a,
                position=k,
                hash=Path(f).stem,
                cpu=1.0,
                wall=1.0,
                rss_kb=1234,
                termination="success",
            )
            for r, f, t, a, k in measure.expected_cells(plan, measure.batch_rounds(plan, index))
        ]
        batches.append(dict(index=index, machine={}, samples=samples))
    for primary, guard, expect in [
        (0.93, 1, "TRANSFER"),
        (1, 1, "UNCLEAR"),
        (1.1, 1, "LOSS"),
        (0.95, 1.04, "REVIEW COST"),
    ]:
        for batch in batches:
            for row in batch["samples"]:
                if row["arm"].startswith("direct"):
                    row["wall"] = (
                        primary if Path(row["file"]).stem in ("wikidata", "distinct") else guard
                    )
        if compare(plan, batches)["verdict"] != expect:
            raise ValueError(expect)
    batches[0]["samples"][0]["hash"] = "bad"
    for invalid in (batches, batches[:-1]):
        try:
            compare(plan, invalid)
        except measure.MeasureError:
            continue
        raise ValueError("accepted incomplete or mismatched data")


def validate(build=True):
    """Check every source and descriptor and ab's real arm protocol."""
    plan = json.loads(PLAN.read_text())
    coop.validate(plan)
    if errors := measure.validate_measure(plan):
        raise ValueError(errors)
    check_sources(plan)
    for path, sha in {**plan["measure"]["builds"], **plan["measure"]["files"]}.items():
        if not path.startswith("corpora/") and digest(ROOT / path) != sha:
            raise ValueError(path)
    manifest = {
        n[:-4]: sha
        for sha, n in (
            line.split()
            for line in (HERE.parent / "results/inputs.sha256").read_text().splitlines()
        )
    }
    if {Path(p).stem for p in plan["measure"]["files"]} != manifest.keys():
        raise ValueError("wrong coverage")
    for p, sha in plan["measure"]["files"].items():
        name = Path(p).stem
        if (sha if name == "wikidata" else (ROOT / p).read_text().strip()) != manifest[name]:
            raise ValueError(p)
    self_test(plan)
    if build:
        work = cache_dir()
        os.environ["SEQ_BUILD"] = str(work)
        meta = prepared(work, plan, False)
        verify_code(meta)
        print(meta["disassembly"])
        # Use the *published* build here. A pre-publication call works even
        # if the eventual cache directory would invalidate the embedded path.
        with tempfile.TemporaryDirectory(dir=work) as name:
            generate_guards(work, Path(name))
        m = plan["measure"]
        for index in range(plan["batches"]):
            rounds = measure.batch_rounds(plan, index)
            subprocess.run(
                [
                    work / "base-default/release/examples/ab",
                    "validate",
                    "run",
                    work / "unused.jsonl",
                    "--arms",
                    ",".join(m["arms"]),
                    "--threads",
                    ",".join(map(str, m["threads"])),
                    "--rounds",
                    str(len(rounds)),
                    "--round-start",
                    str(rounds.start),
                    *m["args"],
                    *m["files"],
                ],
                cwd=ROOT,
                check=True,
            )
    print("plan, pinned sources, input descriptors and scorer verified")


if __name__ == "__main__":
    validate()
