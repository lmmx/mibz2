"""Check each stock and experimental full output before measuring a single round."""

import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

from stage import HERE, ROOT
from transfer import ROLES

WIDTHS = (1, 4, 10)


def references():
    rows = (HERE / "data/reader/checks.jsonl").read_text().splitlines()
    references = {}
    binaries = dict(
        line.split() for line in (HERE / "locked.sha256").read_text().splitlines()
    )
    seen = set()
    for line in rows:
        name, t, arm, binary, *values = json.loads(line)
        if binaries[arm] != binary or references.setdefault(name, values) != values:
            raise ValueError(f"conflicting VM references on {name}")
        key = (name, t, arm)
        if key in seen:
            raise ValueError(f"duplicate {key}")
        seen.add(key)
    if (
        seen
        != {
            (n, t, a)
            for n in ("wiki", "random", "records", "text")
            for t in (1, 4)
            for a in binaries
        }
        or len(binaries) != 8
    ):
        raise ValueError("incomplete VM reference grid")
    return {("wikidata" if k == "wiki" else k): v for k, v in references.items()}


def verify(build, data):
    env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
    env["AB_SHA256"] = "1"
    for name, (compressed, size, streaming, digest) in references().items():
        path = (
            ROOT / "corpora/wikidata.bz2"
            if name == "wikidata"
            else data / (name + ".bz2")
        )
        with path.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != compressed:
                raise ValueError(f"wrong input {path}")
        if (
            name != "wikidata"
            and (HERE / (name + ".ab16")).read_text() != f"{compressed}  {name}.bz2\n"
        ):
            raise ValueError(f"wrong descriptor {name}")
        for role in ROLES:
            exe = build / role / "target/release/examples/ab"
            for t in WIDTHS:
                row = json.loads(
                    subprocess.check_output(
                        [exe, "child", "mibz2", str(t), path], env=env, timeout=60
                    )
                )
                if (
                    row["err"],
                    row["err_kind"],
                    row["out"],
                    row["hash"],
                    row["sha256"],
                ) != ("", None, size, streaming, digest):
                    raise ValueError((role, t, name, row))
        print(name, compressed, digest, flush=True)


def check(name, binary, actual, pin):
    compressed, size, streaming, _ = references()[name]
    row = json.load(sys.stdin)
    if actual != compressed or (
        row["err"],
        row["err_kind"],
        row["out"],
        row["hash"],
    ) != ("", None, size, streaming):
        raise ValueError(f"wrong output from {binary} on {name}")
    row.update(reader_pin=pin, reader_binary=binary, reader_input=actual)
    # The outer ab harness incorporates a child's one JSON object verbatim.
    print(json.dumps(row, separators=(",", ":"), allow_nan=False))


if __name__ == "__main__":
    if sys.argv[1] == "check":
        check(*sys.argv[2:])
    else:
        verify(*map(Path, sys.argv[1:]))
