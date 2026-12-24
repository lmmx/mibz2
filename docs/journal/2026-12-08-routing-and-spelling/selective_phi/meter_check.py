#!/usr/bin/env python3
"""Inject an observer in a temporary copy of the published scalar replay.

The default check uses Python 3 and a C++17 compiler. --emit DIR writes
an instrumented gapcontract.hpp for an out-of-tree T111 build.
"""

from collections import Counter
from itertools import product
from random import Random
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

from at1 import bwt, closed, families, oracle_setup
from gap_words import words
from regroup import paths as regroup
from selective_phi import runs, charts

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "gap_contraction" / "gapcontract.hpp"
MAIN = r"""
#include <iostream>
#include "gapcontract.hpp"
int main() {
    int r;
    while (std::cin >> r) {
        std::vector<std::array<long long, 3>> bands(r);
        for (auto& p: bands) std::cin >> p[0] >> p[1] >> p[2];
        auto g = gap_contract(bands);
        auto& t = g.ports;
        for (auto v: {g.r, g.b, g.s, g.strict + g.ties, t.initial, t.P, t.I, t.J,
                      t.Z, t.R, t.actions(g.b), t.splits(), t.merges(),
                      t.split_retire, t.split_zip, t.immediate(g.b),
                      t.internal(g.b), t.factors(), t.crossings, t.retire, t.ri}) std::cout << v << ' ';
        std::cout << '\n';
    }
}
"""
KEYS = "r b s G g P I J Z R A splits merges split_retire split_zip immediate M K crossings retire ri".split()


def inject(header, dest):
    source = header.read_text()
    hooks = (
        ("struct GStats {", "struct GStats { PortMeter ports;"),
        ("int prev=-2;", "st.ports.start(A,top); st.ports.start(A,bot); int prev=-2;"),
        ("int winner=-1;", "int winner=-1; st.ports.before(A,x,y);"),
    )
    for needle, new in hooks:
        if source.count(needle) != 1:
            raise ValueError("check the scalar source hook: " + needle)
        source = source.replace(needle, new)
    dest.mkdir(parents=True, exist_ok=True)
    with (dest / "gapcontract.hpp").open("x") as out:
        out.write("#include <array>\n")
        out.write((HERE / "port_meter.hpp").read_text())
        out.write(source)


def batch():
    for sigma, limit in ((2, 14), (3, 9)):
        for n in range(1, limit + 1):
            for col in product(range(sigma), repeat=n):
                if oracle_setup(col) is not None:
                    yield str(sigma), col, 0
    yield from families()
    rng = Random(7496)
    for _ in range(1000):
        size = rng.randrange(12, 180)
        alphabet = rng.choice([2, 2, 3, 5, 13])
        word = [rng.randrange(alphabet) for i in range(size)]
        if all(word[d:] + word[:d] != word for d in range(1, size)):
            yield "random", *bwt(word)
    for w in [1, 2, 5, 16, 31, 64]:
        for b in [2, 4, 8, 16, 32]:
            m = 2 * (w + 1)
            col = [b + (i + 1) % m for i in range(m)]
            col += [j for j in range(b) for _ in range(w + 1)]
            assert oracle_setup(col) is not None
            yield "rotate", col, 0


def check(tmp):
    (tmp / "main.cpp").write_text(MAIN)
    exe = tmp / "check"
    subprocess.run(
        [os.environ.get("CXX", "c++"), "-O2", "-std=c++17", str(tmp / "main.cpp"), "-o", str(exe)],
        check=True,
    )
    records, cases = [], []
    for name, col, rho in batch():
        rec = runs(col)
        n, strips = charts(rec)
        row = [len(rec)] + [v for e, h, w, _ in strips for v in (e, h, w)]
        records.append(" ".join(map(str, row)))
        cases.append((name, rec, rho, n))
    result = subprocess.run(
        [str(exe)], input="\n".join(records) + "\n", text=True, check=True, stdout=subprocess.PIPE
    )
    lines = result.stdout.splitlines()
    assert len(lines) == len(cases)
    out = {}
    for line, (name, rec, rho, n) in zip(lines, cases):
        v = dict(zip(KEYS, map(int, line.split())))
        _, _, a = regroup(rec, rho)
        for k, ref in zip(
            "P I J Z R A splits merges".split(),
            "port_losses inner port_steps z revisits actions splits merges".split(),
        ):
            assert v[k] == a[ref], (name, rec, k, v, a)
        assert v["G"] == v["b"] + v["s"] + v["P"] + v["I"]
        assert v["splits"] == v["split_zip"] + v["split_retire"]
        _, _, _, ref = words(rec)
        full = closed(rec)
        assert v["M"] == ref["M"] == full["M"]
        assert v["K"] == ref["K"] == full["K"]
        assert v["immediate"] == v["M"] + v["Z"] + ref["port_updates"], (name, rec, v, ref)
        if name == "rotate":
            assert v["split_retire"] == v["b"] and v["A"] == v["b"] + 1
        label = name if name in ("2", "3", "rotate", "random") else "structured"
        total = out.setdefault(label, Counter())
        weight = n if name in ("2", "3") else 1
        total.update({k: x * weight for k, x in v.items()})
        total.update(dict(columns=1, weight=weight))
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--header", type=Path, default=OLD)
    parser.add_argument("--emit", type=Path)
    args = parser.parse_args()
    if args.emit:
        inject(args.header, args.emit)
    else:
        with tempfile.TemporaryDirectory() as d:
            inject(args.header, Path(d))
            check(Path(d))
