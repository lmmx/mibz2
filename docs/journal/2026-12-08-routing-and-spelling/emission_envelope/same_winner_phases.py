"""Usage: python3 same_winner_phases.py JSON JSONL RUST  (the 200 kB raw proxies, as ../cells_duplicate_birth_checks/).
Own experiment (02:12Z, 9 Dec): general same-winner phases (Zorich acceleration) in marked right-end induction,
beside ChatGPT's equal-spelling cohorts. A phase is a maximal run of consecutive elementary cuts with the same
physical winner band strictly wider than each loser (either direction: source winner or image winner), no marks.
Within a phase of k cuts the geometry is one range splice (k - 1 splices saved) whatever the losers spell; the k
loser words U.V_i stay k word constructions unless the V_i are equal (ChatGPT's cohort case)."""

import sys
from collections import Counter
from pathlib import Path
import numpy as np
import os

sys.path.insert(
    0,
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "cells_duplicate_birth_checks"),
)
from w16_proxy_overlay_check import BandList, rle1, sa_doubling


def phases(t):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    cuts = sorted(set([0, p, p + 1, n] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()))
    labels = last[cuts[:-1]].tolist()
    width = np.diff(cuts).tolist()
    mark = [v == p for v in cuts[:-1]]
    ids = list(range(len(width)))
    images = BandList(sorted(ids, key=labels.__getitem__))
    sources = BandList(ids)
    w = labels.copy()
    names = {}
    steps = 0
    runs = []
    cur = None
    k = 0
    distinct = set()
    while sources.last != images.last:
        x, v = sources.last, images.last
        u, h = w[x], w[v]
        if width[x] > width[v] and not mark[x] and not mark[v]:
            key = ("src", x)
        elif width[v] > width[x] and not mark[x] and not mark[v]:
            key = ("img", v)
        else:
            key = None
        loser_word = h if key and key[0] == "src" else u
        if key is not None and key == cur:
            k += 1
            distinct.add(loser_word)
        else:
            if cur is not None:
                runs.append((k, len(distinct)))
            cur, k, distinct = key, (1 if key else 0), ({loser_word} if key else set())
        name = names.setdefault((u, h), 256 + len(names))
        sz = min(width[x], width[v])
        m = mark[x] or mark[v]
        if width[v] > width[x]:
            width[v] -= sz
            new = x
            sources.remove(x)
            sources.insert_after(x, v)
        elif width[x] > width[v]:
            width[x] -= sz
            new = v
            images.remove(v)
            images.insert_after(v, x)
        else:
            new = x
            images.remove(v)
            sources.remove(x)
            sources.replace(v, x)
        w[new] = name
        mark[new] = m
        steps += 1
    if cur is not None:
        runs.append((k, len(distinct)))
    return steps, runs


for path in sys.argv[1:]:
    t = rle1(Path(path).read_bytes()[:200000])
    steps, runs = phases(t)

    def saved(th, eq=None):
        return sum(k - 1 for k, d in runs if k >= th and (eq is None or (d == 1) == eq))

    words_saved = sum(k - d for k, d in runs if k >= 2)
    print(
        f"{Path(path).name}: elementary cuts {steps}; same-winner phases >= 2: {sum(1 for k, d in runs if k >= 2)}, "
        f"splices saved {saved(2)} ({saved(2) / steps:.1%}); at k >= 8: {saved(8)} ({saved(8) / steps:.1%}); "
        f"of which equal-loser phases {saved(8, True)}; word constructions shareable (k - distinct losers, k >= 2): {words_saved}; "
        f"max phase {max(k for k, d in runs)}"
    )

print(
    "--- word constructions under physical identities: per-phase sharing only, against global interning ---"
)


def sharing(t, policy):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    cuts = sorted(set([0, p, p + 1, n] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()))
    labels = last[cuts[:-1]].tolist()
    width = np.diff(cuts).tolist()
    mark = [v == p for v in cuts[:-1]]
    ids = list(range(len(width)))
    images = BandList(sorted(ids, key=labels.__getitem__))
    sources = BandList(ids)
    w = labels.copy()
    size = {c: 1 for c in set(labels)}
    nxt = 256
    made = 0
    made_long = 0
    table = {}
    cur = None
    while sources.last != images.last:
        x, v = sources.last, images.last
        u, h = w[x], w[v]
        if width[x] > width[v] and not mark[x] and not mark[v]:
            key = ("src", x)
        elif width[v] > width[x] and not mark[x] and not mark[v]:
            key = ("img", v)
        else:
            key = None
        if policy == "phase" and key != cur:
            table = {}
        cur = key
        m = mark[x] or mark[v]
        if policy == "fresh" or m or (policy == "phase" and key is None) or (u, h) not in table:
            nm = nxt
            nxt += 1
            size[nm] = size[u] + size[h]
            made += 1
            made_long += size[nm] > 16
            if not m and policy != "fresh" and not (policy == "phase" and key is None):
                table[(u, h)] = nm
        else:
            nm = table[(u, h)]
        sz = min(width[x], width[v])
        if width[v] > width[x]:
            width[v] -= sz
            new = x
            sources.remove(x)
            sources.insert_after(x, v)
        elif width[x] > width[v]:
            width[x] -= sz
            new = v
            images.remove(v)
            images.insert_after(v, x)
        else:
            new = x
            images.remove(v)
            sources.remove(x)
            sources.replace(v, x)
        w[new] = nm
        mark[new] = m
    return made, made_long


for path in sys.argv[1:]:
    t = rle1(Path(path).read_bytes()[:200000])
    res = {pol: sharing(t, pol) for pol in ("fresh", "phase", "global")}
    print(
        f"{Path(path).name}: words constructed (all / > 16 B): fresh {res['fresh']}, per-phase table {res['phase']}, global table {res['global']}"
    )
