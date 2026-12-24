#!/usr/bin/env python3
"""Exact multi-sweep schedule for the bidirectional parses (lex-parse, Phi-BMS). ANALYSIS ONLY.

Law. Sweep the text left to right repeatedly; in a sweep, byte j becomes final iff its source byte src(j)
is final when j is processed. With f(explicit) = 0 and, for a copy byte, f(j) = max(1, f(src(j))) when
src(j) < j (processed earlier in the same sweep) and f(j) = f(src(j)) + 1 when src(j) > j and src(j) is not
explicit (needs the previous sweep; a forward edge to an explicit byte gives f(j) = 1), induction on the
(acyclic: rank strictly decreases along src for both parses) source chain gives f(j) = 1 + #forward edges
with a non-explicit target on j's chain (fixed point re-checked below). Processing every byte exactly once, in sweep f(j), in text
order within the sweep, is therefore exact. A free oracle can hand the consumer the parse already split into
sub-phrases of constant f (a sub-phrase is a maximal piece of one phrase with one f value): the consumer is
then an LZ-style copy loop over those sub-phrases, sweep by sweep. Forward-source sub-phrases are charged
at the L3 gather class (their sources were written one or more sweeps earlier).
Usage: python3 bms_sched.py ID [ID ...] -> out/bms_sched.jsonl
"""
import json, os, sys, time
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B  # noqa: E402
import ct  # noqa: E402
from census import hist_lc_dc  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def schedule(st, ln, q, explicit_byte, n):
    """st, ln: phrases (partition of [0, n)); q: phrase source start (-1 for explicit phrases);
    explicit_byte: bool per byte. Returns f per byte and sub-phrase arrays."""
    pidx = np.repeat(np.arange(len(st)), ln)
    pos = np.arange(n, dtype=np.int64)
    src = np.where(q[pidx] >= 0, (q[pidx] + pos - st[pidx]) % n, pos)
    src = np.where(explicit_byte, pos, src)
    w = ((src > pos) & ~explicit_byte[src]).astype(np.int64)  # a forward edge to an explicit byte costs no sweep
    w[explicit_byte] = 0
    P, D = src.copy(), w.copy()
    for _ in range(21):
        D = D + D[P]
        P = P[P]
    assert explicit_byte[P].all(), 'chain did not reach an explicit byte (cycle?)'
    f = np.where(explicit_byte, 0, 1 + D)
    # fixed-point check of the sweep law (unique solution on an acyclic source graph)
    fs = f[src]
    want = np.where(src < pos, np.maximum(1, fs), fs + 1)
    assert (f[~explicit_byte] == want[~explicit_byte]).all(), 'sweep recurrence violated'
    # sub-phrases: split where the phrase changes or f changes
    cut = np.ones(n, bool)
    cut[1:] = (pidx[1:] != pidx[:-1]) | (f[1:] != f[:-1])
    sst = np.flatnonzero(cut)
    sln = np.diff(np.append(sst, n))
    sf = f[sst]
    ssrc = src[sst]
    fwd = ssrc > sst
    return f, sst, sln, sf, ssrc, fwd


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, sa, lcp = b.n, b.sa, b.lcp
    isa = b.isa()
    sa64 = sa.astype(np.int64)
    out = dict(id=i, n=n)
    # lex-parse
    lst, lln = ct.lex_parse(sa, lcp, isa)
    lrow = isa[lst]
    llit = (lrow == 0) | (lcp[lrow] == 0)
    lq = np.where(llit, -1, sa64[np.maximum(lrow - 1, 0)])
    ex = np.zeros(n, bool)
    ex[lst[llit]] = True
    # Phi-BMS
    rst, _, _ = b.runs()
    cuts = np.unique(np.append(sa64[rst], 0))
    pst, pln = cuts, np.diff(np.append(cuts, n))
    prow = isa[pst]
    pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
    C = b.C()
    fhead = np.zeros(n, bool)
    fhead[np.unique(C[np.bincount(b.L, minlength=256)[:256] > 0])] = True
    pex = fhead[isa[np.arange(n)]]
    for name, (st, ln, q, exb) in (('lex', (lst, lln, lq, ex)), ('phi', (pst, pln, pq, pex))):
        f, sst, sln, sf, ssrc, fwd = schedule(st, ln, q, exb, n)
        cpy = sf > 0
        d = np.where(fwd, 1 << 30, sst - ssrc)  # forward sources -> L3 class
        h, exc = hist_lc_dc(sln[cpy], d[cpy])
        fmax = int(f.max())
        out[name] = dict(phrases=int(len(st)), explicit=int(exb.sum()), sub_phrases=int(cpy.sum()),
                         sub_fwd=int((cpy & fwd).sum()), sweeps=fmax,
                         bytes_by_sweep=np.bincount(f, minlength=fmax + 1).tolist()[:12],
                         subs_by_sweep=np.bincount(sf, minlength=fmax + 1).tolist()[:12],
                         hist=h, long_excess=exc)
    out['secs'] = round(time.time() - t0, 2)
    return out


if __name__ == '__main__':
    with open(os.path.join(HERE, 'out', os.environ.get('OUTFILE', 'bms_sched') + '.jsonl'), 'a') as fo:
        for a in sys.argv[1:]:
            o = run(int(a))
            fo.write(json.dumps(o) + '\n')
            fo.flush()
            print(o['id'], {k: (o[k]['sub_phrases'], o[k]['sub_fwd'], o[k]['sweeps'], o[k]['bytes_by_sweep'][:6]) for k in ('lex', 'phi')},
                  o['secs'], flush=True)
