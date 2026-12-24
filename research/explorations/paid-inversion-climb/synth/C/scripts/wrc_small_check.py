#!/usr/bin/env python3
"""wrc_small_check.py (climb b, seed-sys-wire-run-contract): exhaustive small-suite exactness of the
descending-rank literal contraction under the body's selection policies.

For every block of #4010's exhaustive small suite (synth/tools.py T._small(), reference artefact Links:
link[d] = (next row, word), the band byte is word[-1], the chase starts at mark[1]) and for every byte
order in {frozen rank table, its reverse, 4 seeded random orders}, K in {1, 2, 3, inf}, inline cap in
{3, 16} and exclusion policy in {none, refined (words ending in a quartet of their band byte),
random half of the bands}, the sweep visits byte buckets in descending rank and, inside a bucket, rows
in ascending d; d (band byte a, word w) takes its target t when

    rank(a) < rank(F(t)), t is a one-byte (literal) row, depth(t) < K, t != mark[1], d not excluded,
    len(w) + len(current word of t) <= cap

and then link[d] = (next(t), w ++ word(t)). Checks, every case:

  * closure: every retained row points at a retained row, and the cycle count of the permutation is
    unchanged (a pulled row is spliced out of its own cycle; no cycle loses all its rows);
  * single-cycle blocks (the reference tour covers all m rows, as every valid non-periodic bzip2 block
    does): the contracted chase from mark[1], stopped at m' = m - pulled hops (the decoder's taken == m'
    test) or n bytes, spells the reference Output;
  * multi-cycle blocks (periodic texts and malformed columns): the shipped 12-lane chase declines them
    (taken != m or trace_cycle fails, out_tail_tour.rs:1534-1587), and so does the contracted chase,
    because the cycle count is unchanged; the shipped fallback (open.rs:1527-1530, walk: spell from the
    mark until n bytes) then runs on the contracted links, and its n bytes must equal the same walk on
    the shipped links (a pulled row's bytes are spliced into its source's word, so the start cycle's
    byte sequence is unchanged).

    python3 wrc_small_check.py
"""
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))
import tools as T  # noqa: E402
from wrc_census import rank_table  # noqa: E402


def contract(link, start, rk, K, cap, excluded):
    m = len(link)
    nxt = [t for t, _w in link]
    wrd = [tuple(w) for _t, w in link]
    lit = [len(w) == 1 for w in wrd]
    depth = [0] * m
    dead = [False] * m
    order = sorted(range(m), key=lambda d: (-rk[wrd[d][-1]], d))
    pulled = 0
    for d in order:
        if excluded(d, wrd[d]):
            continue
        t = nxt[d]
        a = wrd[d][-1]
        if (rk[wrd[t][0]] > rk[a] and lit[t] and depth[t] < K and t != start and not dead[t]
                and len(wrd[d]) + len(wrd[t]) <= cap):
            # t's own link is final: its bucket (byte F(t) = word(t)[-1]) has higher rank
            wrd[d] = wrd[d] + wrd[t]
            nxt[d] = nxt[t]
            depth[d] = 1 + depth[t]
            dead[t] = True
            pulled += 1
    return nxt, wrd, dead, pulled


def chase(nxt, wrd, start, n, limit):
    out, r, hops = [], start, 0
    while hops < limit:
        w = wrd[r]
        out.extend(w)
        r = nxt[r]
        hops += 1
        if len(out) >= n:
            break
    return tuple(out[:n]), hops


def main():
    rk0 = rank_table().tolist()
    orders = [("frozen", rk0), ("reverse", [255 - r for r in rk0])]
    for s in range(4):
        p = list(range(256))
        random.Random(s).shuffle(p)
        orders.append((f"random{s}", p))
    cases = fails = single = multi = pulled_tot = rows_tot = 0

    def cycles(nxt, alive):
        seen, c = set(), 0
        for r0 in alive:
            if r0 in seen:
                continue
            c += 1
            r = r0
            while r not in seen:
                seen.add(r)
                r = nxt[r]
        return c

    small = T._small()
    for bi, (env, _b) in enumerate(small):
        link, mark, n = env["Links"]
        start = mark[1]
        want = tuple(env["Output"])
        m = len(link)
        nxt0 = [t for t, _w in link]
        c0 = cycles(nxt0, range(m))
        rng = random.Random(1000 + bi)
        half = {d for d in range(m) if rng.random() < 0.5}
        policies = [("none", lambda d, w: False),
                    ("refined", lambda d, w: len(w) >= 4 and len(set(w[-4:])) == 1),
                    ("randhalf", lambda d, w, h=half: d in h)]
        for _on, rk in orders:
            for K in (1, 2, 3, 10**9):
                for cap in (3, 16):
                    for _pn, pol in policies:
                        nxt, wrd, dead, pulled = contract(link, start, rk, K, cap, pol)
                        alive = [d for d in range(m) if not dead[d]]
                        ok = all(not dead[nxt[d]] for d in alive) and not dead[start]
                        ok = ok and cycles(nxt, alive) == c0
                        if c0 == 1:
                            got, _hops = chase(nxt, wrd, start, n, m - pulled)
                            ok = ok and got == want
                            single += 1
                        else:
                            got, _h = chase(nxt, wrd, start, n, 10 * n * m + 10)
                            ref, _h0 = chase(nxt0, [tuple(w) for _t, w in link], start, n, 10 * n * m + 10)
                            ok = ok and got == ref
                            multi += 1
                        cases += 1
                        fails += int(not ok)
                        pulled_tot += pulled
                        rows_tot += m
    print(f"small blocks={len(small)} cases={cases} single_cycle={single} multi_cycle={multi} fails={fails} "
          f"pulled/rows={pulled_tot / max(rows_tot, 1):.4f}")


if __name__ == "__main__":
    main()
