"""Independent structural-reduction census for separator-parse inverse BWT (SPI).

Reads ONLY TRAIN (x1 ord < 117) and DEV (distinct ord % 50 == 0) captures unless
--allow-held is explicitly passed after freezing a forecast.

Measures:
  1. Exact interval-partition identities & optimal mixed (P_L U P_F) interval cover.
  2. Minimal acyclic DAFSA (Myhill-Nerode states & edges), compact Patricia tries,
     shared-prefix / shared-suffix / interior-unique bytes, and LZ77 dict tokens.
  3. Run-graph algebraic anatomy: degree-1 chain lengths, contracted graph size,
     and distinct-word multiplicity per L-run.
  4. Domain-vs-image piece-split decomposition (confirming domain contiguity law).
  5. Safe fallback triggers and adversarial/synthetic inputs.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys
import time
from collections import Counter, defaultdict

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")  # reconcile copy: only this path patched
import blocks as B  # noqa: E402


def optimal_mixed_cover(n: int, st_L: np.ndarray, ln_L: np.ndarray,
                        st_F: np.ndarray, ln_F: np.ndarray) -> tuple[int, int, int]:
    """Exact minimum interval cover of [0, n) using intervals contained in P_L or P_F.

    Returns (total_intervals, chosen_from_L, chosen_from_F).
    Every step greedily extends from pos to max(end_L(pos), end_F(pos)).
    """
    end_L = st_L + ln_L
    end_F = st_F + ln_F
    iL = 0
    iF = 0
    nL = len(st_L)
    nF = len(st_F)
    pos = 0
    cnt = 0
    cL = 0
    cF = 0
    while pos < n:
        while iL < nL and end_L[iL] <= pos:
            iL += 1
        while iF < nF and end_F[iF] <= pos:
            iF += 1
        eL = int(end_L[iL]) if iL < nL else pos
        eF = int(end_F[iF]) if iF < nF else pos
        if eL >= eF:
            nxt = eL
            cL += 1
        else:
            nxt = eF
            cF += 1
        assert nxt > pos
        pos = nxt
        cnt += 1
    return cnt, cL, cF


def count_shared_boundaries(n: int, ln_L: np.ndarray, ln_F: np.ndarray) -> int:
    """Count interior boundaries strictly inside (0, n) shared by P_L and P_F."""
    bL = np.cumsum(ln_L)[:-1]
    bF = np.cumsum(ln_F)[:-1]
    return int(np.intersect1d(bL, bF, assume_unique=True).size)


def trie_and_dafsa_stats(words: list[bytes]) -> dict[str, int]:
    """Exact prefix/suffix trie, Patricia-compacted trie, unique interior bytes,
    minimal acyclic DAFSA (Myhill-Nerode), and greedy LZ77 token count."""
    uniq = sorted(set(words))
    D = len(uniq)
    lam = sum(len(w) for w in uniq)
    if D == 0:
        return {}

    # 1. Exact uncompacted prefix trie & LCP array (in sorted order!)
    pref_shared = 0
    lcp_pref = [0] * D
    for i in range(1, D):
        a, b = uniq[i - 1], uniq[i]
        m = min(len(a), len(b))
        k = 0
        while k < m and a[k] == b[k]:
            k += 1
        lcp_pref[i] = k
        pref_shared += k
    pref_nodes = lam - pref_shared  # non-root nodes (= prefix trie edges)

    # 2. Exact uncompacted suffix trie (sort reversed words)
    rev = sorted(w[::-1] for w in uniq)
    suf_shared = 0
    lcp_suf = [0] * D
    for i in range(1, D):
        a, b = rev[i - 1], rev[i]
        m = min(len(a), len(b))
        k = 0
        while k < m and a[k] == b[k]:
            k += 1
        lcp_suf[i] = k
        suf_shared += k
    suf_nodes = lam - suf_shared

    # 3. For each word, longest shared prefix and longest shared suffix with ANY other word
    #    (strict lower bound on bytes that CANNOT be covered by either a shared prefix or shared suffix!)
    pref_max = [0] * D
    for i in range(D):
        if i > 0:
            pref_max[i] = max(pref_max[i], lcp_pref[i])
        if i + 1 < D:
            pref_max[i] = max(pref_max[i], lcp_pref[i + 1])
    rev_map = {w: i for i, w in enumerate(uniq)}
    suf_max = [0] * D
    for i in range(D):
        wi = rev[i][::-1]
        sm = 0
        if i > 0:
            sm = max(sm, lcp_suf[i])
        if i + 1 < D:
            sm = max(sm, lcp_suf[i + 1])
        suf_max[rev_map[wi]] = sm

    unique_interior_bytes = 0
    for i, w in enumerate(uniq):
        L = len(w)
        p = pref_max[i]
        s = suf_max[i]
        if p + s < L:
            unique_interior_bytes += L - p - s

    # 4. Exact minimal acyclic DAFSA (Daciuk-Mihov-Watson incremental minimization on sorted words!)
    #    Since uniq is already lexicographically sorted, register states bottom-up on LCP drop.
    #    State = dict[byte -> state_id], final flag; interned by tuple(final, sorted(items)).
    registry: dict[tuple, int] = {}
    # Each active frame on the stack: [list_of_(byte, child_id), is_final]
    stack: list[list] = [[[], False]]  # root at index 0
    next_id = 1
    dafsa_edges = 0
    prev_word = b""

    def intern(frame: list) -> int:
        nonlocal next_id, dafsa_edges
        children, is_fin = frame
        children.sort()
        key = (is_fin, tuple(children))
        sid = registry.get(key)
        if sid is None:
            sid = next_id
            next_id += 1
            registry[key] = sid
            dafsa_edges += len(children)
        return sid

    for w in uniq:
        m = min(len(prev_word), len(w))
        cp = 0
        while cp < m and prev_word[cp] == w[cp]:
            cp += 1
        # Collapse suffix above cp
        while len(stack) - 1 > cp:
            frame = stack.pop()
            sid = intern(frame)
            stack[-1][0][-1] = (stack[-1][0][-1][0], sid)
        # Append new suffix of w
        for b in w[cp:]:
            stack[-1][0].append((b, -1))
            stack.append([[], False])
        stack[-1][1] = True
        prev_word = w

    while len(stack) > 1:
        frame = stack.pop()
        sid = intern(frame)
        stack[-1][0][-1] = (stack[-1][0][-1][0], sid)
    intern(stack.pop())
    dafsa_states = len(registry)

    # 5. Fast Patricia (compacted) prefix trie node count (bounded by 2*D - 1)
    #    Exact count = D leaves + distinct LCP heights > 0 created at adjacent splits
    pat_stack = [0]
    pat_internal = 0
    for i in range(1, D):
        h = lcp_pref[i]
        while pat_stack and pat_stack[-1] > h:
            pat_stack.pop()
        if not pat_stack or pat_stack[-1] < h:
            pat_stack.append(h)
            pat_internal += 1
    pat_nodes = D + pat_internal

    # 6. Fast hash-based greedy LZ77 over concatenated sorted dictionary (8-byte / 4-byte match)
    blob = b"".join(uniq)
    blen = len(blob)
    lz_tokens = 0
    pos = 0
    ht: dict[bytes, int] = {}
    while pos < blen:
        best_len = 0
        if pos + 4 <= blen:
            key4 = blob[pos:pos + 4]
            cand = ht.get(key4, -1)
            if cand >= 0:
                ml = 4
                limit = min(258, blen - pos)
                while ml < limit and blob[cand + ml] == blob[pos + ml]:
                    ml += 1
                best_len = ml
            ht[key4] = pos
        if best_len >= 4:
            # record intermediate keys cheaply? Skip for speed; this is an upper bound on LZ tokens
            pos += best_len
        else:
            pos += 1
        lz_tokens += 1

    return {
        "D": D,
        "Lambda": lam,
        "pref_nodes": pref_nodes,
        "suf_nodes": suf_nodes,
        "pref_shared": pref_shared,
        "suf_shared": suf_shared,
        "unique_interior": unique_interior_bytes,
        "dafsa_states": dafsa_states,
        "dafsa_edges": dafsa_edges,
        "pat_nodes": pat_nodes,
        "lz_tokens_ub": lz_tokens,
    }


def analyze_run_graph(n: int, p: int, st: np.ndarray, ln: np.ndarray, by: np.ndarray,
                      seps: list[int], lf: np.ndarray, psi: np.ndarray) -> dict[str, float]:
    """Exact single-run chain anatomy and contracted run-graph stats (both LF and Psi)."""
    nr = len(st)
    end = st + ln
    rid = np.repeat(np.arange(nr, dtype=np.int32), ln)

    # Psi pieces: F-sorted runs (stable sort by byte)
    order = np.argsort(by, kind="stable")
    q_ln = ln[order]
    q_st = np.concatenate(([0], np.cumsum(q_ln)[:-1]))
    q_dst = st[order]  # Psi(q_st[j]) = q_dst[j]
    q_by = by[order]

    # Single-run LF target
    lf_a = lf[st]
    lf_e = lf[end - 1]
    lf_r_a = rid[lf_a]
    lf_r_e = rid[lf_e]
    lf_single = (lf_r_a == lf_r_e) & ((lf_e - lf_a) == (ln - 1))

    # Single-run Psi target (maps F-piece j wholly into one L-run)
    # Using exact Psi array: psi[q_st[j]]..psi[q_st[j]+q_ln[j]-1] all in one L-run?
    # Note: psi[q_st[j]..q_st[j]+q_ln[j]-1] = q_dst[j]..q_dst[j]+q_ln[j]-1 (contiguous!)
    # Wait: that's the L-run itself! The Psi IMAGE of L-run j is psi[st[j]..end[j]-1]!
    psi_a = psi[st]
    psi_e = psi[end - 1]
    # Check if L-run j lies completely inside ONE F-bucket (Psi-piece)!
    f_rid = np.repeat(np.arange(nr, dtype=np.int32), q_ln)
    psi_p_a = f_rid[st]
    psi_p_e = f_rid[end - 1]
    psi_single = (psi_p_a == psi_p_e)

    # Exact mixed interval cover (P_L U P_F) & shared interior boundaries
    cov_tot, cov_L, cov_F = optimal_mixed_cover(n, st, ln, q_st, q_ln)
    shared_LF = count_shared_boundaries(n, ln, q_ln)
    ref_card = nr + nr - 1 - shared_LF

    # Build functional successor graph on L-runs for Psi-single runs (ignoring sep runs & p)
    issep = np.zeros(256, bool)
    issep[seps] = True
    sep_run = issep[by]
    pr = int(rid[p])

    # For each L-run j that is psi_single AND not sep AND not pr, its unique Psi target L-run is rid[psi[st[j]]]
    psi_next = np.full(nr, -1, np.int32)
    indeg = np.zeros(nr, np.int32)
    for j in range(nr):
        if psi_single[j] and not sep_run[j] and j != pr:
            nxt = int(rid[psi[st[j]]])
            psi_next[j] = nxt
            indeg[nxt] += 1

    # Maximal degree-1 chain lengths (nodes with out_deg==1 and in_deg==1)
    is_pass = (psi_next >= 0) & (indeg == 1)
    visited = np.zeros(nr, bool)
    chain_lens = []
    # Start chains at non-pass nodes pointing into pass nodes
    for j in range(nr):
        if psi_next[j] >= 0 and not is_pass[j]:
            cur = int(psi_next[j])
            cl = 0
            while cur >= 0 and is_pass[cur] and not visited[cur]:
                visited[cur] = True
                cl += 1
                cur = int(psi_next[cur])
            if cl > 0:
                chain_lens.append(cl)
    # Any remaining pure cycles of pass nodes (rare/adversarial)
    for j in range(nr):
        if is_pass[j] and not visited[j]:
            cur = j
            cl = 0
            while cur >= 0 and is_pass[cur] and not visited[cur]:
                visited[cur] = True
                cl += 1
                cur = int(psi_next[cur])
            if cl > 0:
                chain_lens.append(cl)

    contracted_nodes = int((~is_pass).sum())
    cl_arr = np.array(chain_lens, dtype=np.int64) if chain_lens else np.zeros(1, np.int64)

    return {
        "r": nr,
        "sep_runs": int(sep_run.sum()),
        "lf_single": int(lf_single.sum()),
        "psi_single": int(psi_single.sum()),
        "mixed_cover": cov_tot,
        "mixed_cover_L": cov_L,
        "mixed_cover_F": cov_F,
        "shared_LF": shared_LF,
        "ref_LF": ref_card,
        "contracted_nodes": contracted_nodes,
        "pass_nodes": int(is_pass.sum()),
        "num_chains": len(chain_lens),
        "chain_p50": float(np.median(cl_arr)),
        "chain_p90": float(np.percentile(cl_arr, 90)),
        "chain_max": int(cl_arr.max()),
        "chain_gt16": int((cl_arr > 16).sum()),
    }


def analyze_block_class(b: B.Block, seps: list[int], lf: np.ndarray, psi: np.ndarray,
                        rid: np.ndarray, st: np.ndarray, ln: np.ndarray, by: np.ndarray) -> dict:
    """Exact SPI word/piece/gap/DAFSA/run-multiplicity analysis for one block & separator class."""
    n, p, L, T = b.n, b.p, b.L, b.T
    issep = np.zeros(256, bool)
    issep[seps] = True
    X = issep[L]
    X[p] = True
    xrows = np.flatnonzero(X)
    V = len(xrows)

    # Map each X-row to tour time via oracle sa (analysis only!)
    times = b.sa[xrows]
    order = np.argsort(times, kind="stable")
    tour_rows = xrows[order]
    tour_t = times[order]
    wlen = np.diff(np.append(tour_t, n))
    # Words in tour order (note: word ending at tour_rows[k] spans T[tour_t[k-1]+1 .. tour_t[k]+1])
    # Match exact Lean convention: starting at x = tour_rows[k], emit bytes up to next X-row tour_rows[k+1]
    # Note: T[t] = F[x_t] = L[psi[x_t]], so bytes emitted from x_k to x_{k+1} are T[t_k .. t_{k+1}-1]
    # (for the last word wrapping around 0, emit T[t_{V-1}..n] + T[0..t_0]).
    T_bytes = T.tobytes()
    words_by_xrank = [b""] * V
    next_xrank = np.empty(V, np.int64)
    xrank_of_row = np.full(n, -1, np.int64)
    xrank_of_row[xrows] = np.arange(V, dtype=np.int64)

    # Shift tour to start right after each X-row
    tour_xr = xrank_of_row[tour_rows]
    for k in range(V):
        src_xr = int(tour_xr[k])
        dst_xr = int(tour_xr[(k + 1) % V])
        t0 = int(tour_t[k])
        wl = int(wlen[k])
        if t0 + wl <= n:
            w = T_bytes[t0:t0 + wl]
        else:
            w = T_bytes[t0:n] + T_bytes[0:(t0 + wl - n)]
        assert len(w) == wl and w[-1] == int(L[tour_rows[(k + 1) % V]])
        words_by_xrank[dst_xr] = w  # word carried by dst_xr (ending at L[dst_row])
        next_xrank[src_xr] = dst_xr

    # Verify domain contiguity vs image gaps (Lean CE3/CE4 empirical check on real blocks!)
    word_id: dict[bytes, int] = {}
    wids = np.empty(V, np.int64)
    for rx in range(V):
        w = words_by_xrank[rx]
        wid = word_id.get(w)
        if wid is None:
            wid = len(word_id)
            word_id[w] = wid
        wids[rx] = wid

    # Domain order = rows x with forward return word = words_by_xrank[next_xrank[rx]]
    fwd_wid = wids[next_xrank]
    # Count maximal pieces of Psi_X
    piece_breaks = np.zeros(V, bool)
    piece_breaks[0] = True
    piece_breaks[1:] = (next_xrank[1:] != next_xrank[:-1] + 1) | (fwd_wid[1:] != fwd_wid[:-1])
    pieces = int(piece_breaks.sum())
    img_breaks = int((next_xrank[1:] != next_xrank[:-1] + 1).sum())
    word_breaks = int((fwd_wid[1:] != fwd_wid[:-1]).sum())
    both_breaks = int(((next_xrank[1:] != next_xrank[:-1] + 1) & (fwd_wid[1:] != fwd_wid[:-1])).sum())

    # Check domain gaps: how many distinct forward word IDs appear in >1 contiguous domain run?
    seen_wid: set[int] = set()
    dom_gap_words = 0
    prev_w = -1
    for rx in range(V):
        cw = int(fwd_wid[rx])
        if cw != prev_w:
            if cw in seen_wid:
                dom_gap_words += 1
            seen_wid.add(cw)
            prev_w = cw

    # DAFSA / trie / LZ77 stats on distinct words
    ds = trie_and_dafsa_stats(list(word_id.keys()))

    # Word-length stats
    wl_arr = np.array([len(w) for w in word_id.keys()], dtype=np.int64)
    res = {
        "V": V,
        "pieces": pieces,
        "img_breaks": img_breaks,
        "word_breaks": word_breaks,
        "both_breaks": both_breaks,
        "dom_gap_words": dom_gap_words,
        "p_extra": int(not issep[L[p]]),
        "max_word_len": int(wl_arr.max()),
        "mean_word_len": round(float(ds["Lambda"]) / max(1, ds["D"]), 2),
    }
    res.update(ds)
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sset", choices=["x1", "distinct"])
    ap.add_argument("ids", nargs="+", type=int)
    ap.add_argument("--classes", default=",:;,:;,[", help="unused placeholder; override with --spec")
    ap.add_argument("--spec", default="comma:2c,colon:3a,cc:2c3a,cbrk:2c5b")
    ap.add_argument("--allow-held", action="store_true")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    # Guard split discipline
    if not args.allow_held:
        for i in args.ids:
            if args.sset == "x1":
                assert i < 117, f"refusing HELD x1 block {i} without --allow-held"
            else:
                assert i % 50 == 0, f"refusing HELD distinct block {i} without --allow-held"

    classes = []
    for item in args.spec.split(","):
        name, hx = item.split(":")
        seps = [int(hx[j:j+2], 16) for j in range(0, len(hx), 2)]
        classes.append((name, seps))

    out_path = pathlib.Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    with out_path.open("w") as f:
        for idx, bid in enumerate(args.ids):
            b = B.load(bid, args.sset)
            st, ln, by = b.runs()
            st = np.asarray(st, np.int64)
            ln = np.asarray(ln, np.int64)
            by = np.asarray(by, np.uint8)
            lf = np.asarray(b.lf(), np.int64)
            psi = np.asarray(b.psi(), np.int64)
            rid = np.repeat(np.arange(len(st), dtype=np.int32), ln)
            keep_open = b.open_retained(16)
            m_open = int(keep_open.sum())

            rec = {"sset": args.sset, "ord": bid, "n": b.n, "r": len(st), "m_open": m_open}
            # Run-graph anatomy using primary class (first class)
            rg = analyze_run_graph(b.n, b.p, st, ln, by, classes[0][1], lf, psi)
            rec["run_graph"] = rg
            rec["classes"] = {}
            for cname, seps in classes:
                rec["classes"][cname] = analyze_block_class(b, seps, lf, psi, rid, st, ln, by)
            f.write(json.dumps(rec) + "\n")
            if (idx + 1) % 20 == 0 or idx + 1 == len(args.ids):
                print(f"[{args.sset}] {idx+1}/{len(args.ids)} ({time.time()-t0:.1f}s)", flush=True)


if __name__ == "__main__":
    main()
