#!/usr/bin/env python3
"""Side check: with balanced K=3 sub-pieces, margins on SUB-piece ends give the same bands as ORIGINAL ends
(no band spans a balancing cut).  Usage: python3 subend.py ID ..."""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/simd-realisation")
import blocks as B, ktsim as K  # noqa: E402

for a_ in sys.argv[1:]:
    b = B.load(int(a_)); T = K.fpiece_table(b)
    a, w, par, S, _ = K.balance(T); ST = K.subtable(T, a, w, par, S)
    SB = K.serial_bands(T, ST, S)
    T2 = dict(T)                       # treat every sub-piece as its own 'original' piece
    send = np.append(S[1:], b.n)
    T2["ostart"], T2["oend"] = S, send
    T2["otype"] = ST["stype"]; T2["odelta"] = T["odelta"][ST["spar"]]
    ST2 = dict(ST); ST2["spar"] = np.arange(len(S))
    SB2 = K.serial_bands(T2, ST2, S)
    same = len(SB["x"]) == len(SB2["x"]) and (SB["x"] == SB2["x"]).all() and (SB["dr"] == SB2["dr"]).all()
    print(json.dumps(dict(block=int(a_), bands_orig=len(SB["x"]), bands_sub=len(SB2["x"]), identical=bool(same))))
