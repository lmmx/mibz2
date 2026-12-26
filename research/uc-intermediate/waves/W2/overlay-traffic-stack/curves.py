"""Capacity curves (FA-LRU write and read misses per Open block at every capacity of the tool) for every stack and
schedule; the effective-capacity calibration uses these.  Usage: python3 -B curves.py SSET > out/curves-SSET.tsv"""
import sys
import model as M
from stacks import STACKS

CAPS = [256, 1024, 1536, 1792, 2048, 2304, 2560, 3072, 4096, 8192, 16384, 32768]
if __name__ == "__main__":
    sset = sys.argv[1]
    nb = len(M.rd(M.PARAMS[sset]))
    print("sset\tsched\tstack\tkind\t" + "\t".join(f"fa{c}" for c in CAPS) + "\tsa2048\tsa16384\toutput_w")
    for sched in ("1w", "10w"):
        for name, fl in STACKS:
            meta, rows = M.run(sched, fl, sset)
            outw = [x for x in rows if x["level"] == "group" and x["name"] == "output.spell"][0]["fa2048"] / nb
            for kind in ("w", "r"):
                t = [x for x in rows if x["level"] == "total" and x["kind"] == kind][0]
                print(f"{sset}\t{sched}\t{name}\t{kind}\t" + "\t".join(f"{t['fa'+str(c)]/nb:.1f}" for c in CAPS)
                      + f"\t{t['sa2048']/nb:.1f}\t{t['sa16384']/nb:.1f}\t{outw:.1f}", flush=True)
