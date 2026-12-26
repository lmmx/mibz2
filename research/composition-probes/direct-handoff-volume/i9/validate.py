#!/usr/bin/env python3
"""Validate contracts, synthetic failure cases and staged children. Never measure."""

from pathlib import Path
import subprocess as sp
import sys
import tempfile

import registration as reg
import score
from prepare import HERE, ROOT, ARMS, require, rust, check_source, current
from materialize import file_spec, need
from stage import INPUTS


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT, text=True).strip()


def source():
    check_source(current())
    # A shallow CI checkout may need this role. Housed runs have the
    # ancestor and the registered roles available without a remote.
    need(reg.BASE)
    for path in ("rust-toolchain.toml", "Cargo.lock", "examples"):
        require(git("rev-parse", f"HEAD:{path}") == INPUTS[path], path)
    frozen = {
        HERE.parent / "s.patch": "42d15dfa20fff63d2717b46537ce9d8f4a1849a4",
        HERE.parent / "sparse.rs": "6962ada90ad1ea7b7863b7143a5217afd9f0a89b",
        HERE / "RULE.md": "995eba1fcb41923bd0f62f1ede4836427ecf1fa9",
        HERE / "BATCHES.md": "c43efdbb12d3942043ec2529c4a0e1eac5c28bdc",
        HERE / "expected.txt": "d453743395ac483de9e86866581a0ec8afe2cc39",
    }
    for path, expected in frozen.items():
        require(git("hash-object", path) == expected, path)
        role = reg.RULE_PIN if path.parent == HERE else reg.CANDIDATE
        if path.name == "BATCHES.md":
            role = reg.BATCH_PIN
        if not sp.run(
            ["git", "cat-file", "-e", role + "^{commit}"], cwd=ROOT, stderr=sp.DEVNULL
        ).returncode:
            require(git("rev-parse", f"{role}:{path.relative_to(ROOT)}") == expected, role)
    for rev in (reg.BASE, reg.CANDIDATE):
        if (
            rev == reg.BASE
            or not sp.run(
                ["git", "cat-file", "-e", rev + "^{commit}"], cwd=ROOT, stderr=sp.DEVNULL
            ).returncode
        ):
            ids = git("rev-parse", *(f"{rev}:{k}" for k in INPUTS)).splitlines()
            require(ids == list(INPUTS.values()), rev)
    reference = (HERE / "expected.txt").read_text().splitlines()
    entries = [
        r.split() for r in (HERE.parent / "results-S" / "manifest.txt").read_text().splitlines()[1:]
    ]
    by_name = {row[0]: row for row in entries}
    require(len(reference) == len(reg.FILES), "missing oracle")
    for name, row in zip(reg.FILES, reference, strict=True):
        spec = file_spec(name)
        require(row.split() == [name, str(spec["decoded_bytes"]), spec["ab_hash"]], name)
        require(
            by_name[name]
            == [
                name,
                str(spec["compressed_bytes"]),
                str(spec["decoded_bytes"]),
                spec["compressed_sha256"],
                spec["decoded_sha256"],
            ],
            name,
        )


def check(plan):
    source()
    score.cp.validate(plan)
    cm = score.cp.measure_module()
    require(reg.digest(Path(cm.__file__)) == plan["measure_module_sha256"], "archive procedure")
    issues = cm.validate_measure(plan)
    require(not issues, issues)
    cells = []
    for i in range(plan["batches"]):
        cells.extend(cm.expected_cells(plan, cm.batch_rounds(plan, i)))
    require(
        len(cells) == len(ARMS) * len(reg.WIDTHS) * len(reg.FILES) * score.NROUND, "incomplete grid"
    )
    for arm in plan["measure"]["arms"]:
        positions = [
            c[-1] for c in cells if c[3] == arm and c[2] == 10 and Path(c[1]).stem == score.X4
        ]
        require(sorted(positions) == sorted(list(range(len(ARMS))) * 2), "unbalanced order")
    sp.run(["bash", "-n", reg.CHILD], cwd=ROOT, check=True)
    sp.run([sys.executable, "-B", HERE / "test_score.py"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as d:
        test = Path(d) / "ledger-tests"
        sp.run(
            [
                "rustc",
                "--edition",
                "2024",
                "--test",
                "-A",
                "dead_code",
                HERE / "meter.rs",
                "-o",
                test,
            ],
            cwd=ROOT,
            env=rust("default"),
            check=True,
        )
        sp.run([test], cwd=ROOT, check=True)


def main():
    plan = reg.verify()
    check(plan)
    cm = score.cp.measure_module()
    cm.prepare_batch(plan)
    m = plan["measure"]
    sp.run(
        [
            m["ab"],
            "validate",
            "run",
            "unused.jsonl",
            "--arms",
            ",".join(m["arms"]),
            "--threads",
            ",".join(map(str, m["threads"])),
            "--rounds",
            str(plan["rounds_per_batch"]),
            "--round-start",
            "0",
            *m["args"],
            *m["files"],
        ],
        check=True,
        cwd=ROOT,
    )
    print("Validated the registration and all six children. No timed run.")


if __name__ == "__main__":
    main()
