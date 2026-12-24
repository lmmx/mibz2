#!/usr/bin/env python3
"""ident_pairs.py (cell identifiers, INV1): what contraction of the identifier streaks can remove, on the captures.

Tour convention (captures/load.py): visit i is thin row S[i]; it emits text[off[i]] = L[S[i]] and its word has
wlen[i] bytes; for a literal visit (wlen 1) the row's F byte is text[off[i]+1], the next visit's first byte.

Measures, per block and pooled (x1 / dev):
 1. Identifier visits (ident_census definition) and streaks; perfect pairing floor(s/2) per streak.
 2. Local bigram rule (the only rule a front or Pass 1 can evaluate at row v without a gather): v is deleted
    iff (L[v], F[v]) in A x B with A, B disjoint byte sets (no two consecutive visits can both be deleted).
    A, B are fitted greedily on the x1 captures to maximise deletable identifier visits, then applied to dev.
    Exactness needs both side conditions, which are NOT local to v: the predecessor u = LF(v) must be a
    literal thin visit (wlen[i-1] == 1, i.e. not entered through a strip), and v must be literal (wlen[i] == 1).
    We count the rule's hits, the hits that satisfy both conditions (valid deletions) and the failures, split
    into LF-side (u enters through a strip: streak entries) and psi-side (v non-literal: streak exits).
 3. Deep contraction into chunks of <= K bytes inside each identifier streak: removed visits s - ceil(s/K) and
    new dictionary words ceil(s/K) - (shared words); distinct chunk words per block.

Usage: python3 ident_pairs.py [--json out.json]
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402


def streaks(wlen):
    lit = wlen == 1
    d = np.diff(np.concatenate([[0], lit.astype(np.int8), [0]]))
    st = np.flatnonzero(d == 1)
    en = np.flatnonzero(d == -1)
    return st, en


def prep(b):
    B = load(b)
    wlen = np.asarray(B.wlen).astype(np.int64)
    off = np.asarray(B.off).astype(np.int64)
    text = np.asarray(B.text)
    n = len(text)
    m = len(wlen)
    st, en = streaks(wlen)
    sl = en - st
    ident = np.zeros(m, bool)
    sel = (sl >= 33) & (sl <= 64)
    for a, e in zip(st[sel].tolist(), en[sel].tolist()):
        ident[a:e] = True
    Lb = text[off]                       # byte emitted at visit i = L[S[i]]
    Fb = text[(off + 1) % n]             # F[S[i]] for a literal visit (next byte of the text)
    prev_lit = np.roll(wlen, 1) == 1     # visit i-1 literal (cyclic tour)
    self_lit = wlen == 1
    return dict(b=b, m=m, n=n, wlen=wlen, off=off, text=text, ident=ident, st=st[sel], en=en[sel], Lb=Lb, Fb=Fb,
                prev_lit=prev_lit, self_lit=self_lit)


def rule_counts(P, A, B):
    inA = np.zeros(256, bool); inA[list(A)] = True
    inB = np.zeros(256, bool); inB[list(B)] = True
    hit = inA[P["Lb"]] & inB[P["Fb"]]
    valid = hit & P["prev_lit"] & P["self_lit"]
    lf_fail = hit & ~P["prev_lit"]
    psi_fail = hit & P["prev_lit"] & ~P["self_lit"]
    idv = P["ident"]
    return dict(hits=int(hit.sum()), valid=int(valid.sum()), valid_ident=int((valid & idv).sum()),
                lf_fail=int(lf_fail.sum()), psi_fail=int(psi_fail.sum()),
                hits_ident=int((hit & idv).sum()), fail_ident=int(((lf_fail | psi_fail) & idv).sum()))


def fit_split(Ps, target="ident", iters=6):
    """Greedy coordinate ascent over byte assignments (0 none, 1 A, 2 B) maximising valid deletions."""
    # pooled bigram counts of valid-eligible visits
    W = np.zeros((256, 256), np.int64)
    for P in Ps:
        ok = P["prev_lit"] & P["self_lit"]
        if target == "ident":
            ok = ok & P["ident"]
        np.add.at(W, (P["Lb"][ok], P["Fb"][ok]), 1)
    rng = np.random.default_rng(7)
    best = None
    for trial in range(8):
        asg = rng.integers(0, 3, 256)
        for _ in range(iters):
            changed = False
            for c in range(256):
                scores = []
                for v in (0, 1, 2):
                    asg[c] = v
                    a = asg == 1; bb = asg == 2
                    scores.append(int(W[np.ix_(a, bb)].sum()))
                v = int(np.argmax(scores))
                if asg[c] != v:
                    changed = True
                asg[c] = v
            if not changed:
                break
        a = asg == 1; bb = asg == 2
        sc = int(W[np.ix_(a, bb)].sum())
        if best is None or sc > best[0]:
            best = (sc, set(np.flatnonzero(a).tolist()), set(np.flatnonzero(bb).tolist()))
    return best


def chunk_counts(P, K):
    removed = 0
    words = 0
    distinct = set()
    text, off = P["text"], P["off"]
    for a, e in zip(P["st"].tolist(), P["en"].tolist()):
        s = e - a
        c = -(-s // K)
        removed += s - c
        words += c
        o0 = int(off[a])
        seg = text[o0:o0 + s].tobytes() if o0 + s <= len(text) else None
        if seg is not None:
            for j in range(0, s, K):
                distinct.add(seg[j:j + K])
    return removed, words, len(distinct)


def main():
    Ps = [prep(b) for b in blocks()]
    x1 = [P for P in Ps if P["b"][0] == "x1"]
    dev = [P for P in Ps if P["b"][0] == "dev"]
    out = {}
    sc_id, A_id, B_id = fit_split(x1, "ident")
    sc_all, A_all, B_all = fit_split(x1, "all")
    out["split_ident"] = dict(A=sorted(A_id), B=sorted(B_id))
    out["split_all"] = dict(A=sorted(A_all), B=sorted(B_all))
    print("fitted split for identifier visits: A =", bytes(sorted(A_id)), " B =", bytes(sorted(B_id)))
    for tag, R in (("x1", x1), ("dev", dev)):
        m = sum(P["m"] for P in R)
        idv = sum(int(P["ident"].sum()) for P in R)
        pair = sum(sum((e - a) // 2 for a, e in zip(P["st"].tolist(), P["en"].tolist())) for P in R)
        nstreak = sum(len(P["st"]) for P in R)
        rc = {k: 0 for k in ("hits", "valid", "valid_ident", "lf_fail", "psi_fail", "hits_ident", "fail_ident")}
        rca = dict(rc)
        for P in R:
            for k, v in rule_counts(P, A_id, B_id).items():
                rc[k] += v
            for k, v in rule_counts(P, A_all, B_all).items():
                rca[k] += v
        print(f"{tag}: m {m}, identifier visits {idv} ({idv/m:.4f} m), streaks {nstreak}, "
              f"perfect pairing {pair} ({pair/idv:.4f} of identifier visits, {pair/m:.4f} m)")
        print(f"  identifier-fitted local rule: hits {rc['hits']} ({rc['hits']/m:.4f} m), valid {rc['valid']} "
              f"({rc['valid']/m:.4f} m; identifier {rc['valid_ident']} = {rc['valid_ident']/idv:.4f} of identifier visits), "
              f"LF-side failures {rc['lf_fail']}, psi-side failures {rc['psi_fail']} "
              f"(failures / hits {(rc['lf_fail']+rc['psi_fail'])/max(1,rc['hits']):.4f})")
        print(f"  global-fitted local rule: hits {rca['hits']} ({rca['hits']/m:.4f} m), valid {rca['valid']} "
              f"({rca['valid']/m:.4f} m; identifier {rca['valid_ident']/idv:.4f} of identifier visits), "
              f"failures / hits {(rca['lf_fail']+rca['psi_fail'])/max(1,rca['hits']):.4f}")
        out[tag] = dict(m=m, ident=idv, streaks=nstreak, pairing=pair, rule_ident=rc, rule_all=rca, chunks={})
        for K in (2, 4, 8, 16, 40):
            rem = wd = dst = 0
            for P in R:
                r, w, d = chunk_counts(P, K)
                rem += r; wd += w; dst += d
            out[tag]["chunks"][K] = dict(removed=rem, words=wd, distinct=dst)
            print(f"  chunks K={K:<2d}: removed {rem} ({rem/idv:.4f} of identifier visits), words {wd}, "
                  f"distinct words {dst} ({dst/wd:.4f} of words; {dst/len(R):.0f} a block)")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out) + "\n")


if __name__ == "__main__":
    main()
