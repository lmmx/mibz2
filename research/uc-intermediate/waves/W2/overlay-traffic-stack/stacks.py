"""Replay every stack (model.py) on both schedules and print total write/read misses per Open block at the 2 MiB share
(FA and SA) and 16 MiB, plus the per-structure split.  Usage: python3 -B stacks.py [x1|distinct] > out/stacks-<sset>.tsv"""
import sys
import model as M

STACKS = [("open", []), ("a2", ["a2"]), ("a2+flat+qt", ["a2", "flat", "qt"]), ("a2+flat", ["a2", "flat"]), ("a2+flat+strip", ["a2", "flat", "strip"]),
          ("a2+flat+strip+lit", ["a2", "flat", "strip", "lit"]),
          ("a2+flat+strip+lit+lut", ["a2", "flat", "strip", "lit", "lut"]),
          ("a2+flat+strip+lit+lut+syms", ["a2", "flat", "strip", "lit", "lut", "syms"]),
          ("a2+qt", ["a2", "qt"]), ("a2+flat+strip+lit+lut+qt", ["a2", "flat", "strip", "lit", "lut", "qt"]),
          ("a2+flat+strip+lit+lut+syms+qt", ["a2", "flat", "strip", "lit", "lut", "syms", "qt"])]

if __name__ == "__main__":
    sset = sys.argv[1] if len(sys.argv) > 1 else "x1"
    nb = len(M.rd(M.PARAMS[sset]))
    print("sset\tsched\tstack\tw_fa2048\tw_sa2048\tw_fa16384\tr_fa2048\tr_sa2048\tr_fa16384\tw_fa2560\tw_fa1536\tgroups_fa2048_w")
    for sched in ("1w", "10w"):
        for name, fl in STACKS:
            meta, rows = M.run(sched, fl, sset)
            tw = [x for x in rows if x["level"] == "total" and x["kind"] == "w"][0]
            tr = [x for x in rows if x["level"] == "total" and x["kind"] == "r"][0]
            gs = ";".join(f"{x['name']}={x['fa2048']/nb:.0f}" for x in rows
                          if x["level"] == "group" and x["kind"] == "w" and x["fa2048"] > 0)
            print(f"{sset}\t{sched}\t{name}\t{tw['fa2048']/nb:.0f}\t{tw['sa2048']/nb:.0f}\t{tw['fa16384']/nb:.0f}\t"
                  f"{tr['fa2048']/nb:.0f}\t{tr['sa2048']/nb:.0f}\t{tr['fa16384']/nb:.0f}\t{tw['fa2560']/nb:.0f}\t"
                  f"{tw['fa1536']/nb:.0f}\t{gs}", flush=True)
