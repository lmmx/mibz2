#!/usr/bin/env python3
"""ind_pesw.py (INV1 induction, candidate PES-W): build-free exactness replay and census of a
predicated elimination step over register tail windows, against the shipped BM8 semantics
(ind_elimsim.eliminate = src/open/endpoint/out_scratch_flat.rs:2060-2187 at pin 10ffe9de12b6).

PES-W step (one data-flow body for all three kinds; only rare exits branch):
  lt, gt, eq = aw<bw, aw>bw, aw==bw                         (flags, no branch)
  s = gt; P = gt ? y : x; pP = head of side s's window (= prev(P, s))
  Qa = gt ? x : (eq ? prev(y,0) : y); nq = gt ? next(x,1) : next(y,0)   (loads hoisted)
  back = pP == (gt ? x : y)        (rare exit; the shipped ny==0 / nx==0 / ny0==0 case)
  stores: next(pP,s)=0; prev(P,s)=Qa; next(P,s)=nq; next(Qa,s)=P; prev(nq,s)=P;
          width(P)=min(aw,bw); word(P)=join; next(eq ? prev(y,1) : DUMMY, 1)=0
  join: both 32 B words loaded and stored unconditionally, stop advanced by (wx&&wy)*(m+n),
        word = wx==0 ? wy : wy==0 ? wx : new (cmov); a word > 32 B stays a (rare) branch
  next tails from the windows: x' = (lt|eq) ? W0[0] : x; y' = (gt|eq) ? W1[0] : y, with the
        entries' widths/words; aw' = (lt|eq) ? width(W0[0]) : aw-bw (symmetric for bw')
  refill: shift the advanced side's window, load prev/width/word of its new last entry.
A collision at depth D: after the step the shifted window differs from the true list (the
moved node was inserted inside the window region); the kernel must reload that window.

Checks: (1) the unified predicated update (hoisted loads, dummy-node store, back exit) reproduces
the shipped replay exactly on every capture; (2) collision rate by window depth D; (3) the counts
that price the body (kinds, empty words, cold joins, r2_E/U_E for the cell bound).

    python3 ind_pesw.py          # all 16 captures, about 20 s
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ind_elimsim as E  # noqa: E402
from load import blocks, load  # noqa: E402

DMAX = 4


def r2(prev, nxt, width, m):
    """r2_E = |{top piece right ends > m} U {bottom piece right ends > m}| of the initial arena."""
    ends = []
    for s in (0, 1):
        e, i, p = set(), nxt[s][0], 0
        while i:
            p += width[i]
            if p > m:
                e.add(p)
            i = nxt[s][i]
        ends.append(e)
    return len(ends[0] | ends[1])


def walk(prev, s, t, k):
    out = []
    for _ in range(k):
        t = prev[s][t]
        out.append(t)
        if t == 0:
            out.extend([0] * (k - len(out)))
            break
    return out


def pes_eliminate(prev, nxt, width, word, n, census):
    dummy = len(width)
    for s in (0, 1):
        prev[s].append(0)
        nxt[s].append(0)
    width.append(0)
    word.append(())
    left, steps = n, 0
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]
    wx, wy = word[x], word[y]
    while left:
        w = min(aw, bw)
        assert 0 < w <= left
        left -= w
        steps += 1
        if x == y:                                   # rare exit (0 on Wikidata), shipped code
            census["sc"] += 1
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0
            nxt[1][py] = 0
            x, y = px, py
            aw, bw, wx, wy = width[x], width[y], word[x], word[y]
            continue
        lt, gt = aw < bw, aw > bw
        eq = not lt and not gt
        s = 1 if gt else 0
        P = y if gt else x
        pP = prev[s][P]
        base = x if gt else y
        py0, ny0, nx1, py1 = prev[0][y], nxt[0][y], nxt[1][x], prev[1][y]   # hoisted loads
        wd = wx + wy                                 # join; equals the other word if one is empty
        census["kind"][("lt", "gt", "eq")[0 if lt else 1 if gt else 2]] += 1
        census["empty"][(len(wx) == 0, len(wy) == 0)] += 1
        if wx and wy:
            census["join"] += 1
            census["join_bytes"] += len(wd)
            if len(wx) > 32 or len(wy) > 32:
                census["cold"] += 1
        W0 = walk(prev, 0, x, DMAX + 1)
        W1 = walk(prev, 1, y, DMAX + 1)
        if pP == base:                               # rare exit: back case, shipped code per kind
            census["back"] += 1
            if lt:
                px = prev[0][x]; nxt[0][px] = 0; ny = nxt[0][y]
                prev[0][x] = y; nxt[0][x] = ny; nxt[0][y] = x; prev[0][ny] = x
                width[x] = aw; word[x] = wd; bw -= aw
                if ny == 0:
                    wx = wd
                else:
                    x = px; aw, wx = width[x], word[x]
            elif gt:
                py = prev[1][y]; nxt[1][py] = 0; nx = nxt[1][x]
                prev[1][y] = x; nxt[1][y] = nx; nxt[1][x] = y; prev[1][nx] = y
                width[y] = bw; word[y] = wd; aw -= bw
                if nx == 0:
                    wy = wd
                else:
                    y = py; bw, wy = width[y], word[y]
            else:
                px = prev[0][x]; nxt[0][px] = 0
                q0, r0 = prev[0][y], nxt[0][y]
                prev[0][x] = q0; nxt[0][x] = r0; nxt[0][q0] = x; prev[0][r0] = x
                q1 = prev[1][y]; nxt[1][q1] = 0
                width[x] = aw; word[x] = wd
                if r0 == 0:
                    wx = wd
                else:
                    x = px; aw, wx = width[x], word[x]
                y = q1; bw, wy = width[y], word[y]
            continue
        Qa = x if gt else (py0 if eq else y)
        nq = nx1 if gt else ny0
        nxt[s][pP] = 0
        prev[s][P] = Qa
        nxt[s][P] = nq
        nxt[s][Qa] = P
        prev[s][nq] = P                              # nq == 0 writes the sentinel; restored at exit
        width[P] = w
        word[P] = wd
        nxt[1][py1 if eq else dummy] = 0
        adv0, adv1 = (lt or eq), (gt or eq)
        # selects (cmov in the kernel); the entries' widths/words are read after the stores
        if lt:
            bw -= aw
        if gt:
            aw -= bw
        if adv0:
            x = W0[0]
            aw, wx = width[x], word[x]
        if adv1:
            y = W1[0]
            bw, wy = width[y], word[y]
        N0 = walk(prev, 0, x, DMAX)
        N1 = walk(prev, 1, y, DMAX)
        for D in range(1, DMAX + 1):
            p0 = W0[1:1 + D] if adv0 else W0[0:D]
            p1 = W1[1:1 + D] if adv1 else W1[0:D]
            if p0 != N0[:D] or p1 != N1[:D] or P in p0 or P in p1:
                census["coll"][D] += 1
    prev[0][0] = x
    prev[1][0] = y
    if x:
        width[x] = aw
    if y:
        width[y] = bw
    for s in (0, 1):
        prev[s].pop()
        nxt[s].pop()
    width.pop()
    word.pop()
    return steps


def main():
    tot = {}
    print("block      steps   r2_E  U_E/st  lt/gt/eq           wx0  wy0  both  join  cold   back  "
          "coll D=1..4 (per step)            exact")
    for b in blocks():
        B = load(b)
        m = int(B.meta["m"])
        ar = E.arena(B)
        prev, nxt, width, word = ar[0], ar[1], ar[2], ar[3]
        r2e = r2(prev, nxt, width, m)
        ref = ([l[:] for l in prev], [l[:] for l in nxt], width[:], word[:])
        st_ref, _p, _pb = E.eliminate(*ref, B.n)
        fin_ref = E.final_pieces(*ref)
        c = dict(sc=0, back=0, join=0, join_bytes=0, cold=0, kind=dict(lt=0, gt=0, eq=0),
                 empty={(a, d): 0 for a in (False, True) for d in (False, True)},
                 coll={D: 0 for D in range(1, DMAX + 1)})
        st = pes_eliminate(prev, nxt, width, word, B.n, c)
        fin = E.final_pieces(prev, nxt, width, word)
        exact = (st == st_ref and fin == fin_ref)
        k = c["kind"]
        e = c["empty"]
        name = f"{b[0]}-b{b[1]}"
        print(f"{name:9s} {st:6d} {r2e:6d} {1 - r2e / st:6.3f}  "
              f"{k['lt'] / st:.3f}/{k['gt'] / st:.3f}/{k['eq'] / st:.3f}  "
              f"{(e[(True, False)] + e[(True, True)]) / st:.3f} {(e[(False, True)] + e[(True, True)]) / st:.3f} "
              f"{e[(True, True)] / st:.3f} {c['join'] / st:.3f} {c['cold'] / st:.4f} {c['back']:4d}  "
              + " ".join(f"{c['coll'][D] / st:.4f}" for D in range(1, DMAX + 1)) + f"   {exact}")
        g = b[0]
        t = tot.setdefault(g, dict(steps=0, r2=0, lt=0, gt=0, eq=0, wx0=0, wy0=0, both=0, join=0,
                                   cold=0, back=0, sc=0, exact=True, **{f"c{D}": 0 for D in range(1, DMAX + 1)}))
        t["steps"] += st
        t["r2"] += r2e
        for kk in ("lt", "gt", "eq"):
            t[kk] += k[kk]
        t["wx0"] += e[(True, False)] + e[(True, True)]
        t["wy0"] += e[(False, True)] + e[(True, True)]
        t["both"] += e[(True, True)]
        t["join"] += c["join"]
        t["cold"] += c["cold"]
        t["back"] += c["back"]
        t["sc"] += c["sc"]
        t["exact"] &= exact
        for D in range(1, DMAX + 1):
            t[f"c{D}"] += c["coll"][D]
    for g, t in tot.items():
        s = t["steps"]
        print(f"\n{g}: steps {s}  r2_E {t['r2']} (r2/steps {t['r2'] / s:.4f}, U_E share {1 - t['r2'] / s:.4f})  "
              f"lt {t['lt'] / s:.4f} gt {t['gt'] / s:.4f} eq {t['eq'] / s:.4f}  wx==0 {t['wx0'] / s:.4f} "
              f"wy==0 {t['wy0'] / s:.4f} both {t['both'] / s:.4f}  join {t['join'] / s:.4f} cold {t['cold'] / s:.4f}  "
              f"back {t['back']} self_close {t['sc']}  exact {t['exact']}")
        print("   collisions per step by window depth: " +
              "  ".join(f"D={D} {t[f'c{D}'] / s:.4f}" for D in range(1, DMAX + 1)))


if __name__ == "__main__":
    main()
