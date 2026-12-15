"""Full byte checks, paid decoder route coverage and independent valid controls."""
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
t = here.parents[2] / "target/borrowed-mask-tour"
for arm in sys.argv[1:]:
    with (here / f"data/{arm}-valid.tsv").open("x") as f:
        print("input route bytes fold counts".replace(" ","\t"),file=f)
        for src in [t/"train.bz2",*sorted((t/"guards").glob("*.bz2"))]:
            for route in (["serial","bz_w2","pool_w2","vec3"] if src.stem=="train" else ["serial","bz_w2"]):
                r = subprocess.run([t/arm/"run","U",route,src,"1",src.with_suffix(".raw")],capture_output=True,text=True)
                if r.returncode:
                    print(r.stderr)
                    r.check_returncode()
                row=r.stdout.split()
                assert int(row[9])==src.with_suffix(".raw").stat().st_size
                print(src.stem,route,row[9],row[11],r.stderr.strip() or "-",sep="\t",file=f,flush=True)
