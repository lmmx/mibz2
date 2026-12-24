"""R1 RANKING-1 recount (build-free, numpy). Independent recounts of the decisive counts of the top
candidates on fresh blocks.

(1) orbit-ruling-sets lazy claims: U = sum over strands of (lambda - L)+ (price.py), plus what price.py did
    NOT count: the long-visit share of the lazily skipped visits (price.py assumed 10% of U), their byte
    share, and the share of U at steps where the skipped row or its carrier sits in a twin group of width
    >= 3 (claim-semantics exposure). Uses ors.prep (read-only import, -B so no bytecode is written).
(2) literal-streaks skip-wiring K=2 (sequential realisation's dead set at W0): my own walk on the tour.
    skippable y: literal (word length 1), maximal L-run width in [W0,16], y != p (lane anchors ignored:
    96 per block, conservative for dead count by at most ~96). J at visit j iff x_j literal and x_{j+1}
    skippable. Walk from visit 0: if J: absorb j+1. Compared with the candidate's per-block jsonl.
sa/T/lcp are analysis oracles only (twin word equality via lcp, as the candidate).
"""
import json, sys, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import blocks as B
import ors

LS = "/home/user/mibz2/research/inversion-discovery/rounds/R1/literal-streaks/skipwire4_K2_W2_all.jsonl"
cand = {json.loads(l)["id"]: json.loads(l) for l in open(LS) if l.startswith("{")}


def lazy_counts(P, Ls=(4, 8, 16)):
    psiR, twin, ell = P["psiR"], P["twin"], P["ell"]
    m = P["m"]
    twin_left = np.zeros(m, bool)          # row is the right member of a twin pair (x-1, x)
    twin_left[1:] = twin[:-1]
    a0 = np.flatnonzero(P["start"])
    ns = len(a0)
    lam = np.zeros(ns, np.int64)
    rid = np.concatenate(([0], np.cumsum(~twin[:-1])))   # twin groups in R-order (as ors.selection)
    gw = np.bincount(rid)[rid]
    MIS = json.load(open("/home/user/mibz2/research/inversion-discovery/rounds/R1/ranking-1/mis.json"))
    ratio = np.ones(max(int(gw.max()), 17) + 1)
    for g, v in MIS.items():
        ratio[int(g)] = v["ratio_vs_strandsum"] if int(g) > 1 else 1.0
    ratio[17:] = MIS["16"]["ratio_vs_strandsum"]
    # per-strand per-step records are too big; accumulate per L on the fly: we need, for each strand,
    # the visits at steps k >= L. Do two passes: first lambda, then accumulate with known lambda.
    idx = np.arange(ns); cur = a0.copy(); k = 0
    while len(idx):
        lam[idx] += 1
        nxt = psiR[cur]; ok = twin[nxt]; idx = idx[ok]; cur = nxt[ok]; k += 1
    out = {}
    for L in Ls:
        U = 0; ulong = 0; ulit = 0; ubytes = 0; unest = 0; umis = 0.0; umis_long = 0.0
        sel = np.flatnonzero(lam > L)
        idx = sel.copy(); cur = a0[sel].copy(); k = 0
        while len(idx):
            if k >= L:
                x = cur + 1                       # skipped right member at step k
                U += len(x)
                e = ell[x]
                ulong += int((e > 16).sum()); ulit += int((e == 1).sum()); ubytes += int(e.sum())
                nest = twin[np.minimum(x, m - 1)] & (x < m - 1)   # (x, x+1) also twin: x carries a further path
                nest |= twin_left[cur]                              # carrier cur is itself a right member
                unest += int(nest.sum())
                wts = ratio[gw[x]]
                umis += float(wts.sum()); umis_long += float(wts[e > 16].sum())
            nxt = psiR[cur]; ok = twin[nxt] & (lam[idx] > k + 1)
            idx = idx[ok]; cur = nxt[ok]; k += 1
        out[str(L)] = dict(claims=int(len(sel)), U=U, U_long=ulong, U_lit=ulit, U_bytes=ubytes, U_nested=unest,
                          U_mis=round(umis, 1), U_mis_long=round(umis_long, 1))
    return out, int(ns), int(lam.sum())


def skipwire(b, W0=2):
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    st, ln, by = b.runs()
    width = np.repeat(ln, ln)              # maximal-run width per row
    lit = lens == 1
    skip = lit & (width[rows] >= W0) & (width[rows] <= 16) & (rows != b.p)
    J = np.zeros(m, bool)
    J[:-1] = lit[:-1] & skip[1:]
    # walk: j=0; if J[j]: dead, j+=2 else j+=1  (vectorised over runs of consecutive J)
    dead = 0
    j = 0
    Jl = J.tolist()
    while j < m:
        if Jl[j]:
            dead += 1; j += 2
        else:
            j += 1
    return dict(m=m, dead=dead, j_rows=int(J.sum()), lit=int(lit.sum()))


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    for i in ids:
        T0 = time.time()
        b = B.load(i)
        P = ors.prep(b)
        lz, ns, lam_sum = lazy_counts(P)
        sw = skipwire(b, 2)
        c = cand.get(i, {})
        rec = dict(id=i, n=b.n, m=P["m"], long_visits=int((P["ell"] > 16).sum()), strands=ns, lam_sum=lam_sum,
                   twins=int(P["twin"].sum()), lazy=lz, skipwire=sw,
                   cand_dead=c.get("dead"), cand_jrows=c.get("j_rows"), secs=round(time.time() - T0, 1))
        print(json.dumps(rec), flush=True)
