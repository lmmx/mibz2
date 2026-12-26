"""Check the final-branch CFG correction against complete earlier output."""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from lab import FLAGS
from page_lowering import collect as pages
from page_trial import MODES
from routes import cfg
from tail_lowering import ROOT
from tail_lowering import collect as extents


def check(saved):
    # No synthetic successor at the end. A named local target is real.
    assert cfg([(1, "ret"), (2, "jmp 1")])[1] == {1: [], 2: [1]}
    assert cfg([(1, "ret"), (2, "jne 1")])[1] == {1: [], 2: [1]}
    assert cfg([(1, "ret"), (2, "jne 3")])[1] == {1: [], 2: []}
    assert cfg([(1, "mov eax,0x1")])[1] == {1: []}
    assert cfg([(1, "je 3"), (2, "ret"), (3, "jmp 2")])[1] == {1: [3, 2], 2: [], 3: [2]}
    seen = {}
    count = 0
    for n, file in [(23, "routes"), (26, "control"), (26, "d32q-routes")]:
        old = json.loads((ROOT.parent / f"f{n}/{file}.json").read_bytes())
        if n not in seen:
            if saved is not None:
                seen[n] = json.loads((saved / f"f{n}.json").read_bytes())
            elif n == 23:
                seen[n] = pages(list(MODES), list(FLAGS))
            else:
                seen[n] = extents(["Offset", "D32Q"], list(FLAGS))
        for l, pin in old.items():
            for arm, v in pin.items():
                assert seen[n][l][arm] == v and len(v["paths"]) == 131, (n, l, arm)
                print(n, l, arm, len(v["paths"]), v["binary"], "match")
                count += len(v["paths"])
    assert count == 1310
    print("5 CFG witnesses and", count, "prior page paths in identical reports")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--saved", type=Path, help="Directory of refreshed page and tail extractions")
    check(p.parse_args().saved)
