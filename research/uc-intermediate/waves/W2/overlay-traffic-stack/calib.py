"""Calibration of the modelled replay (model.py) against the 0.5.38 one-worker Cachegrind ledger
(model/inputs/twm-LEDGER.md s2): per-function 2 MiB - 16 MiB DLmw cliff, per Open block (ledger x1 totals / 233;
model TRAIN totals / 117), and the A2 control (ledger s4: -267.9K 2 MiB DLmw x1 = -1,150 lines per Open block).
Usage: python3 -B calib.py > out/calib.txt"""
import model as M

LEDGER = {  # function: (2M DLmw x1, 16M DLmw x1)
    "front": (753406, 3340), "wire": (568005 + 269229, 21677 + 7286), "memset": (600798, 96322),
    "memcpy": (540951, 36861), "induced": (403945, 9432), "flat": (280533 + 170188, 8490 + 4462),
    "chase": (132459, 81), "bitmaps": (94321, 1938), "fill_lut": (82726, 0)}
MAP = {"front": ["queue.front", "strips.front", "spill.front", "edges.front_strips"], "wire": ["edges.wire"],
       "memset": ["tape.memset", "edges.memset"], "memcpy": ["syms.memcpy", "edges.memcpy", "dict.memcpy"],
       "induced": ["edges.induced", "flat.induced", "bands.induced", "dict.induced"], "flat": ["flat.elim"],
       "chase": ["tape.chase"], "bitmaps": ["litone.bitmaps"], "fill_lut": ["lut.fill_lut"]}


def per_block(rows, names, col, nb):
    return sum(x[col] for x in rows if x["level"] == "group" and x["name"] in names and x["kind"] == "w") / nb


def table(rows, nb, label):
    print(f"## {label}: cliff (2 MiB - 16 MiB write misses) per Open block, lines")
    print("function\tledger\tmodel_FA\tmodel_SA\tFA/ledger\tSA/ledger")
    tl = tf = ts = 0.0
    for fn, (m2, m16) in LEDGER.items():
        led = (m2 - m16) / 233
        fa = per_block(rows, MAP[fn], "fa2048", nb) - per_block(rows, MAP[fn], "fa16384", nb)
        sa = per_block(rows, MAP[fn], "sa2048", nb) - per_block(rows, MAP[fn], "sa16384", nb)
        tl += led; tf += fa; ts += sa
        print(f"{fn}\t{led:.0f}\t{fa:.0f}\t{sa:.0f}\t{fa/led:.2f}\t{sa/led:.2f}")
    print(f"listed sum\t{tl:.0f}\t{tf:.0f}\t{ts:.0f}\t{tf/tl:.2f}\t{ts/tl:.2f}")
    tot = [x for x in rows if x["level"] == "total" and x["kind"] == "w"][0]
    print(f"all writes\t{3763848/233:.0f}\t{(tot['fa2048']-tot['fa16384'])/nb:.0f}\t{(tot['sa2048']-tot['sa16384'])/nb:.0f}")


if __name__ == "__main__":
    meta, o = M.run("1w", [])
    nb = 117
    table(o, nb, "0.5.38 layout, one worker (" + meta + ")")
    _, a2 = M.run("1w", ["a2"])
    for col in ("fa2048", "sa2048"):
        d = ([x for x in a2 if x["level"] == "total" and x["kind"] == "w"][0][col]
             - [x for x in o if x["level"] == "total" and x["kind"] == "w"][0][col]) / nb
        print(f"A2 control ({col}): model {d:+.0f} write-miss lines per Open block; ledger -1,150 (-267.9K x1 / 233)")
