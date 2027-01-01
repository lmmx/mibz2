"""Regenerate and check nine compressed fixtures plus the independent exact bytes."""

import bz2
import shutil
import subprocess
import sys
from pathlib import Path

from collect import CASES, sha
from evidence import ROOT

DATA = "21f17ee6f953542e4b5af5fb3642739f47c90245"
GUARDS = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora"


def main(dst):
    dst.mkdir(parents=True, exist_ok=True)
    for name, enc, size, plain in CASES:
        path = dst / (name + ".bz2")
        if name == "wikidata":
            shutil.copyfile(ROOT / "corpora/wikidata.bz2", path)
        elif name == "wikidata-x4":
            path.write_bytes((dst / "wikidata.bz2").read_bytes() * 4)
        elif name == "wikidata-h06":
            data = subprocess.check_output(
                ["git", "show", DATA + ":prefix/wikidata-20261214/c06.bin"], cwd=ROOT
            )
            # Byte-aligned endpoints of the frozen disjoint block interval (#4187).
            start = 147_976 // 8
            path.write_bytes(
                b"BZh9"
                + data[start : start + 100_075_896 // 8]
                + bytes.fromhex("17724538509084310fa9")
            )
        else:
            directory = {
                "records": ROOT / "research/pooled-division/corpora",
                "random": ROOT / "research/pooled-division/corpora",
                "onebyte": ROOT / "research/composition-probes/middle-workers-open",
            }.get(name, GUARDS)
            shutil.copyfile(directory / path.name, path)
        assert sha(path) == enc
        with bz2.open(path, "rb") as f, (dst / name).open("wb") as g:
            shutil.copyfileobj(f, g, 1 << 20)
        assert (dst / name).stat().st_size == int(size) and sha(dst / name) == plain
        print(name, enc, size, plain, sep="\t")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
