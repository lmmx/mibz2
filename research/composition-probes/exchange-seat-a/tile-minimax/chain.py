"""Carry the optimal 8-site tile reading (fair class: cut orientation unknown) up the levels.

The minimax reading of Seat B's 8-site word pays a different set of records from Smart LTR,
so the 16-site level sees different offers. This traces the optimal 8-site policy on
11000000, then prices the 16- and 32-site words with Smart LTR (price_word) and with the
fair 16-site minimax under those offers. The tile total is prefix 6 + the three levels.
"""
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
TP = run_path(str(HERE / "tile_policy.py"), run_name="lib")
TM = TP["TM"]
TILES = TP["TILES"]
TM["setup"].__globals__["FREE_CUT"] = True
TP["TM"]["setup"].__globals__["FREE_CUT"] = True


def paid_by(order, word):
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    paid = set()
    for j in order:
        nb = j + (1 if o(j) else -1)
        paid |= {j} | ({nb} if 0 <= nb < W and o(nb) != o(j) else set())
    return paid


w8 = (1, 1, 0, 0, 0, 0, 0, 0)
D8, base8, words8, trace8 = TP["policy"]("1110", {0, 1, 2, 3}, 8)
opt8 = trace8(w8)
paid8_opt = paid_by(opt8, w8)
_, smart8, paid8_smart = TILES["price_word"]("11000000", "1110", {0, 1, 2, 3})
print(f"8-site: optimum {len(opt8)} calls {opt8}, pays {sorted(paid8_opt)}; Smart LTR {len(smart8)} calls, pays {sorted(paid8_smart)}")
for label, p8 in (("after the optimal 8-site reading", paid8_opt), ("after Smart LTR's 8-site reading", paid8_smart)):
    _, q16, p16 = TILES["price_word"]("1111110001111000", "11000000", p8)
    _, q32, _ = TILES["price_word"]("11000001100111100011000000011100", "1111110001111000", p16)
    d16, n16 = TM["minimax"]("11000000", p8, 16)
    eight = len(opt8) if p8 is paid8_opt else len(smart8)
    print(f"{label}: Smart LTR 16-site {len(q16)}, 32-site {len(q32)}; fair 16-site minimax {d16};"
          f" tile total with Smart LTR above = 6 + {eight} + {len(q16)} + {len(q32)} = {6 + eight + len(q16) + len(q32)}")
