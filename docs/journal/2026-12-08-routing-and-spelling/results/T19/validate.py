"""Checks for t19_bands.py against the journal's reference schedules, on every single-cycle column
(binary <= 12, ternary <= 8, quaternary <= 7: 5,350 columns), and on the 18:01Z rotation family.

  * the batched schedule equals binary_family_check.disjoint_rounds (R, S, U);
  * the free-first largest-cell schedule equals wake_rule_check.run(..., "largest") (S, U);
  * the incremental free set equals a brute-force recomputation after every round, in all four modes;
  * S - U = r2 - 1 (Theorem 2) for the original exchange, elementary and with power rules;
  * reduced and re-reduced exchanges finish at one band;
  * rotation family: the split column's synchronous free closure takes k + 1 rounds (18:01Z), and the reduced
    exchange (two bands) finishes in one power rule.

    python3 validate.py
"""

import contextlib, io, itertools, os, sys
from itertools import groupby

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", ".."))
with contextlib.redirect_stdout(io.StringIO()):
    from binary_family_check import disjoint_rounds
    from rauzy_lane_packet_check import geometry
    from rotation_family_check import free_rounds, fam
    from rauzy_pieces import pieces
    from wake_rule_check import run as wake_run
import t19_bands as t

mismatch = [0, 0]
_refresh = t.Ex.refresh


def checked_refresh(self):
    _refresh(self)
    mismatch[1] += 1
    mismatch[0] += {c for c in self.corners if self.free(*self.move_at(c))} != self.freeset


t.Ex.refresh = checked_refresh


def bands(col):
    return t.bands_of_runs([(a, len(list(g))) for a, g in groupby(col)])


if __name__ == "__main__":
    tot = batch_ok = single_ok = floor_ok = 0
    for alpha, lim in ((2, 12), (3, 8), (4, 7)):
        for n in range(3, lim + 1):
            for col in itertools.product(range(alpha), repeat=n):
                b = geometry(col)
                if not b:
                    continue
                tot += 1
                T, B, W, nn = bands(col)
                r2m1 = pieces(col, 2) - 1
                m = t.schedule(T, B, W)
                s = t.schedule(T, B, W, single=True)
                p = t.schedule(T, B, W, power=True)
                batch_ok += (m["R"], m["S"], m["U"]) == disjoint_rounds(dict(b))
                single_ok += (s["S"], s["U"]) == wake_run(dict(b), "largest")
                floor_ok += (
                    m["S"] - m["U"]
                    == s["S"] - s["U"]
                    == p["S"] - p["U"]
                    == r2m1
                    == t.cuts_r2(T, B, W, nn)[0]
                    and m["left"] == s["left"] == p["left"] == 1
                )
                Tr, Br, Wr, _ = t.merge_regular(T, B, W)
                assert (
                    t.schedule(Tr, Br, Wr)["left"] == 1
                    and t.schedule(T, B, W, dynamic=True)["left"] == 1
                )
    print(
        f"columns {tot}: batched = disjoint_rounds {batch_ok}; single = wake_rule largest {single_ok}; "
        f"S - U = r2 - 1 {floor_ok}; incremental free set wrong after {mismatch[0]} of {mismatch[1]} refreshes"
    )
    assert batch_ok == single_ok == floor_ok == tot and mismatch[0] == 0
    print(
        " k  r  regular d_red | orig R S U carry | split F0 (ref) | reduced R S U | reduced+power R S Z"
    )
    for k in (7, 9, 11, 15, 21, 31):
        T, B, W, n = bands(fam(k))
        Ts, Bs, Ws, _ = bands(fam(k, True))
        Tr, Br, Wr, mm = t.merge_regular(T, B, W)
        o = t.schedule(T, B, W)
        sp = t.schedule(Ts, Bs, Ws)
        red = t.schedule(Tr, Br, Wr)
        rp = t.schedule(Tr, Br, Wr, power=True)
        ref = free_rounds(dict(geometry(fam(k, True))))
        assert sp["F0"] == ref == k + 1 and rp["Z"] == 1
        print(
            f"{k:2d} {len(T):2d} {mm:8d} {len(Tr):5d} | {o['R']:6d} {o['S']:3d} {o['U']:2d} {o['carry']:5d} | "
            f"{sp['F0']:8d} ({ref}) | {red['R']:9d} {red['S']:2d} {red['U']:2d} | {rp['R']:15d} {rp['S']:2d} {rp['Z']:2d}"
        )
    # Regression: dynamic re-reduction must remap surviving corner carries across coordinate collapse.
    import random as _rnd

    _rng = _rnd.Random(42)
    _s = [_rng.choice("aaabbcde") for _ in range(300)]
    _rots = sorted(range(300), key=lambda i: _s[i:] + _s[:i])
    _T, _B, _W, _ = bands([_s[(i - 1) % 300] for i in _rots])
    _d = t.schedule(_T, _B, _W, dynamic=True)
    assert _d["left"] == 1 and _d["carry"] == 4, _d
