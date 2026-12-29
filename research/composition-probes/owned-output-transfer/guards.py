"""Use the six small guards of the earlier frame-pool comparison."""

import shutil
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
for name in ["pattern", "text", "runs", "random", "records", "onebyte"]:
    if name in ["pattern", "text", "runs"]:
        parent = here.parent / "a6b-aos6fp-ship-i9/corpora"
    elif name == "onebyte":
        parent = here.parent / "middle-workers-open"
    else:
        parent = here.parents[1] / "pooled-division/corpora"
    shutil.copy(parent / (name + ".bz2"), Path(sys.argv[1]))

# Same exact 142-block cut used in the previous physical guards.
sys.path.insert(0, str(here.parent / "strip-constructor-lb64-i9/i9"))
import arms  # noqa: E402

Path(sys.argv[1], "h06.bz2").write_bytes(arms.window())
