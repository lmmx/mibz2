"""Small derived tables (E0 from the params tables; model deltas from the replay curves).
  python3 -B extras.py growth  > out/edges-growth.txt   edges extent beyond each block's own need under O1/O2/O3/O4
  python3 -B extras.py fdist   > out/distinct-f.txt     distinct DEV: per-block frozen-rule credit fraction f by stack
  python3 -B extras.py bb      > out/model-bb.txt       replay B/B deltas vs 0.5.38 and QueueTape's increment by capacity
B/B from the replay: (write-miss lines x 128 + read-miss lines x 64) / 900,000 B per Open block (a write miss costs a
fill and a write-back; the frozen rule's factor 2)."""
import csv
import sys

import model as M
from ledger import sizes, edges_layout, al, OUT_KIB, L3


def growth():
    print("# edges extent beyond the block's own need (KiB) under each overlay; FlatSlice placement")
    for sset in ("x1", "distinct"):
        P = M.rd(M.PARAMS[sset])
        for fl in (["flat"], ["flat", "strip", "lit"], ["flat", "strip", "lit", "syms"]):
            over, cnt, mx = [], 0, 0
            for p in P:
                d = sizes(p)
                _, need, _ = edges_layout(p, d, fl)
                o = (need - d["edges_need_b"]) / 1024
                over.append(o); cnt += o > 0; mx = max(mx, need)
            print(f"{sset}\t{'+'.join(fl)}\tblocks growing edges {cnt}/{len(P)}\tmean growth {sum(over)/len(over):.1f} KiB"
                  f"\tmax growth {max(over):.1f}\tmax extent {mx/1024:.0f} KiB")
        fs = [al((17 * p["ns"] + 12) * 4 + (4096 if 5 * p["ns"] < 1024 else 0)) / 1024 for p in P]
        sp = [(p["put_bytes"] + 256) / 1024 for p in P]
        print(f"{sset}\tFlatSlice start (17ns+12)*4 mean {sum(fs)/len(fs):.1f} KiB; used span mean {sum(sp)/len(sp):.1f}"
              f" max {max(sp):.1f} KiB (shipped limit <= 512 KiB)")


def fdist():
    print("# distinct DEV (60 blocks): mean per-block frozen-rule credit fraction f = min(1, removed/excess), alloc basis")
    rows = list(csv.DictReader(open("out/ledger-blocks-distinct.tsv"), delimiter="\t"))
    by = {}
    for r in rows:
        by.setdefault(r["stack"], []).append(r)
    for st, rs in by.items():
        fs = []
        for r in rs:
            exc = float(r["ws_open_alloc"]) + OUT_KIB - L3
            rem = float(r["ws_open_alloc"]) - float(r["ws_alloc"])
            fs.append(min(1, rem / exc) if exc > 0 else 1)
        print(f"{st}\tmean f {sum(fs)/len(fs):.3f}\tmin {min(fs):.3f}\tmax {max(fs):.3f}")


def bb():
    for sset in ("x1", "distinct"):
        rows = list(csv.DictReader(open(f"out/curves-{sset}.tsv"), delimiter="\t"))
        cols = [c for c in rows[0] if c[:2] in ("fa", "sa")]
        T = {(r["sched"], r["stack"], r["kind"]): r for r in rows}

        def d(sched, st, c, base="open"):
            return ((float(T[(sched, st, "w")][c]) - float(T[(sched, base, "w")][c])) * 128 +
                    (float(T[(sched, st, "r")][c]) - float(T[(sched, base, "r")][c])) * 64) / 900000
        print(f"## {sset}: replay B/B delta vs 0.5.38 layout")
        print("sched\tstack\t" + "\t".join(cols))
        for sched in ("1w", "10w"):
            for st in sorted({k[1] for k in T if k[0] == sched and k[1] != "open"}, key=len):
                print(f"{sched}\t{st}\t" + "\t".join(f"{d(sched, st, c):+.3f}" for c in cols))
        print(f"## {sset}: QueueTape increment (10w) by capacity")
        for base in ("a2", "a2+flat", "a2+flat+strip+lit+lut", "a2+flat+strip+lit+lut+syms"):
            st = base + "+qt"
            if ("10w", st, "w") in T:
                print(f"over {base}\t" + "\t".join(f"{c}:{d('10w', st, c, base):+.3f}" for c in cols))


if __name__ == "__main__":
    {"growth": growth, "fdist": fdist, "bb": bb}[sys.argv[1]]()
