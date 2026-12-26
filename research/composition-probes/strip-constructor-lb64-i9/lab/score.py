"""Weighted counts from Callgrind totals, and the paired ratios under three weightings."""
import re
import sys
from pathlib import Path


def totals(stem, parts):
    found = [part(f"{stem}-{p}") for p in parts]
    return {k: sum(e[k] for e in found) for k in found[0]}


def part(path):
    text = Path(path).read_text()
    names = re.search(r"^events: (.*)$", text, re.M).group(1).split()
    e = dict(zip(names, map(int, re.search(r"^(?:totals|summary): (.*)$", text, re.M).group(1).split())))
    e.setdefault("Bim", 0)
    return e


def price(e, issue=1.0, miss=1.0):
    return (issue * e["Ir"] / 4 + miss * (14 * (e["Bcm"] + e["Bim"]) + e["D1mr"] + e["D1mw"]
            + 4 * (e["DLmr"] + e["DLmw"]) + 8 * e["I1mr"]))


def main(work, pairs):
    print("pair\tpart\tcell\tU_base\tU_ratio\tissue_only\tmisses_x2\tdIr\tdBcm\tdBim\tdD1\tdDL")
    for pair in pairs:
        new, old = pair.split("/")
        for corpus in ("wiki", "h06"):
            for layout in "DJ":
              for parts in (("plan",), ("finish",), ("plan", "finish")):
                a, b = (totals(f"{work}/cg/{x}-{layout}-{corpus}", parts) for x in (old, new))
                r = [price(b, *w) / price(a, *w) for w in ((1, 1), (1, 0), (1, 2))]
                d = {k: b[k] - a[k] for k in a}
                print(f"{pair}\t{'+'.join(parts)}\t{corpus}-{layout}\t{price(a):.0f}\t" + "\t".join(f"{x:.5f}" for x in r)
                      + f"\t{d['Ir']}\t{d['Bcm']}\t{d['Bim']}\t{d['D1mr'] + d['D1mw']}\t{d['DLmr'] + d['DLmw']}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
