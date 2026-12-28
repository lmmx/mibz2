#!/usr/bin/env python3
"""The nine registered inputs: `inputs.py CACHE FILES.json [--without-corpus]`.

Seven are files of this repository. x4 and h06 are made as `bench-strip-constructor-lb64-i9` made them,
by its own `arms.py`, and each file is checked against its registered SHA-256 here in every case.

A run needs all nine. --without-corpus is for a checkout that has no corpora/wikidata.bz2 (it is built,
not tracked): x1 and x4, which are made of it, are then left out of FILES.json, by name.
"""

import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(ROOT / "research/composition-probes/strip-constructor-lb64-i9/i9")]
import arms
import plan

SHIP = "research/composition-probes/a6b-aos6fp-ship-i9/corpora"
POOL = "research/pooled-division/corpora"
CORPUS = ROOT / "corpora/wikidata.bz2"
INPUTS = {
    "x4": ("CACHE/wikidata-x4.bz2", arms.X4),
    "x1": ("corpora/wikidata.bz2", arms.WIKIDATA),
    "h06": ("CACHE/wikidata-h06.bz2", arms.H06),
    "text": (
        f"{SHIP}/text.bz2",
        "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    ),
    "random": (
        f"{POOL}/random.bz2",
        "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",
    ),
    "records": (
        f"{POOL}/records.bz2",
        "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b",
    ),
    "runs": (
        f"{SHIP}/runs.bz2",
        "24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec",
    ),
    "pattern": (
        f"{SHIP}/pattern.bz2",
        "bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3",
    ),
    "onebyte": (
        "research/composition-probes/middle-workers-open/onebyte.bz2",
        "fe83f12dd7b68f263d44f27080c7c21168eaca3ef9c5f54a73a061b262068bb8",
    ),
}


def main():
    assert set(INPUTS) == set(plan.FILES)
    cache, out = Path(sys.argv[1]).resolve(), {}
    arms.inputs(cache)
    for name, (path, want) in INPUTS.items():
        p = cache / path[6:] if path.startswith("CACHE/") else ROOT / path
        if name in ("x4", "x1") and sys.argv[3:] == ["--without-corpus"] and not CORPUS.is_file():
            print(f"NOT CHECKED: {name}: there is no corpora/wikidata.bz2 here")
            continue
        if not p.is_file():
            sys.exit(f"inputs.py: {name}: {p} is missing")
        got = hashlib.sha256(p.read_bytes()).hexdigest()
        if got != want:
            sys.exit(f"inputs.py: {name} is {got}, not the registered {want}")
        print(f"{got}  {name}")
        out[name] = str(p)
    Path(sys.argv[2]).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
