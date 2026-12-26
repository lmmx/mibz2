"""Seven frozen HELD bands of waves/W1/text-order-reconstruction.md s8, tested with the inventor's own agg.py and
twin_agg.py (run unchanged on HELD files). usage: python3 agg_tor.py TOR.jsonl TWIN.jsonl LABEL"""
import re
import subprocess
import sys

W1 = "/home/user/mibz2/research/uc-intermediate/waves/W1/text-order-reconstruction"
tor, twin, lab = sys.argv[1], sys.argv[2], sys.argv[3]
a = subprocess.run(["python3", f"{W1}/agg.py", tor], capture_output=True, text=True, check=True).stdout
t = subprocess.run(["python3", f"{W1}/twin_agg.py", twin, tor], capture_output=True, text=True, check=True).stdout
open(f"out/tor-agg-{lab}.txt", "w").write(a)
open(f"out/twin-agg-{lab}.txt", "w").write(t)
# 1 recurrence failures
rec = re.search(r"recurrence verified: ([\d,]+) steps.*?(\d+) failures", a)
# 2 byte-level OOL per copy, runs radius 32 ('all' row of the first table)
sect = a.split("== byte-level greedy LZ77 parse")[1].split("\n== ")[0]
allrow = [l for l in sect.splitlines() if l.startswith("all |")][0].split("|")
ool32 = float(allrow[10])
# 3 visit resume break-free share
bf = float(re.search(r"resume step break-free .*?= ([\d.]+)", a).group(1))
# 4 resume out of line, every geometry
ol = re.search(r"resume step out of the source's line: (.*)", a).group(1)
olv = [float(x) for x in re.findall(r"([\d.]+)(?:,|$)", ol)]
# 7 decisive test minimum over geometries
dec = re.findall(r"^(byte|visit)\s+\S+\s*: OOL .*?->\s+([\d.]+) -\s+([\d.]+) ms x1", a, re.M)
dmin = {k: min(float(lo) for kk, lo, hi in dec if kk == k) for k in ("byte", "visit")}
# 5, 6 BEST_STRICT skip/m at theta 1 and 8
bs = [float(x) for x in re.search(r"best_strict\s+skip/m ([\d. ]+?)\s+copies", t).group(1).split()]
blocks = re.search(r"blocks (\d+)", t).group(1)
rows = [("recurrence failures", int(rec.group(2)), "== 0", int(rec.group(2)) == 0, f"0 (TRAIN), {rec.group(1)} steps checked"),
        ("byte-level OOL per copy, runs radius 32", ool32, "2.0-2.6", 2.0 <= ool32 <= 2.6, "TRAIN 2.26"),
        ("visit resume break-free share", bf, "<= 0.001", bf <= 0.001, "TRAIN 0.00013"),
        ("resume out of line, minimum over geometries", min(olv), ">= 0.95", min(olv) >= 0.95, "TRAIN >= 0.9708"),
        ("BEST_STRICT skipped/m, theta 8", bs[3], "0.27-0.33", 0.27 <= bs[3] <= 0.33, "TRAIN 0.3020"),
        ("BEST_STRICT skipped/m, theta 1", bs[0], "0.41-0.48", 0.41 <= bs[0] <= 0.48, "TRAIN 0.4446"),
        ("decisive test minimum (visit / byte) ms x1", f"{dmin['visit']:.2f} / {dmin['byte']:.2f}", "> 14.1",
         min(dmin.values()) > 14.1, "TRAIN 18.44 / 20.28")]
print(f"[{lab}] tor blocks from {tor}; twin blocks {blocks}")
for name, v, band, ok, ref in rows:
    print(f"  {name:46s} {str(v):>16s}  band {band:10s} {'confirmed' if ok else 'OUT-OF-BAND'}   ({ref})")
print("  BEST_STRICT skip/m at theta 1/2/4/8:", bs)
