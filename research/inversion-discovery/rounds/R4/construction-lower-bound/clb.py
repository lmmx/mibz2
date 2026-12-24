#!/usr/bin/env python3
"""R4 construction-lower-bound: exact census of the junction lower bound (ANALYSIS ONLY; build-free).

Per block (Open's retained set, LIMIT 16, p split out of its thick run):
  atoms      top pieces of E = components in row order (strips + R-blocks = Open's D-items);
             bottom pieces of E = F-pieces in F order (strip images + I-gaps = maximal J runs between
             strip images, NOT split at byte buckets, exactly Open's arena) ; variant 'R2' splits I-gaps
             at bucket boundaries (R2 cut-orbit-bands roots).
  d_k        number of distinct atom k-grams occurring in band words (k-cylinders, k >= 2), computed by
             iterating LF over all rows and counting maximal equal-k-gram runs; d_2 = E-overlay pieces.
  r2E        |{strip row boundaries} u {strip image F boundaries} u {n}| \\ {0} (rauzy-census floor
             formula); must equal d_2 (Open atoms).
  Open replay  right-end elimination (mirror of map/open-structure/verify.py = dsl.py) with each node's
             (first atom, last atom) tracked; every step creates the junction (last[x], first[y]);
             counts distinct junctions and duplicate creations; checked against block-costs.tsv.
  T_LF, T_psi  simulation-trie sizes: distinct band-word prefixes in the LF direction from J (tower
             floors) and in the psi direction from R (forward-simulation steps with prefix sharing).
  content    byte-level suffix/prefix sharing of band words (oracle T/sa used ONLY here).
Usage: clb.py ID ...
"""
import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
KMAX = 40


def cost_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def runs_equal_count(valid, key_eq):
    """number of maximal runs of consecutive valid positions with equal key (key_eq[y]: y-1 ~ y)"""
    return int(valid.sum()) - int((key_eq & valid[1:] & valid[:-1]).sum())


def trie_count(start, step_ok, nxt, atom, first_atom_a, first_atom_b):
    """distinct prefixes (length >= 2 atoms, then each extension) of paths from start positions.
    A path from y: atoms (first_atom_a[y], first_atom_b[y], atom[nxt[y]], atom[nxt^2 y], ...), continuing while
    step_ok[current] (current position is inside a strip piece). Positions in `start` are sorted; runs of
    consecutive integers with equal prefixes are one trie node. Returns list of node counts per prefix length."""
    pos = start
    cur = start.copy()
    # level 2: (a, b) prefix
    flag = np.zeros(len(pos), bool)
    flag[1:] = (pos[1:] == pos[:-1] + 1) & (first_atom_a[pos[1:]] == first_atom_a[pos[:-1]]) & \
               (first_atom_b[pos[1:]] == first_atom_b[pos[:-1]])
    counts = [len(pos) - int(flag.sum())]
    while True:
        ok = step_ok[cur]
        if not ok.any():
            break
        cur2 = nxt[cur]
        t = atom[cur2]
        fn = flag.copy()
        fn[1:] &= ok[:-1] & ok[1:] & (t[:-1] == t[1:])
        fn[0] = False
        keep = ok
        pos, cur, flag = pos[keep], cur2[keep], fn[keep]
        counts.append(len(pos) - int(flag.sum()))
    return counts


def open_replay(n, p, L, st, ln, by, top_atom_of_strip_row=None):
    """Open's arena + right-end elimination (verify.py mirror) with atom tracking. Returns counts."""
    LIMIT = 16
    pieces = []
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= LIMIT:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    thin = np.zeros(256, np.int64)
    for s, c, w, k in pieces:
        if k:
            thin[c] += w
    m = int(thin.sum())
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    kind = [0] + [1] * ns   # 1 strip, 2 D-gap, 3 I-gap
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); kind.append(2); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); kind.append(2); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); kind.append(3); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); kind.append(3); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    first = list(range(N))
    last = list(range(N))
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    cnt = dict(steps=0, bot_wins=0, top_wins=0, equal=0, self_close=0)
    junc_seen = {}
    dup = dict(eq=0, bw=0, tw=0)
    new = dict(eq=0, bw=0, tw=0)
    gapj = 0  # junctions with a gap atom
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        cnt["steps"] += 1
        left -= w
        if xx == yy:
            cnt["self_close"] += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        jn = (last[xx], first[yy])
        tag = "eq" if aw == bw else ("bw" if aw < bw else "tw")
        if jn in junc_seen:
            dup[tag] += 1
        else:
            junc_seen[jn] = 1
            new[tag] += 1
            if kind[jn[0]] != 1 or kind[jn[1]] != 1:
                gapj += 1
        nf, nl = first[xx], last[yy]
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); first[xx], last[xx] = nf, nl
            if aw == bw:
                cnt["equal"] += 1
                cut(yy, 0); pop_tail(yy, 1)
            else:
                cnt["bot_wins"] += 1
                width[yy] = bw - w
        else:
            cnt["top_wins"] += 1
            pop_tail(yy, 1); insert(xx, yy, 1); first[yy], last[yy] = nf, nl
            width[xx] = aw - w
    final_nodes = 0
    u = nxt[0][0]
    while u:
        final_nodes += 1; u = nxt[0][u]
    return dict(m=m, strips=ns, init_nodes=N - 1, final_nodes=final_nodes, **cnt,
                junctions_distinct=len(junc_seen), junctions_with_gap=gapj,
                dup_eq=dup["eq"], dup_bw=dup["bw"], dup_tw=dup["tw"],
                new_eq=new["eq"], new_bw=new["bw"], new_tw=new["tw"])


