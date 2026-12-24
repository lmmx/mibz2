#!/usr/bin/env python3
"""cps_lz77_visits.py: the LZ77 copy oracle in Open's visit space, and how much of it a decoder can follow
(b-seed-sys-copy-phrase-spell, climb C/b).

Per captured block (16: 8 x1 Open, 8 distinct-dev) this builds the cyclic suffix array from the capture
(SA[r] = (pos[r] + 1) % n, since text[k] = L[walk[k]] puts row walk[k] at rotation k + 1), its cyclic LCP
(Kasai), and the PSV/NSV earlier-source match length at every text position (the greedy LZ77 longest
earlier match; Goto-Bannai style, as synth-operation-holes/links/copy_parse_bound.py). Then it parses at
visit granularity: at visit i (output offset off[i]) with longest earlier match l, the copy covers visits
i .. j-1 whose words lie inside [off[i], off[i] + l), and the walk resumes at visit j. A visit that no
match covers is spelled and stepped normally.

For every copy it classifies the resume:
  - followable: the LZ77 source starts at a visit boundary off[i'], the next j - i source visits have the
    same word lengths, and the retained-rank displacement is the same at the start and at the resume,
    rr(S[j]) - rr(S[i' + j - i]) == rr(S[i]) - rr(S[i']), with |delta| <= 16 (a bundle neighbour strand:
    the resume is the source's resume + delta, the only resume a decoder gets without ISA);
  - otherwise: the resume needs ISA at the phrase end (the chase's own output).
It also reports the byte-level greedy LZ77 phrase count z (for comparison with the record's 42.5 B a phrase).

Usage (from /home/user/mibz2): python3 research/explorations/paid-inversion-climb/synth/C/scripts/cps_lz77_visits.py
"""
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[3] / "captures"))
from load import blocks, load  # noqa: E402


def cyclic_lcp(t, sa, isa):
    n = len(t)
    lcp = [0] * n  # lcp[r] = lcp(rotation sa[r], rotation sa[r+1]), cyclic, capped at n
    h = 0
    tt = t + t
    for i in range(n):
        r = isa[i]
        if r == n - 1:
            h = 0
            continue
        j = sa[r + 1]
        while h < n and tt[i + h] == tt[j + h]:
            h += 1
        lcp[r] = h
        if h:
            h -= 1
    return lcp


def earlier_match(sa, lcp, n):
    """best[p] = longest match of rotation p with an earlier rotation q < p (PSV/NSV in SA order)."""
    best = [0] * n
    src = [-1] * n
    st = []  # (pos, run-min lcp to the next entry)
    for k in range(n):
        p = sa[k]
        run = lcp[k - 1] if k else 0
        while st and st[-1][0] > p:
            run = min(run, st.pop()[1])
        if st and run > best[p]:
            best[p], src[p] = run, st[-1][0]
        st.append((p, run))
    st = []
    for k in range(n - 1, -1, -1):
        p = sa[k]
        run = lcp[k] if k < n - 1 else 0
        while st and st[-1][0] > p:
            run = min(run, st.pop()[1])
        if st and run > best[p]:
            best[p], src[p] = run, st[-1][0]
        st.append((p, run))
    for p in range(n):
        if best[p] > n - p:
            best[p] = n - p
    return best, src


def main():
    pooled = {t: defaultdict(int) for t in ("x1", "dev")}
    for b in blocks():
        B = load(b)
        n = int(B.n)
        t = bytes(np.asarray(B.text))
        pos = np.asarray(B.pos).astype(np.int64)
        sa = ((pos + 1) % n).astype(np.int64)
        isa = np.empty(n, np.int64)
        isa[sa] = np.arange(n)
        sa_l, isa_l = sa.tolist(), isa.tolist()
        lcp = cyclic_lcp(t, sa_l, isa_l)
        best, src = earlier_match(sa_l, lcp, n)
        # byte-level greedy LZ77 phrase count
        z, i = 0, 0
        while i < n:
            i += max(1, best[i])
            z += 1
        # visit space
        thin = np.asarray(B.thin)
        rr_row = (np.cumsum(thin) - 1).tolist()
        S = np.asarray(B.S).tolist()
        off = np.asarray(B.off).tolist()
        wlen = np.asarray(B.wlen).tolist()
        m = len(S)
        vis_at = {o: k for k, o in enumerate(off)}  # visit index by output offset
        copies = skipped = follow_copies = follow_skipped = covered = pre_copies = pre_skipped = 0
        i = 0
        # the first visit's offset may be > 0 (the wrap word); parse visits in output order
        while i < m:
            o = off[i]
            l = best[o]
            j = i
            while j < m and off[j] + wlen[j] <= o + l:
                j += 1
            # visits i .. j-1 are fully inside [o, o + l); resume at visit j
            if j - i >= 1:
                copies += 1
                skipped += j - i
                covered += j - i
                s = src[o]
                ip = vis_at.get(s)
                # strict: the whole LZ77 copy is followable (constant displacement at start and resume)
                ok = False
                # prefix: the longest prefix i .. jp-1 of the copy whose resume jp keeps the start
                # displacement at every visit (a bundle copy truncated before the divergence)
                jp = i
                if ip is not None:
                    d0 = rr_row[S[i]] - rr_row[S[ip]]
                    if 0 < abs(d0) <= 16:
                        q = 0
                        while i + q < j and ip + q + 1 < m and wlen[ip + q] == wlen[i + q] \
                                and rr_row[S[i + q + 1]] - rr_row[S[ip + q + 1]] == d0:
                            q += 1
                        jp = i + q
                        ok = jp == j
                if ok:
                    follow_copies += 1
                    follow_skipped += j - i
                if jp - i >= 1:
                    pre_copies += 1
                    pre_skipped += jp - i
                i = j
            else:
                i += 1
        P = pooled[b[0]]
        for k, v in (("n", n), ("m", m), ("z", z), ("copies", copies), ("skipped", skipped),
                     ("follow_copies", follow_copies), ("follow_skipped", follow_skipped),
                     ("pre_copies", pre_copies), ("pre_skipped", pre_skipped)):
            P[k] += v
        print(f"{b[0]}-b{b[1]}: n {n} z {z} ({n / z:.2f} B/phrase) m {m} | visit-LZ77 copies {copies} "
              f"skip {skipped / m:.4f} of m | followable copies {follow_copies} skip {follow_skipped / m:.4f} of m"
              f" | followable prefixes {pre_copies} skip {pre_skipped / m:.4f} of m",
              flush=True)
    for tag, P in pooled.items():
        print(f"POOLED {tag}: n {P['n']} z {P['z']} ({P['n'] / P['z']:.2f} B/phrase, {P['z'] / P['m']:.4f} m) "
              f"m {P['m']} | visit-LZ77 copies {P['copies']} ({P['copies'] / P['m']:.4f} m) skipped visits "
              f"{P['skipped']} ({P['skipped'] / P['m']:.4f} of m) | followable copies {P['follow_copies']} "
              f"skipped {P['follow_skipped']} ({P['follow_skipped'] / P['m']:.4f} of m; "
              f"{P['follow_skipped'] / max(1, P['skipped']):.4f} of the oracle's) | followable prefixes "
              f"{P['pre_copies']} skipped {P['pre_skipped']} ({P['pre_skipped'] / P['m']:.4f} of m; "
              f"{P['pre_skipped'] / max(1, P['skipped']):.4f} of the oracle's)")


if __name__ == "__main__":
    main()
