"""Stock and isolated module under the actual locked default ab build."""

import argparse
import hashlib
import json
import os
import random
import subprocess as sp
from pathlib import Path

INPUTS = {
    "random": "f24831b171e595ef5e93d9f3f56fd267ec3122cfa482f55cf6c73547c0af20e1",
    "records": "943bc96221bfd7cc3f1c43c704a40aa403923292e192a81903bf553a7deb97e8",
    "text": "2329ab0e69c0b109a26afcbe9ed59b227ceb1a8eeadf9e7a2b44571f21f5ee01",
    "wiki": "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
}


def run_pair(exes, file, t, order, strong, peak):
    env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
    if strong:
        env["AB_SHA256"] = "1"
    for arm in order:
        cmd = [
            "taskset",
            "-c",
            "2" if t == 1 else "0-3",
            exes[arm],
            "child",
            "mibz2",
            str(t),
            file,
        ]
        # ru_maxrss inherits a pre-exec floor from a forking interpreter.
        # In the peak-only pass fork the actual command from a tiny shell.
        if peak:
            cmd = ["bash", "--noprofile", "--norc", "-c", '"$@"; exit $?', "--", *cmd]
        record = json.loads(sp.check_output(cmd, env=env, timeout=60))
        if (
            record["err"]
            or record["err_kind"] is not None
            or record["wall"] <= 0
            or record["cpu"] <= 0
            or record["out"] <= 0
            or record["rss_kb"] <= 0
            or bool(record.get("sha256")) != strong
        ):
            raise RuntimeError(record)
        yield arm, record


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("copies", type=Path)
    p.add_argument("inputs", type=Path)
    p.add_argument("report", type=Path)
    p.add_argument(
        "--peak", action="store_true", help="independent RSS measurement, 11 pairs"
    )
    opts = p.parse_args()
    exes = {
        "stock": opts.copies / "stock/target/release/examples/ab",
        "test": opts.copies / "candidate/target/release/examples/ab",
    }
    opts.report.mkdir(parents=True)
    rng = random.Random(0xB2635 + int(opts.peak))
    pairs = 11 if opts.peak else 21
    cases = [(name, t) for name in INPUTS for t in (1, 4)]
    expected = {}
    with (opts.report / "identity.jsonl").open("x") as checks:
        for name, digest in INPUTS.items():
            path = opts.inputs / name
            with path.open("rb") as checked:
                assert hashlib.file_digest(checked, "sha256").hexdigest() == digest
            verified = (
                sp.check_output(
                    [
                        "bash",
                        "-eo",
                        "pipefail",
                        "-c",
                        'lbzip2 -n4 -dc "$1" | sha256sum',
                        "--",
                        path,
                    ]
                )
                .decode()
                .split()[0]
            )
            for threads in (1, 4):
                for side, row in run_pair(
                    exes, path, threads, list(exes), True, opts.peak
                ):
                    assert row["sha256"] == verified
                    token = row["out"], row["hash"]
                    assert expected.setdefault(name, token) == token
                    print(
                        json.dumps(
                            {
                                "input": name,
                                "compressed": digest,
                                "threads": threads,
                                "arm": side,
                                "sha256": verified,
                                "out": token[0],
                                "hash": token[1],
                            }
                        ),
                        file=checks,
                        flush=True,
                    )
            print(name, *expected[name], verified, flush=True)
    first = {}
    for c in cases:
        first[c] = [0, 1] * (pairs // 2) + [rng.randrange(2)]
        rng.shuffle(first[c])
        first[c].insert(0, rng.randrange(2))
    for i in range(pairs + 1):
        rng.shuffle(cases)
        for c in cases:
            name, t = c
            order = list(exes)
            if first[c][i]:
                order.reverse()
            with (opts.report / f"reader-{t}-{name}.tsv").open("a") as log:
                for side, row in run_pair(
                    exes, opts.inputs / name, t, order, False, opts.peak
                ):
                    assert (row["out"], row["hash"]) == expected[name]
                    print(
                        i,
                        side,
                        round(row["cpu"] * 1e9),
                        round(row["wall"] * 1e9),
                        row["rss_kb"],
                        row["out"],
                        row["hash"],
                        row["runq_s"],
                        row["sampler_s"],
                        row["last_byte_s"],
                        sep="\t",
                        file=log,
                        flush=True,
                    )
        print("finished", i, flush=True)


if __name__ == "__main__":
    main()
