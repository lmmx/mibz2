#!/usr/bin/env python3
"""Check every prefix of a fresh short sequence in the existing D binaries."""

import argparse
from pathlib import Path
import subprocess as sp

from run import ARMS, local, read_s, inputs, stage

SEQUENCES = (
    ((10, 8, 8, 20), (214, 139, 139, 49), (90, 181, 98, 8)),
    ((8, 10, 1, 20), (304, 49, 41, 49), (263, 8, 41, 8)),
    ((1, 8, 10, 20), (42, 303, 49, 49), (42, 262, 8, 8)),
    ((20, 1, 10, 1), (214, 41, 49, 41), (90, 42, 8, 41)),
)


def count(root, layout, index, seq, arm, execute):
    name = "onebyte"
    ref = stage.HERE / "results-S"
    path = root / "out" / ("blocks-" + layout) / "onebyte-base"
    label = next(
        line
        for line in (ref / "blocks.txt").read_text().splitlines()
        if line.startswith("blocks onebyte ")
    )
    assert inputs.digest(path) == label.split()[6]
    cert = list(read_s.parse_blocks(path))
    out = root / "out" / ("order-" + layout)
    out.mkdir(exist_ok=True)
    blocks, calls = (out / f"{arm}-{index}.{ext}" for ext in ("blocks", "calls"))
    success = out / f"{arm}-{index}.ok"
    if execute:
        data = inputs.compressed(stage.ROOT / "corpora", root / "guards", root / "inputs", name)
        truth = root / "inputs/onebyte.raw"
        record = next(
            line.split()
            for line in (ref / "manifest.txt").read_text().splitlines()
            if line.startswith("onebyte ")
        )
        assert [inputs.digest(x) for x in (data, truth)] == record[3:]
        binary = local.driver(root, "fs", arm, layout)
        with blocks.open("x") as f, calls.open("x") as g:
            sp.run(
                [binary, "valid", data, truth, *map(str, seq)],
                check=True,
                stdout=f,
                stderr=g,
                timeout=1800,
            )
        with success.open("x") as s:
            s.write(inputs.digest(binary) + "\n")
    assert success.read_text().strip() == inputs.digest(local.driver(root, "fs", arm, layout))
    lines = iter(blocks.read_text().splitlines())
    scores = []
    for n, row in zip(seq, calls.read_text().splitlines(), strict=True):
        tag, request, reads, dirs, size = row.split()
        assert tag == "calls" and int(request) == n and int(size) == 80_000_000
        assert int(dirs) == (0 if n == 1 else 8 if n == 8 else 4)
        scores.append(int(reads))
        if n >= 10:
            header = next(lines).split()
            assert header[:4] == ["call", str(n), "10", "2"] and header[-2:] == ["2", size]
            for r in cert:
                assert next(lines).split() == [
                    str(r[k]) for k in ("block", "bit", "end", "level", "crc", "len")
                ]
    assert next(lines, None) is None
    return scores


def prefixes(seq):
    attempted = 0
    paid_l3 = False
    paid_machine = False
    for n in seq:
        attempted += int(n >= 8)
        paid_l3 |= n in (1, 8)
        paid_machine |= n == 8
        yield 41 * attempted + (int(not paid_l3) + 82 * int(not paid_machine) if attempted else 0)


def summary(root, layouts, execute):
    print("layout order base D change_on_call cumulative expected")
    misses = tests = 0
    for layout in layouts:
        for i, (seq, aa, bb) in enumerate(SEQUENCES):
            a, b = [count(root, layout, i, seq, who, execute) for who in ARMS]
            change = [x - y for x, y in zip(a, b, strict=True)]
            total = [sum(change[: j + 1]) for j in range(len(seq))]
            expected = list(prefixes(seq))
            print(
                layout,
                *(",".join(map(str, g)) for g in (seq, a, b, change, total, expected)),
                flush=True,
            )
            for got, want in [(a, aa), (b, bb), (total, expected)]:
                for k, (x, y) in enumerate(zip(got, want, strict=True)):
                    tests += 1
                    if x != y:
                        print("miss", layout, i, k, x, y)
                        misses += 1
    print("checks", tests - misses, "/", tests)


if __name__ == "__main__":
    assert __debug__
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("scratch", type=Path)
    p.add_argument("phase", choices=["run", "verify"])
    p.add_argument("--layouts", choices=local.LAYOUTS, default=local.LAYOUTS, nargs="+")
    args = p.parse_args()
    summary(args.scratch.resolve(), args.layouts, args.phase == "run")
