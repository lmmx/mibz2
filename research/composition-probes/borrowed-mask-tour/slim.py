"""Link the exact step 10 calls separately and recover all twelve input streams."""

import hashlib
import shutil
from concurrent.futures import ThreadPoolExecutor

from build import base, here, root, target


def link(mode):
    folder = "stock" if mode == "plain" else "dispatch"
    lib = target / folder / ("libmibz2_" + folder + ".rlib")
    flags = ["--cfg", 'feature="out-scratch-flat"', "--cfg", mode]
    base["link_bin"]("slim-" + mode, lib, here / "slim.rs", flags, lto=True)


if __name__ == "__main__":
    for ext in ("raw", "bz2"):
        with (target / ("all." + ext)).open("wb") as f:
            for half in ("train", "held"):
                with (target / (half + "." + ext)).open("rb") as s:
                    shutil.copyfileobj(s, f)
    assert (target / "all.bz2").read_bytes() == (
        root / "corpora/wikidata.bz2"
    ).read_bytes()
    modes = ["plain", "prefix", "open"]
    base["link_bin"].__globals__.update(BASE=target, BIN=target)
    with ThreadPoolExecutor(3) as ex:
        list(ex.map(link, modes))
    for mode in modes:
        print(
            mode, hashlib.sha256((target / ("slim-" + mode)).read_bytes()).hexdigest()
        )
