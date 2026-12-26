"""Greedy search over byte classes X = {L in S} + p maximising the all-in break-even cell price c*_allin
(price.py model, full recomputation of every candidate on the given TRAIN blocks; E0 counts).

usage: python3 greedy.py START_HEX ROUNDS ID [ID ...]      (START_HEX e.g. 2c for ',')
"""
import json
import sys
from collections import defaultdict

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import frontier as FR  # noqa: E402
import price as PR  # noqa: E402


def pooled(ctxs, X_of):
    F = defaultdict(float)
    for c in ctxs:
        res = FR.census(c, X_of(c), want_bwd=False)
        for k, v in res.items():
            F[k] += v
    return F


def main():
    start = FR.hexset(sys.argv[1]); rounds = int(sys.argv[2]); ids = list(map(int, sys.argv[3:]))
    assert all(i < 117 for i in ids)
    ctxs = [FR.Ctx(FR.B.load(i, "x1")) for i in ids]
    op = pooled(ctxs, lambda c: c.R.copy())
    m_tr = op["V"]; scale = PR.M_X1 / m_tr; kb = PR.OPEN_BANDS_X1 / (op["p_G"] * scale); nb = len(ids)
    hist = np.zeros(256)
    for c in ctxs:
        hist += np.bincount(c.L, minlength=256)
    cand = [int(x) for x in np.argsort(-hist)[:40]]
    for x in (0x2c, 0x3a, 0x22, 0x7b, 0x7d, 0x5b, 0x5d):
        if x not in cand:
            cand.append(x)

    def evaluate(S):
        S = sorted(S)
        F = pooled(ctxs, lambda c: np.isin(c.L, S))
        F["E_fwd_lit"] = F.get("E_fwd_lit", 0)
        r = PR.price_family("sepx:" + "".join(f"{x:02x}" for x in S), F, scale, nb, kb, m_tr)
        return r

    cur = set(start)
    best = evaluate(cur)
    log = [dict(step=0, set=sorted(cur), c=best["c_allin"], V_m=best["V_m"], E=best["E_ch_x1"], B=best["B"][0])]
    print(json.dumps(log[-1]), flush=True)
    for rd in range(1, rounds + 1):
        trial = []
        for x in cand:
            S = cur ^ {x}
            if not S:
                continue
            r = evaluate(S)
            trial.append((r["c_allin"], x, r))
        trial.sort(key=lambda t: -t[0])
        top = [(round(t[0], 4), (chr(t[1]) if 32 <= t[1] < 127 else hex(t[1])), "+" if t[1] not in cur else "-")
               for t in trial[:8]]
        print(json.dumps(dict(round=rd, top=top)), flush=True)
        if trial[0][0] <= best["c_allin"]:
            break
        _, x, best = trial[0]
        cur ^= {x}
        log.append(dict(step=rd, set=sorted(cur), c=best["c_allin"], V_m=best["V_m"], E=best["E_ch_x1"],
                        B=best["B"][0]))
        print(json.dumps(log[-1]), flush=True)
    print(json.dumps(dict(final=sorted(cur), chars="".join(chr(x) for x in sorted(cur)), c_allin=best["c_allin"],
                          c_lohi=(best["c_allin_lo"], best["c_allin_hi"]), V_m=best["V_m"], E_ch=best["E_ch_x1"],
                          Lam=best["Lam_KiB"], cons=best["consumer"][0], fixed=best["fixed"][0])), flush=True)


if __name__ == "__main__":
    main()
