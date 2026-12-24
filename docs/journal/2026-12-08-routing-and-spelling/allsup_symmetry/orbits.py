#!/usr/bin/env python3
"""Cross-check the structural identities and marked visits on every block."""

import csv
from hashlib import sha256
import json
from pathlib import Path
import subprocess as sp
import sys
import tempfile

here = Path(__file__).resolve().parent
pr = here / "pair_transport" / "followup"


def rows(name):
    with (pr / name).open() as f:
        return {(r.get("file") or r["block"], int(r["depth"])): r for r in csv.DictReader(f)}


def main():
    root = Path(sys.argv[1])
    real = rows("blocks.csv")
    fields = rows("fields.csv")
    manifest = json.loads((here / "manifest.json").read_text())
    w = csv.writer(sys.stdout, lineterminator="\n")
    w.writerow(
        "block depth open16 interrupted paths b even_paths odd_rank binary_rank "
        "extra_pair singleton_mark extra_hamming_mark hamming_visits bounded_visits "
        "residual packed_transitions m components symplectic_distance".split()
    )
    seen = set()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        source = (pr / "fields.cpp").read_text().split("int main(")[0]
        (path / "audit.cpp").write_text(source + (here / "orbit.inc").read_text())
        sp.run(["g++", "-std=c++17", "-O3", path / "audit.cpp", "-o", path / "audit"], check=True)
        for info in sorted(manifest["blocks"], key=lambda x: x["provenance"]["large_block_index"]):
            fn = info["file"]
            assert sha256((root / fn).read_bytes()).hexdigest() == info["sha256"]
            out = sp.check_output(
                [path / "audit", root / fn, str(info["primary_index"])], text=True
            )
            for row in out.splitlines():
                depth, d, c, u, v, a, old = map(int, row.split(","))
                seen.add((fn, depth))
                r = {k: int(x) for k, x in real[fn, depth].items() if k != "file"}
                f = {k: int(x) for k, x in fields[fn, depth].items() if k != "block"}
                b, e = f["noncommuting"], f["even_paths"]
                assert b == r["affected"] and c == r["paths"] == f["odd_paths"] + e
                assert 2 * d == b - c and d == r["rank_odd"] == f["rank_char_odd"]
                assert 2 * r["rank_even"] == b - c + e and r["rank_even"] == f["rank_char2"]
                assert old - a == r["prior_edits"] == f["hamming"] == r["rank_even"] + c
                m = d + u
                assert r["period"] == r["n"] == info["n"]
                assert r["visits"] == m + v == r["records"] and r["residual"] == 2 * m + v
                assert r["residual"] == sum(
                    i * r[k] for i, k in enumerate(["one", "two", "three", "four"], 1)
                )
                assert r["routed_pairs"] == m and r["res_rank"] == m - r["components"]
                w.writerow(
                    [
                        info["provenance"]["large_block_index"],
                        depth,
                        r["open16"],
                        d,
                        c,
                        b,
                        e,
                        d,
                        r["rank_even"],
                        u,
                        v,
                        a,
                        old,
                        r["visits"],
                        r["residual"],
                        2 * m,
                        m,
                        r["components"],
                        r["res_rank"],
                    ]
                )
    assert seen == set(real) == set(fields) and len(seen) == 24


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
