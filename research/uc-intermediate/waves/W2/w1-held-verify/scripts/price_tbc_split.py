"""Re-price the W1 text-order bodies (price.py, executed unchanged except its TRAIN constants) with a split's own
counts: M_TR/N_TR, the byte-level parse totals of Body A, and the BEST_STRICT coverage/copies of Body B from
twin_agg output. DIST (source distance shares, 12 TRAIN blocks) is kept: no HELD re-census of it.
usage: python3 price_tbc_split.py LABEL TOR_AGG.txt TWIN_AGG.txt  -> out/price-tor-LABEL.txt"""
import re
import sys

lab, tor_agg, twin_agg = sys.argv[1:4]
src = open("/home/user/mibz2/research/uc-intermediate/waves/W1/text-order-reconstruction/price.py").read()
ta = open(twin_agg).read()
m_ = int(re.search(r"m ([\d,]+)\s+twins", ta).group(1).replace(",", ""))
row = [l for l in ta.splitlines() if l.startswith("best_strict")][0]
nums = re.findall(r"[\d.,]+", row)
skip = [float(x) for x in nums[0:4]]
cop = [int(x.replace(",", "")) for x in nums[4:8]]
tg = open(tor_agg).read()
n_ = int(re.search(r"n ([\d,]+)\s+m", tg).group(1).replace(",", ""))
sec = tg.split("== byte-level greedy LZ77 parse")[1].split("\n== ")[0]
allrow = [l for l in sec.splitlines() if l.startswith("all |")][0].split("|")
copies, steps = int(allrow[1].replace(",", "")), int(allrow[3].replace(",", ""))
ool32 = float(allrow[10]); ool16 = float(allrow[9])
rep = {
    "M_TR, N_TR = 13_042_101, 105_298_817": f"M_TR, N_TR = {m_}, {n_}",
    "cop_A = 2_906_696 * SN": f"cop_A = {copies} * SN",
    "steps_A = 105_288_426 * SN": f"steps_A = {steps} * SN",
    "ool_best = 6_559_020 * SN": f"ool_best = {round(ool32 * copies)} * SN",
    "ool_r16 = 7_400_167 * SN": f"ool_r16 = {round(ool16 * copies)} * SN",
    "COV = {1: 0.4446, 2: 0.3876, 4: 0.3482, 8: 0.3020}": f"COV = {{1: {skip[0]}, 2: {skip[1]}, 4: {skip[2]}, 8: {skip[3]}}}",
    "COP = {1: 1_998_002, 2: 659_709, 4: 292_377, 8: 120_419}": f"COP = {{1: {cop[0]}, 2: {cop[1]}, 4: {cop[2]}, 8: {cop[3]}}}",
}
for a, b in rep.items():
    assert src.count(a) == 1, a
    src = src.replace(a, b)
import io, contextlib
buf = io.StringIO()
with contextlib.redirect_stdout(buf):
    exec(compile(src, "price.py(substituted)", "exec"), {"__name__": "__main__"})
out = f"[{lab}] substitutions: " + "; ".join(rep.values()) + "\n" + buf.getvalue()
print(out)
open(f"out/price-tor-{lab}.txt", "w").write(out)
