"""Combine an existing controls/full.py run with the isolated six-column driver."""

from pathlib import Path
from hashlib import sha256

import re, subprocess as sp, sys

from attribution import counts, events, here, ids, read, report, write


def six(work, isolated):
    binary = isolated / "target/release/examples/price_open"
    for row in read(here.parent / "input.csv"):
        j = row["block"]
        raw = work / f"{j}.raw"
        args = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--D1=32768,8,64",
            "--LL=262144,4,64",
            "--dump-instr=yes",
            "--collect-jumps=yes",
            "--compress-strings=no",
            "--compress-pos=no",
            "--toggle-collect=*induced_with*",
            "--callgrind-out-file=" + str(work / f"{j}.cg"),
        ]
        if "--read" not in sys.argv:
            with (work / f"{j}.log").open("w") as log:
                sp.run(
                    [*args, binary, isolated / f"{j}.records", row["n"], row["primary"], raw],
                    stdout=log,
                    stderr=sp.STDOUT,
                    check=True,
                )
        assert sha256(raw.read_bytes()).hexdigest() == row["before_RLE1_sha256"]
    return binary


def combine(work, link_file, out):
    rows = read(link_file)
    names = ["stock", "cast", "fresh", "wide", "node", "strict"]
    assert len(rows) == 6 * len(names)
    table = []
    for name in names:
        cg, all_cost, n, _ = counts(work / (name + ".cg"))
        assert n == 233
        assert (
            "blocks 431 bytes 209700196 fold ea01be46014b9a05"
            in (work / (name + ".log")).read_text()
        )
        expected = "Wide" if name == "wide" else "Narrow"
        assert re.search(r"^cfn=.*induced_with.*::" + expected + r">$", cg, re.M)
        block = [v for v in rows if v["arm"] == name]
        assert [int(v["block"]) for v in block] == ids
        fields = "Ir Dr Dw D1mr D1mw DLmr DLmw build_Ir".split()
        part = {k: sum(int(v[k]) for v in block) for k in fields}
        if name == "stock":
            full = all_cost[0]
            old = part["Ir"]
        table.append(
            [name, *all_cost, full - all_cost[0], *(part[k] for k in fields), old - part["Ir"]]
        )
        print(
            name,
            "percentage change all / six",
            round(100 * (all_cost[0] / full - 1), 4),
            round(100 * (part["Ir"] / old - 1), 4),
        )
    write(
        out / "arms.csv",
        ["arm", *events, "saved_Ir", *["six_" + k for k in fields], "six_saved_Ir"],
        table,
    )


if __name__ == "__main__":
    assert __debug__
    work, isolated, links, out = map(Path, sys.argv[1:5])
    report(work, work / "stock000", six(work, isolated), out)
    combine(work, links, out)
