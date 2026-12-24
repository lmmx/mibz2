"""Lemma L2 coverage: share of visits x where a chase-time rule could compute links[next(x)] from a per-CODE
table T[code(x)] = (code', delta): every row of every band carrying code(x) has its successor in one band c' and
next(next(x)) = next(x) + delta.  Two bounds: per BAND (ignores code sharing; upper bound) and per CODE
(literal codes are shared by all literal bands of a byte, long codes by content).  usage: python3 l2_cover.py IDS"""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits")
import blocks as B
import openc
for i in map(int, sys.argv[1:]):
    b = B.load(i)
    lk = openc.links(b.L, b.p)
    m, succ, bandof, code = lk["m"], lk["succ"], lk["bandof"], lk["code"]
    y = succ
    tb = bandof[y]                      # band of next(x)
    d2 = succ[y] - y                    # next(next(x)) - next(x)
    nb = int(bandof.max()) + 1
    def const_per(key, val, nkey):
        lo = np.full(nkey, np.iinfo(np.int64).max); hi = np.full(nkey, np.iinfo(np.int64).min)
        np.minimum.at(lo, key, val); np.maximum.at(hi, key, val)
        return lo == hi
    okb = const_per(bandof, tb, nb) & const_per(bandof, d2, nb)
    band_cov = float(okb[bandof].mean())
    nc = int(code.max()) + 1
    okc = const_per(code, tb, nc) & const_per(code, d2, nc)
    code_cov = float(okc[code].mean())
    # same with "code of next" instead of band of next (the spelled word only needs code', not the band)
    cn = code[y]
    okc2 = const_per(code, cn, nc) & const_per(code, d2, nc)
    print(json.dumps(dict(id=i, m=m, per_band_cover=round(band_cov, 4), per_code_cover=round(code_cov, 4),
                          per_code_cover_codeprime=round(float(okc2[code].mean()), 4))), flush=True)
