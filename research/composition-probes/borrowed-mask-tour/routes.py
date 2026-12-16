"""Full byte checks, paid decoder route coverage and independent valid controls."""

import os
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
t = here.parents[2] / "target/borrowed-mask-tour"
results = Path(os.environ.get("BORROWED_RESULTS", here / "data"))
for arm in sys.argv[1:]:
    with (results / f"{arm}-valid.tsv").open("x") as f:
        print("input route bytes fold counts".replace(" ", "\t"), file=f)
        for src in [
            t / "train.bz2",
            *sorted(x for x in (t / "guards").glob("*.bz2") if x.stem != "textx8"),
        ]:
            for route in (
                ["serial", "bz_w2", "pool_w2", "vec3"]
                if src.stem == "train"
                else ["serial", "bz_w2"]
            ):
                r = subprocess.run(
                    [t / arm / "run", "U", route, src, "1", src.with_suffix(".raw")],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                if r.returncode:
                    print(r.stderr)
                    r.check_returncode()
                row = r.stdout.split()
                assert int(row[9]) == src.with_suffix(".raw").stat().st_size
                print(
                    src.stem,
                    route,
                    row[9],
                    row[11],
                    r.stderr.strip() or "-",
                    sep="\t",
                    file=f,
                    flush=True,
                )
