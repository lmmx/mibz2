"""Per-unit E1 table from out/cg/*.json. usage: python3 tools/table.py"""
import glob
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
R = {}
for f in sorted(glob.glob(f"{ROOT}/out/cg/*.json")):
    r = json.load(open(f))
    R[r["tag"]] = r


def units(r):
    bl = r["blocks"]
    if r["mode"] == "open":
        hops = sum(b["m"] for b in bl)
        pieces = sum(b["bands"] for b in bl)
    else:
        hops = sum(b["V"] for b in bl)
        pieces = sum(b["pieces"] for b in bl)
    return dict(blocks=len(bl), hops=hops, pieces=pieces, bytes=sum(b["len"] for b in bl))


def row(tag, st):
    r = R[tag]
    u = units(r)
    s = r["stages"][st]
    d1 = s["D1mr"] + s["D1mw"]
    ll = s["DLmr"] + s["DLmw"]
    br = s["Bcm"] + s["Bim"]
    h = u["hops"]
    return f"{tag:24s} {st:6s} blk {u['blocks']:2d} hops {h:8d}  Ir/h {s['Ir']/h:6.2f}  D1rd/h {s['D1mr']/h:6.3f} D1wr/h {s['D1mw']/h:6.3f}  LLrd/h {s['DLmr']/h:6.3f} LLwr/h {s['DLmw']/h:6.3f}  mis/h {br/h:6.3f}  per-piece Ir {s['Ir']/u['pieces']:7.1f}"


if __name__ == "__main__":
    for split in ("train", "dev"):
        for st in ("rle1", "wire", "chase", "emit"):
            for mode in ("open", "spi-a", "spi-b"):
                for temp in ("warm", "cold"):
                    for ll in ("L2", "L3"):
                        tag = f"{mode}-{temp}-{ll}-{split}"
                        if tag in R and (st != "rle1" or mode != "open"):
                            print(row(tag, st))
            print()
