"""Pool lvl_replay.py output and price the SPI forward walk's memory floor at the frozen MODEL prices.

usage: python3 lvl_agg.py out/lvl-train7.jsonl
Prices (MODEL s2 and distinct-residency s3.3, ten workers): an independent L3-hit turn adds D_L3 = 21.27/10 - 0.255
= 1.87 ns [0.82, 3.12]; an L1-missing L2 hit is hidden (0 here, which favours the body); 0.05125 ns an instruction
(4-wide at 0.205 ns a cycle).  Budgets: the checked walk budget of spi--check s8 (1.02 ns an event at the frozen 1.3x margin, 1.83 at 1.0x:
(53.83 - 6.35 fixed - 17.51 merge at a 22-Ir floor - 0.83 guard) / 28.58 M), which carries the depth-first walk's
free dictionary (0.57).  A level-order walk loses it and pays the copy-on-branch dictionary 11.47 (retained-set-
frontier s6), so its budget is lower by (11.47 - 0.57) / 28.583 = 0.381 ns an event.
"""
import json
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
EV = 28.583
DICT = {"dfs": 0.57, "bfs": 11.47}
NS_IR, DL3 = 0.205 / 4, (1.87, 0.82, 3.12)
print("ids", [r["id"] for r in rows])
print("mode\tevents/r\tacc/ev\tL1m/ev\tL2m/ev\tL2m/ev min-max block\tmem ns/ev central [lo, hi]\tbudget 1.3x\tbudget 1.0x\t"
      "Ir/ev left at 1.3x\tIr/ev left at 1.0x")
for m in ("dfs_K", "bfs_K", "dfs_F", "bfs_F"):
    ev = sum(r[m]["events"] for r in rows)
    l1 = sum(r[m]["l1m_ev"] * r[m]["cells"] for r in rows) / ev
    l2 = sum(r[m]["l2m_ev"] * r[m]["cells"] for r in rows) / ev
    acc = sum(r[m]["acc_ev"] * r[m]["cells"] for r in rows) / ev
    per = [r[m]["l2m_ev"] * r[m]["cells"] / r[m]["events"] for r in rows]
    mem = [l2 * d for d in DL3]
    d = DICT[m[:3]]
    b13 = 1.02 - (d - 0.57) / EV
    b10 = 1.83 - (d - 0.57) / EV
    print(f"{m}\t{ev / sum(r['r'] for r in rows):.4f}\t{acc:.3f}\t{l1:.3f}\t{l2:.3f}\t{min(per):.3f}-{max(per):.3f}\t"
          f"{mem[0]:.3f} [{mem[1]:.3f}, {mem[2]:.3f}]\t{b13:.3f}\t{b10:.3f}\t{(b13 - mem[0]) / NS_IR:.1f}\t"
          f"{(b10 - mem[0]) / NS_IR:.1f}")
