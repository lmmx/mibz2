"""Use the six small guards of the earlier frame-pool comparison."""

from pathlib import Path
import sys, shutil

here = Path(__file__).resolve().parent
for name in ["pattern", "text", "runs", "random", "records", "onebyte"]:
    if name in ["pattern", "text", "runs"]:
        parent = here.parent / "a6b-aos6fp-ship-i9/corpora"
    elif name == "onebyte":
        parent = here.parent / "middle-workers-open"
    else:
        parent = here.parents[1] / "pooled-division/corpora"
    shutil.copy(parent / (name + ".bz2"), Path(sys.argv[1]))
