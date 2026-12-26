"""Literal-row byte histogram on TRAIN (x1 ord < 117), to re-derive the S64 class independently.
Usage: python3 h0.py > h0_train.json"""
import json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B
from c1 import structure
if __name__ == "__main__":
    ids = list(map(int, sys.argv[1:]))
    h = np.zeros(256, np.int64)
    for i in ids:
        s = structure(B.load(i, "x1"))
        h += np.bincount(s["fb"][s["wl"] == 1], minlength=256)
    print(json.dumps(dict(ids=len(ids), hist=h.tolist())))
