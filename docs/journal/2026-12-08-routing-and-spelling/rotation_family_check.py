"""18:01Z: ChatGPT's depth family L_k = 1 2 ... k 0^{k+2} (odd k >= 7), its split at floor(k/2), the column cbaa and the
column 1 0^{n-1}. Checks: LF is rotation by k+2 on 2k+2 rows (two translation bands), the split preserves LF, the
unsplit free closure stalls and the split one is free with S = r_2 - 1 = 2k, synchronous free rounds and least-fixed-
point rounds, and band-neutral recompression (power rules + non-chaining corner atoms) on the same permutations."""

import collections, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, ends
from rauzy_pieces import pieces, opt, lf_of
from wake_rule_check import is_free, closure_global
from horn_zero_payment_check import static_marks
from recompression_check import run as rrun, bands_of


def free_rounds(b):
    R = 0
    while True:
        fr = [m for m in moves(b) if is_free(b, m)]
        if not fr:
            return R
        used = set()
        batch = []
        for m in fr:
            if used.isdisjoint(m):
                batch.append(m)
                used |= set(m)
        for m in batch:
            if is_free(b, m):
                step(b, m)
        R += 1


def fam(k, split=False):
    if not split:
        return tuple(list(range(1, k + 1)) + [0] * (k + 2))
    j = k // 2
    return tuple(list(range(2, k + 2)) + [0] * j + [1] * (k + 2 - j))


def fresh():
    return collections.Counter({"pair min removed fraction": 1.0, "block max d'/d": 0.0})


if __name__ == "__main__":
    print(
        " k   n   r | translation bands | unsplit stalls, unmarked | split: S_closure = r2-1  free rounds  LFP rounds | neutral: rounds cells power"
    )
    for k in (7, 9, 11, 15, 21, 31, 41, 61):
        a = fam(k)
        b = geometry(a)
        s = fam(k, True)
        bs = geometry(s)
        n = len(a)
        assert (
            b
            and bs
            and lf_of(a) == lf_of(s)
            and all(lf_of(a)[x] == (x + k + 2) % n for x in range(n))
        )
        _, dmin = bands_of(list(range(n)), {x: lf_of(a)[x] for x in range(n)})
        g = dict(b)
        closure_global(g)
        ok, _, _, _ = static_marks(b, n)
        gs = dict(bs)
        Sc = closure_global(gs)
        oks, _, hr, _ = static_marks(bs, n)
        assert len(g) > 1 and not ok and len(gs) == 1 and oks and Sc == pieces(s, 2) - 1 == 2 * k
        out = rrun(s, random.Random(9), True, fresh())
        print(
            f"{k:2d} {n:3d} {len(b):3d} | {dmin:17d} | {'yes':>15s} | {Sc:22d} {free_rounds(dict(bs)):12d} {hr:11d} | {out['R']:6d} {out['cells']:5d} {out['power']:5d}"
        )
    b = geometry((2, 1, 0, 0))
    top, bot = ends(b)
    print(
        "cbaa: corners",
        sorted(top.keys() & bot.keys()),
        "free:",
        [is_free(b, (top[c], bot[c])) for c in sorted(top.keys() & bot.keys())],
    )
    for n in range(4, 13):
        col = tuple([1] + [0] * (n - 1))
        bb = geometry(col)
        out = rrun(col, random.Random(1), True, fresh())
        print(
            f"1 0^{n - 1}: r2-1 = {pieces(col, 2) - 1}, exact S = {opt(bb)}; neutral recompression rounds {out['R']}, cells {out['cells']}, power rules {out['power']}"
        )