def analyse(i, kmax=KMAX, content=True):
    T0 = time.time()
    b = B.load(i)
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    r = len(st)
    R = b.open_retained()
    thick = ~R
    lf = b.lf()
    psi = b.psi()
    runidx = np.repeat(np.arange(r, dtype=np.int64), ln)
    cb = np.zeros(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    cstart = np.flatnonzero(cb).astype(np.int64)
    cend = np.append(cstart[1:], n)
    cR = R[cstart]
    ncomp = len(cstart)
    top = np.repeat(np.arange(ncomp, dtype=np.int64), cend - cstart)  # top atom per row
    isS = ~cR[top]                                                   # row inside a strip
    sidx = np.flatnonzero(~cR)
    s_s, s_w = cstart[sidx], cend[sidx] - cstart[sidx]
    s_f = lf[s_s]
    # bottom atoms per F-position: strip image -> that strip's component id; J -> I-gap id
    inJ = R[psi]                       # F-position y in J = LF(R)
    bot = top[psi].copy()              # for non-J y: the strip containing psi(y) (its image holds y)
    jhead = inJ.copy()
    jhead[1:] &= ~inJ[:-1]
    gid = np.cumsum(jhead) - 1
    bot_open = bot.copy()
    bot_open[inJ] = ncomp + gid[inJ]
    Fb = L[psi]
    jhead2 = jhead.copy()
    jhead2[1:] |= inJ[1:] & inJ[:-1] & (Fb[1:] != Fb[:-1])
    gid2 = np.cumsum(jhead2) - 1
    bot_r2 = bot.copy()
    bot_r2[inJ] = ncomp + gid2[inJ]
    n_igaps = int(jhead.sum())
    n_roots = int(jhead2.sum())
    # r2E formula
    pts = np.unique(np.concatenate([cstart[1:], [n], s_f, s_f + s_w]))
    r2E = int(len(pts[pts > 0]))
    out = dict(id=i, n=n, m=int(R.sum()), r=r, strips=len(sidx), rblocks=int(cR.sum()), igaps=n_igaps,
               roots_r2=n_roots, r2E_formula=r2E)
    # d_k for both atomizations
    for tag, botv in (("open", bot_open), ("r2", bot_r2)):
        eq = (botv[1:] == botv[:-1]) & (top[1:] == top[:-1])
        valid = np.ones(n, bool)
        d = [0, 0, n - int(eq.sum())]
        cur = np.arange(n, dtype=np.int64)
        for k in range(3, kmax + 1):
            valid &= isS[cur]
            cur = np.where(valid, lf[cur], cur)
            t = top[cur]
            eq &= valid[1:] & valid[:-1] & (t[1:] == t[:-1])
            d.append(int(valid.sum()) - int(eq.sum()))
        out[f"d_{tag}"] = d[2:]
        ratios = [d[k] / (k - 1) for k in range(2, kmax + 1)]
        out[f"delta_{tag}"] = round(max(ratios), 1)
        out[f"delta_argmax_{tag}"] = 2 + int(np.argmax(ratios))
    # simulation tries
    Jpos = np.flatnonzero(inJ).astype(np.int64)
    # tower floors = distinct (root, S_1..S_d) with d >= 1 where S_d is a strip (bands are the R-ending ones)
    # compute floors exactly: prefixes whose last atom is a strip
    pos = Jpos; cur = Jpos.copy()
    flag = np.zeros(len(pos), bool)
    flag[1:] = (pos[1:] == pos[:-1] + 1) & (bot_r2[pos[1:]] == bot_r2[pos[:-1]]) & (top[pos[1:]] == top[pos[:-1]])
    floors = 0
    bands_lf = 0
    lvl = 0
    lf_bandfloors = 0
    while len(pos):
        s_ok = isS[cur]
        runstart = ~flag
        floors += int((runstart & s_ok).sum())
        nb = int((runstart & ~s_ok).sum())
        bands_lf += nb
        lf_bandfloors += lvl * nb
        lvl += 1
        if not s_ok.any():
            break
        cur2 = lf[cur]
        t = top[cur2]
        fn = flag.copy()
        fn[1:] &= s_ok[:-1] & s_ok[1:] & (t[:-1] == t[1:])
        fn[0] = False
        pos, cur, flag = pos[s_ok], cur2[s_ok], fn[s_ok]
    out["T_LF_floors"] = floors
    out["T_LF_bands"] = bands_lf
    out["T_LF_levels"] = lvl
    out["LF_sum_bandfloors"] = lf_bandfloors
    # forward (psi) trie from R rows: atoms (top[x], bot[x], bot[psi x], ...), continue while bot is a strip image
    Rpos = np.flatnonzero(R).astype(np.int64)
    notJ = ~inJ
    pos = Rpos; cur = Rpos.copy()
    flag = np.zeros(len(pos), bool)
    flag[1:] = (pos[1:] == pos[:-1] + 1) & (top[pos[1:]] == top[pos[:-1]]) & (bot_r2[pos[1:]] == bot_r2[pos[:-1]])
    fsteps = 0
    fbands = 0
    p8steps = 0
    lvl = 0
    while len(pos):
        s_ok = notJ[cur]            # current atom is a strip image: the path continues into the strip
        runstart = ~flag
        fsteps += int((runstart & s_ok).sum())
        nb = int((runstart & ~s_ok).sum())
        fbands += nb
        p8steps += lvl * nb
        lvl += 1
        if not s_ok.any():
            break
        cur2 = psi[cur]
        t = bot_r2[cur2]
        fn = flag.copy()
        fn[1:] &= s_ok[:-1] & s_ok[1:] & (t[:-1] == t[1:])
        fn[0] = False
        pos, cur, flag = pos[s_ok], cur2[s_ok], fn[s_ok]
    out["T_psi_steps"] = fsteps       # distinct forward prefixes (C0,S1..Sj), j >= 1
    out["T_psi_bands"] = fbands       # distinct full atom words = bands (atom-path cylinders of R)
    out["P8_steps"] = p8steps         # sum over bands of strips crossed = P8 dependent steps (no sharing)
    # Open replay with atom tracking
    rep = open_replay(n, p, L, st, ln, by)
    out.update({f"open_{k}": v for k, v in rep.items()})
    cr = cost_row(i)
    chk = {k: (rep[k], int(cr[k])) for k in ("m", "strips", "init_nodes", "final_nodes", "steps", "bot_wins",
                                              "top_wins", "equal") if int(cr[k]) != rep[k]}
    out["replay_vs_costs_diff"] = chk
    out["bands_costs"] = int(cr["bands"])
    out["bands_long_costs"] = int(cr["bands_long"])
    out["put_bytes_costs"] = int(cr["put_bytes"])
    # content-level sharing of band words (oracle T, sa; analysis only)
    if content:
        trows, tt, lens = b.tour(R)
        T = b.T.astype(np.uint64)
        # all suffixes of all words are T[s:e) with e = end of the word containing s
        ends = tt + lens                        # word end times (exclusive), per R-row in tour order
        wid = np.repeat(np.arange(len(tt)), lens)
        e_of = ends[wid]                        # for each time s: end of its word
        # prefix hash H[t+1] = H[t]*B + T[t] + 1 (wrap mod 2^64)
        Tl = T.tolist()
        Hl = [0] * (n + 1)
        M64 = (1 << 64) - 1
        a = 0
        for t_ in range(n):
            a = (a * 1000003 + Tl[t_] + 1) & M64
            Hl[t_ + 1] = a
        P = [1] * (n + 1)
        for t_ in range(1, n + 1):
            P[t_] = (P[t_ - 1] * 1000003) & M64
        H = np.array(Hl, dtype=np.uint64)
        Pw = np.array(P, dtype=np.uint64)
        s_idx = np.arange(n, dtype=np.int64)
        ln_ = e_of - s_idx
        hs = H[e_of] - H[s_idx] * Pw[ln_]
        key = hs ^ (ln_.astype(np.uint64) * np.uint64(0x9E3779B97F4A7C15))
        out["content_suffixes_distinct"] = int(len(np.unique(key)))
        out["content_suffixes_len_ge2"] = int(len(np.unique(key[ln_ >= 2])))
        # prefixes: T[s_w : s_w + j) for j = 1..len
        starts = tt[wid]
        lj = s_idx - starts + 1
        hp = H[s_idx + 1] - H[starts] * Pw[lj]
        keyp = hp ^ (lj.astype(np.uint64) * np.uint64(0x9E3779B97F4A7C15))
        out["content_prefixes_distinct"] = int(len(np.unique(keyp)))
        out["content_prefixes_len_ge2"] = int(len(np.unique(keyp[lj >= 2])))
        # distinct words
        hw = H[ends] - H[tt] * Pw[lens]
        keyw = hw ^ (lens.astype(np.uint64) * np.uint64(0x9E3779B97F4A7C15))
        out["content_words_distinct"] = int(len(np.unique(keyw)))
        out["content_word_bytes_distinct_words"] = int(lens[np.unique(keyw, return_index=True)[1]].sum())
    out["secs"] = round(time.time() - T0, 1)
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    content = True
    if args and args[0] == "--no-content":
        content = False
        args = args[1:]
    for a in args:
        print(json.dumps(analyse(int(a), content=content)), flush=True)
