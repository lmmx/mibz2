"""Q7: same-byte literal pairs ('aa', excluded by B3's strict order) and AaBand exposure, x1 TRAIN.
  aa      visits t with lit[t], lit[t+1], byte[t] == byte[t+1] (both S64): the cut B3 cannot take
  dead_aa B3-nat dead rows (skipped v) whose text starts with two equal bytes (rows an RLE1 search can start at)
Usage: python3 q7.py ID [ID...]"""
import sys, json
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
sys.path.insert(0, HERE)
from q4 import tour_codes
S64 = json.load(open(HERE + "/s64.json"))["S64"]
inS = np.zeros(256, bool); inS[np.array(S64)] = True
for i in map(int, sys.argv[1:]):
    byte, lit, anchor_t = tour_codes(i)
    m = len(byte); nb = np.roll(byte, -1); nl = np.roll(lit, -1)
    aa = lit & nl & (byte == nb) & inS[byte]
    base = lit & inS[byte] & nl & inS[nb]; base[(anchor_t - 1) % m] = False
    elig = base & (nb > byte)
    patched = np.zeros(m, bool)
    for a in range(255, -1, -1):
        idx = np.flatnonzero(elig & (byte == a))
        if len(idx): patched[idx] = ~patched[(idx + 1) % m]
    dead = np.roll(patched, 1)                 # dead[t] = patched[t-1]
    nn = np.roll(byte, -2)
    dead_aa = dead & (nb == byte)              # dead literal row whose next visit starts with the same byte
    print(json.dumps(dict(id=i, m=m, aa=int(aa.sum()), dead=int(dead.sum()), dead_aa=int(dead_aa.sum()))), flush=True)
