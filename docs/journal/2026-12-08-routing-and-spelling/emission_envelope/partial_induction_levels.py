"""Own experiment (21:11Z): partial induction + residual walk. Run the uniform policy (itinerary bands) on a proxy block
and, after every round t, record: live rows m_t (residual walk steps), bands d_t, cumulative band work W_t, and the
fraction of decoded bytes that a first-occurrence copier could take from the live tokens: occurrences, other than
the first, of live tokens of length >= L (L = 16, 64)."""

import sys, os, random, collections, io, contextlib, numpy as np, bz2, time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
from observable_recompression_check import init, bands, induce, structure
import uniform_removal_check as ur

import os

exec(
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "lz77_envelope.py"))
    .read()
    .split("src=bz2.decompress")[0]
)


def lf_from_text(t):
    sa = sa_doubling(t, True)
    n = len(t)
    a = np.frombuffer(t, dtype=np.uint8)
    L = a[(sa - 1) % n]
    order = np.argsort(L, kind="stable")
    lf = np.empty(n, dtype=np.int64)
    lf[order] = np.arange(n)
    lab = np.concatenate(([0], np.cumsum(L[1:] != L[:-1])))
    return lf.tolist(), lab.tolist()


def trajectory(text, eps=1.0, seed=1):
    perm, lab0 = lf_from_text(text)
    n = len(perm)
    rows, f, obs = init(perm, lab0, "itin")
    rng = random.Random(seed)
    W = 0
    out = []
    while True:
        lab, d = bands(rows, f, obs)
        m = len(rows)
        occ = collections.Counter(obs[x] for x in rows)
        cp = {L: sum(len(w) * (c - 1) for w, c in occ.items() if len(w) >= L) / n for L in (16, 64)}
        out.append((m, d, W, cp[16], cp[64]))
        if m <= 1:
            break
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
        rows, f, obs = induce(rows, f, obs, U)
    return n, out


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
    n, tr = trajectory(raw)
    print(f"{name}: n={n}, r={tr[0][1]}, rounds={len(tr) - 1} ({time.time() - t0:.0f}s)")
    print("   t    m_t     d_t   W_t/r  n/m_t  copyable(L>=16) copyable(L>=64)")
    r = tr[0][1]
    for t, (m, d, W, c16, c64) in enumerate(tr):
        if t % 2 == 0 or m < n / 32:
            print(
                f"  {t:2d} {m:7d} {d:7d} {W / r:6.2f} {n / m:6.1f}   {c16:7.1%}        {c64:7.1%}"
            )
        if m < 200:
            break
