"""Per-structure write/read misses per Open block at the A2-calibrated (1,536 KiB) and nominal (2,048 KiB) FA capacity
and the 2 MiB set-associative check, for chosen stacks.  Usage: python3 -B groups.py SSET SCHED > out/groups-SSET-SCHED.tsv"""
import sys
import model as M

CONF = [("open", []), ("a2", ["a2"]), ("a2+qt", ["a2", "qt"]), ("S_nohaz", ["a2", "flat", "strip", "lit"]),
        ("S_nohaz+qt", ["a2", "flat", "strip", "lit", "qt"]), ("S_syms", ["a2", "flat", "strip", "lit", "syms"]),
        ("S_syms+qt", ["a2", "flat", "strip", "lit", "syms", "qt"])]
if __name__ == "__main__":
    sset, sched = sys.argv[1], sys.argv[2]
    nb = len(M.rd(M.PARAMS[sset]))
    print("sset\tsched\tstack\tgroup\tkind\ttouches\tfa1536\tfa2048\tsa2048\tfa16384")
    for name, fl in CONF:
        _, rows = M.run(sched, fl, sset)
        for x in rows:
            if x["level"] in ("group", "total"):
                print(f"{sset}\t{sched}\t{name}\t{x['name']}\t{x['kind']}\t{x['touches']/nb:.0f}\t{x['fa1536']/nb:.0f}\t"
                      f"{x['fa2048']/nb:.0f}\t{x['sa2048']/nb:.0f}\t{x['fa16384']/nb:.0f}", flush=True)
