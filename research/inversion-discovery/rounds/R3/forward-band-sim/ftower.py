"""Forward interval tower (variant FT): simulate whole intervals of R rows forward, splitting at F-piece boundaries.

Task = (piece P, F-row interval [y, y+h), D-start of its first row, depth).  Start tasks = non-literal segments
(R-component cut by the F-piece of the row as an F-row); literal segments are literal bands directly.  A step from a
strip-image piece P maps [y, y+h) rigidly to [z, z+h) = [y, y+h) + delta(P) inside fragment(P); the F-pieces
overlapping [z, z+h) are consecutive: Q = piece(z), Q+1, ...; each part becomes a child (no lookup for Q+1..).
A part in an R piece is a band (D-start, width, I-start = pI + offset, word = path bytes).  Depth-first order with a
word stack: children share the parent's prefix, a band's word is stack[0:depth+1].

Counts: interval steps (plain), events at rigid-chain granularity (steps from non-rigid pieces + chain endings into
R), splits (steps with > 1 part), extra children, max depth, and per-segment work (for lanes).
Exactness: bands compared with Open's replay (fsim.open_bands).  usage: python3 ftower.py ID ...
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import blocks as B  # noqa: E402
import fsim  # noqa: E402


def tower(b, T):
    R = T["R"]
    pstart = T["pstart"].tolist(); pend = T["pend"].tolist(); ptype = T["ptype"].tolist()
    pfrag = T["pfrag"].tolist(); pbyte = T["pbyte"].tolist(); pdelta = T["pdelta"].tolist(); pI = T["pI"].tolist()
    pidx = T["pidx"]
    rigid = (T["lastp"] == T["first"]).tolist()           # per fragment
    Dpre = np.concatenate(([0], np.cumsum(R)))
    prevR = np.concatenate(([False], R[:-1]))
    seg_start = R & (~prevR | np.concatenate(([True], pidx[1:] != pidx[:-1])))
    segs = np.flatnonzero(seg_start).tolist()
    # segment ends: next segment start or component end
    d = np.diff(np.concatenate(([0], R.astype(np.int8), [0])))
    ce = np.flatnonzero(d == -1)
    seg_end = []
    nxt_comp_end = np.searchsorted(ce, np.array(segs), side="right")
    for k, s0 in enumerate(segs):
        e = int(ce[nxt_comp_end[k]])
        if k + 1 < len(segs):
            e = min(e, segs[k + 1])
        seg_end.append(e)
    bands = []
    cnt = dict(interval_steps=0, events=0, splits=0, extra_children=0, max_depth=0, lit_bands=0, lookups=0,
               scan6=[0] * 10, max_stack=0)
    seg_work = []          # events per non-literal segment
    ev_parent = []         # event tree (rigid-chain-compressed): parent event id, -1 = segment root
    for s0, s1 in zip(segs, seg_end):
        P0 = int(pidx[s0])
        D0 = int(Dpre[s0])
        if ptype[P0] == 0:        # literal segment = one literal band
            bands.append((D0, s1 - s0, pI[P0] + (s0 - pstart[P0]), bytes([pbyte[P0]])))
            cnt["lit_bands"] += 1
            continue
        ev0 = cnt["events"]
        stack = [(P0, s0, s1 - s0, D0, 0, -1)]
        word = []
        while stack:
            P, y, h, Dst, depth, pe = stack.pop()
            del word[depth:]
            word.append(pbyte[P])
            if ptype[P] == 0:
                bands.append((Dst, h, pI[P] + (y - pstart[P]), bytes(word)))
                continue
            cnt["max_depth"] = max(cnt["max_depth"], depth + 1)
            z = y + pdelta[P]
            cnt["interval_steps"] += 1
            Q = int(pidx[z])
            if not rigid[pfrag[P]]:
                cnt["lookups"] += 1
                sc = Q - int(pidx[(z >> 6) << 6]); cnt["scan6"][min(sc, 9)] += 1
            cnt["max_stack"] = max(cnt["max_stack"], len(stack))
            parts = []
            zz, hh, DD = z, h, Dst
            while True:
                take = min(hh, pend[Q] - zz)
                parts.append((Q, zz, take, DD, depth + 1, None))
                hh -= take
                if hh == 0:
                    break
                zz += take; DD += take; Q += 1
            # event accounting at rigid-chain granularity: a step from a non-rigid fragment ends a super-step;
            # a rigid step ends one only if it lands in an R piece (chain ending into R)
            if (not rigid[pfrag[P]]) or ptype[parts[0][0]] == 0:
                cnt["events"] += 1
                ev_parent.append(pe); pe = len(ev_parent) - 1
            if len(parts) > 1:
                cnt["splits"] += 1; cnt["extra_children"] += len(parts) - 1
                assert not rigid[pfrag[P]]
            for pt in reversed(parts):     # depth first, lowest rows first
                stack.append(pt[:5] + (pe,))
        seg_work.append(cnt["events"] - ev0)
    tower.ev_parent = np.array(ev_parent, np.int64)
    return bands, cnt, np.array(seg_work, np.int64)


def run(i):
    t0 = time.time()
    b = B.load(i)
    T = fsim.piece_table(b)
    bands, cnt, seg_work = tower(b, T)
    S = fsim.simulate(b, T)
    st, _, _ = fsim.stats(b, T, S)
    OB = fsim.open_bands(b)
    ob = sorted((dst, wdt, k, wd) for (k, wdt, dst, wd) in OB["bands"])
    tb = sorted(bands)
    out = dict(block=i, m=int(T["R"].sum()), bands=len(tb), equal_open=(tb == ob), serial_steps=st["steps"],
               serial_super=st["super_steps"], **cnt, nonlit_segments=int(len(seg_work)),
               longest_segment_events=int(seg_work.max()) if len(seg_work) else 0)
    out["tower_steps_vs_serial"] = round(cnt["interval_steps"] / st["steps"], 4)
    out["tower_events_vs_serial_super"] = round(cnt["events"] / st["super_steps"], 4)
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
