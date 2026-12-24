"""Own experiment (21:11Z): the full induction grammar's first-occurrence copy frontier, sum_{l(V)>=L} l(V)(d(V)-1)/N
(d = incoming child slots from reachable rules, plus the root), against the greedy LZ77 envelope on the same text."""

import sys, os, random, collections, io, contextlib, bz2, time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import os

exec(
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "partial_induction_levels.py"))
    .read()
    .split("def trajectory")[0]
)


def induce_rec(rows, f, obs, removed, rules):
    keep = [x for x in rows if x not in removed]
    g = {}
    o = {}
    for x in keep:
        y = f[x]
        acc = obs[x]
        ch = [obs[x]]
        while y in removed:
            acc = acc + obs[y]
            ch.append(obs[y])
            y = f[y]
        g[x] = y
        o[x] = acc
        if len(ch) > 1 and acc not in rules:
            rules[acc] = tuple(ch)
    return keep, g, o


def grammar(text, eps=1.0, seed=1):
    perm, lab0 = lf_from_text(text)
    n = len(perm)
    rows, f, obs = init(perm, lab0, "itin")
    rng = random.Random(seed)
    rules = {}
    W = 0
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        W += d
        finv = {y: x for x, y in f.items()}
        if rng.random() < 0.8:
            atoms, corner, _, _ = structure(rows, f, lab)
            P = {a for a in range(d) if rng.random() < 0.5}
            U = {
                rows[i]
                for s in ur.subset(ur.stretches(atoms, corner, P), eps, rng)
                for q in s
                for i in range(atoms[q][0], atoms[q][1])
            }
        else:
            ch = set(ur.subset(list(range(d)), eps, rng))
            U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in ch}
        rows, f, obs = induce_rec(rows, f, obs, U, rules)
    root = obs[rows[0]]
    r0 = max(lab0) + 1
    # reachable DAG and incoming slots
    d = collections.Counter({root: 1})
    seen = {root}
    st = [root]
    while st:
        v = st.pop()
        for c in rules.get(v, ()):
            d[c] += 1
            if c not in seen:
                seen.add(c)
                st.append(c)
    return n, r0, W, d, len(seen)


for name, raw in [
    (
        "JSONL records",
        open(
            os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
            + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl",
            "rb",
        ).read()[:200000],
    ),
    (
        "Rust source",
        bz2.decompress(
            open(
                os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
                + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
                "rb",
            ).read()
        )[:200000],
    ),
]:
    t0 = time.time()
    n, r, W, d, G = grammar(raw)
    ph = lz_envelope(raw)
    print(
        f"{name}: N={n}, r={r}, reachable rules {G} ({G / r:.2f} r), W/r={W / r:.2f} ({time.time() - t0:.0f}s)"
    )
    for L in (16, 32, 64, 128):
        fr = sum(len(v) * (c - 1) for v, c in d.items() if len(v) >= L) / n
        lz = sum(l for i, l, s in ph if l >= L and s >= 0) / n
        print(f"   L={L:3d}: induction-grammar copy frontier {fr:6.1%}   LZ77 envelope {lz:6.1%}")
