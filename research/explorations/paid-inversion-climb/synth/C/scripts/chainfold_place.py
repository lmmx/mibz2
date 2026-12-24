#!/usr/bin/env python3
"""chainfold_place.py (paid-inversion-climb, climb b, seed-words pick 1: the exact-chain strip fold in four
placements). Build-free: numpy + Python on the 16 shared captures; compiles nothing.

Independent re-implementation (does not import other workers' modules) of
  * the shipped node build (out_scratch_flat.rs:550-627: strip nodes, domain pass, image pass, close),
  * the shipped right-end elimination with BM8 semantics (out_scratch_flat.rs:2060-2172),
  * assign_bottom (:1444) and the seal split (:706-870, band classes literal / inline short / LONG),
and of the exact-chain fold placed INSIDE node build (placement 1a): a strip x is absorbed into y when
to_y == from_x and w_y == w_x; the domain pass skips absorbed strips (their D_x rows leave the row space, the
domain gaps on both sides merge), the image pass skips images of strips with a successor (I_y = D_x, the same
rows) and appends the chain head's node at the chain tail's image; the head's word is the chain's bytes in
forward text order (tail byte first). Closed exact cycles are kept raw.

Checks: stock counts against production (block-costs.tsv: init nodes, steps by kind, puts, put bytes, final
nodes, bands, short/long bands) on the 8 x1 blocks; stock AND folded bands against the tour reference per row
(k, d, word) on all 16 blocks.

Instrumentation for pricing:
  * every elimination step classified (kind, empty words, put inline/cold, put bytes);
  * conditional branch traces of the BM8 loop and of node build (stock vs fused fold) through two predictor
    proxies (per-site bimodal 2-bit; gshare 2^14 x 2-bit with 14-bit global history), ratio use only;
  * work items of each placement (merge items, direct-table probes, chain hops, chain words, compaction).

    python3 chainfold_place.py            # 16 blocks, then TOTAL x1 / TOTAL dev; writes out/chainfold_place.json
    python3 chainfold_place.py x1 1       # one block
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
INLINE = 16           # seal: wlen < INLINE gets a fresh inline code (open.rs INLINE)


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


# ------------------------------------------------------------------ branch predictor proxies (ratio use only)
class Pred:
    def __init__(self, bits=14):
        self.mask = (1 << bits) - 1
        self.g = [2] * (1 << bits)      # gshare counters (weakly taken)
        self.b = {}                     # bimodal per site
        self.h = 0
        self.n = 0
        self.miss_g = 0
        self.miss_b = 0
        self.site = {}                  # per-site [branches, gshare misses, bimodal misses]

    def br(self, site, taken):
        self.n += 1
        t = 1 if taken else 0
        i = ((site * 0x9E3779B1) >> 7 ^ self.h) & self.mask
        c = self.g[i]
        sc = self.site.setdefault(site, [0, 0, 0])
        sc[0] += 1
        if (c >= 2) != bool(t):
            self.miss_g += 1
            sc[1] += 1
        self.g[i] = min(3, c + 1) if t else max(0, c - 1)
        cb = self.b.get(site, 2)
        if (cb >= 2) != bool(t):
            self.miss_b += 1
            sc[2] += 1
        self.b[site] = min(3, cb + 1) if t else max(0, cb - 1)
        self.h = ((self.h << 1) | t) & self.mask


# ------------------------------------------------------------------ the exact-chain fold
def fold(st):
    """st: int64 (ns, 4) strips (from, to, w, byte) in L order. Returns succ, pred, chains, cycles."""
    ns = len(st)
    frm, to, w = st[:, 0], st[:, 1], st[:, 2]
    j = np.searchsorted(frm, to)
    jj = np.minimum(j, ns - 1)
    ok = (j < ns) & (frm[jj] == to) & (w[jj] == w)
    succ = np.where(ok, jj, -1)
    pred = np.full(ns, -1, np.int64)
    pred[succ[ok]] = np.flatnonzero(ok)
    chains = []
    seen = np.zeros(ns, bool)
    for h in np.flatnonzero(pred < 0).tolist():
        ch = [h]
        seen[h] = True
        while succ[ch[-1]] >= 0:
            ch.append(int(succ[ch[-1]]))
            seen[ch[-1]] = True
        chains.append(ch)
    cycles = np.flatnonzero(~seen).tolist()          # on closed exact cycles: kept raw (no head reaches them)
    return succ, pred, chains, cycles


# ------------------------------------------------------------------ node build (stock, or fused with the fold)
def node_build(st, n, folded, P):
    """Returns the arena (prev/next per side, width, word) and build counts. With `folded`, the fold is fused
    into the two passes: absorbed strips are skipped in the domain pass, images of strips with a successor in the
    image pass; the chain tail's image carries the head's node. P records node-build branch outcomes."""
    ns = len(st)
    frm, to, w, c = (st[:, k].tolist() for k in range(4))
    prev = [[0], [0]]
    nxt = [[0], [0]]
    width = [0]
    word = [b""]

    def node(wd, wo):
        prev[0].append(0); prev[1].append(0); nxt[0].append(0); nxt[1].append(0)
        width.append(wd); word.append(wo)
        return len(width) - 1

    def app(lst, i, side):
        if lst[1] == 0:
            lst[0] = i
        else:
            nxt[side][lst[1]] = i
        prev[side][i] = lst[1]
        lst[1] = i

    cnt = dict(strip_nodes=0, dgaps=0, igaps=0, gap_merges_dom=0, gap_merges_img=0, chain_word_bytes=0,
               chain_words=0)
    nid = [0] * ns                       # node id of strip i (0 = none)
    chlen = {}                           # survivor -> strips on its chain (the head walk in the domain pass)
    if folded is None:
        absorbed = [False] * ns
        hassucc = [False] * ns
        headof = list(range(ns))
        words = [bytes([c[i]]) for i in range(ns)]
    else:
        succ, pred, chains, cycles = folded
        absorbed = [False] * ns
        hassucc = [False] * ns
        headof = list(range(ns))
        words = [bytes([c[i]]) for i in range(ns)]
        for ch in chains:
            for x in ch[1:]:
                absorbed[x] = True
            for y in ch[:-1]:
                hassucc[y] = True
            headof[ch[-1]] = ch[0]
            chlen[ch[0]] = len(ch)
            if len(ch) > 1:
                words[ch[0]] = bytes(c[s] for s in reversed(ch))   # forward text order: tail byte first
                cnt["chain_words"] += 1
                cnt["chain_word_bytes"] += len(ch)
        # cycles kept raw: absorbed/hassucc False, own word
    for i in range(ns):                  # strip nodes, L order (survivors only when folded)
        if not absorbed[i]:
            nid[i] = node(w[i], words[i])
            cnt["strip_nodes"] += 1
    order = [[0, 0], [0, 0]]
    term = [[0, 0], [0, 0]]
    x = 0
    gap = 0
    for i in range(ns):                  # domain pass (side 0 order; side-1 terminals)
        gap += frm[i] - x
        x = frm[i] + w[i]
        if folded is not None:
            P.br(101, absorbed[i])
        if absorbed[i]:
            if gap:
                cnt["gap_merges_dom"] += 1
            continue
        if folded is not None:           # head walk: test succ != NONE once per strip on the chain
            for _k in range(chlen.get(i, 1) - 1):
                P.br(105, True)
            P.br(105, False)
        P.br(102, gap > 0)
        if gap:
            g = node(gap, b""); app(order[0], g, 0); app(term[1], g, 1); cnt["dgaps"] += 1
        gap = 0
        app(order[0], nid[i], 0)
    gap += n - x
    if gap:
        g = node(gap, b""); app(order[0], g, 0); app(term[1], g, 1); cnt["dgaps"] += 1
    img = sorted(range(ns), key=lambda i: to[i])     # image_order (== (byte, L order) as shipped)
    x = 0
    gap = 0
    for i in img:                        # image pass (side 1 order; side-0 terminals)
        gap += to[i] - x
        x = to[i] + w[i]
        if folded is not None:
            P.br(103, hassucc[i])
        if hassucc[i]:
            if gap:
                cnt["gap_merges_img"] += 1
            continue
        P.br(104, gap > 0)
        if gap:
            g = node(gap, b""); app(order[1], g, 1); app(term[0], g, 0); cnt["igaps"] += 1
        gap = 0
        app(order[1], nid[headof[i]], 1)
    gap += n - x
    if gap:
        g = node(gap, b""); app(order[1], g, 1); app(term[0], g, 0); cnt["igaps"] += 1
    for side in (0, 1):                  # close: terminals ++ order
        p = 0
        for (h, t) in (term[side], order[side]):
            if t == 0:
                continue
            nxt[side][p] = h; prev[side][h] = p; p = t
        nxt[side][p] = 0; prev[side][0] = p
    cnt["init_nodes"] = len(width) - 1
    cnt["interior"] = n - sum(w[i] for i in range(ns) if absorbed[i])    # rows left after the fold
    return (prev, nxt, width, word), cnt


# ------------------------------------------------------------------ BM8 right-end elimination
def eliminate(arena, n, P):
    prev, nxt, width, word = arena
    st = dict(steps=0, sc=0, bw=0, tw=0, eq=0, empty_x=0, empty_y=0, empty_both=0, puts=0, put_bytes=0,
              cold=0, tail_moves=0)
    left = n
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]
    wx, wy = word[x], word[y]
    while left:
        wmin = aw if aw < bw else bw
        if wmin - 1 >= left or wmin == 0:      # shipped: `w.wrapping_sub(1) >= left` -> step_out_of_range
            raise RuntimeError(f"step out of range: w={wmin} left={left}")
        left -= wmin
        st["steps"] += 1
        P.br(1, x == y)
        if x == y:
            st["sc"] += 1
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0; nxt[1][py] = 0
            x, y = px, py
            aw, bw = width[x], width[y]
            wx, wy = word[x], word[y]
            continue
        P.br(2, not wx)
        if not wx:
            wd = wy
            st["empty_x"] += 1
            if not wy:
                st["empty_both"] += 1
        else:
            P.br(3, not wy)
            if not wy:
                wd = wx
                st["empty_y"] += 1
            else:
                wd = wx + wy
                st["puts"] += 1
                st["put_bytes"] += len(wd)
                inl = len(wx) <= 32 and len(wy) <= 32
                P.br(4, inl)
                if not inl:
                    st["cold"] += 1
        P.br(5, aw < bw)
        if aw < bw:
            st["bw"] += 1
            px = prev[0][x]; nxt[0][px] = 0; ny = nxt[0][y]
            prev[0][x] = y; nxt[0][x] = ny; nxt[0][y] = x
            prev[0][ny] = x                       # BM8 writes the sentinel's prev when ny == 0
            width[x] = aw; word[x] = wd
            bw -= aw
            P.br(6, ny == 0)
            if ny == 0:
                wx = wd; st["tail_moves"] += 1
            else:
                x = px; aw, wx = width[x], word[x]
            continue
        P.br(7, aw > bw)
        if aw > bw:
            st["tw"] += 1
            py = prev[1][y]; nxt[1][py] = 0; nx = nxt[1][x]
            prev[1][y] = x; nxt[1][y] = nx; nxt[1][x] = y
            prev[1][nx] = y
            width[y] = bw; word[y] = wd
            aw -= bw
            P.br(8, nx == 0)
            if nx == 0:
                wy = wd; st["tail_moves"] += 1
            else:
                y = py; bw, wy = width[y], word[y]
            continue
        st["eq"] += 1
        px = prev[0][x]; nxt[0][px] = 0
        py0, ny0 = prev[0][y], nxt[0][y]
        prev[0][x] = py0; nxt[0][x] = ny0; nxt[0][py0] = x
        prev[0][ny0] = x
        py1 = prev[1][y]; nxt[1][py1] = 0
        width[x] = aw; word[x] = wd
        P.br(9, ny0 == 0)
        if ny0 == 0:
            wx = wd; st["tail_moves"] += 1
        else:
            x = px; aw, wx = width[x], word[x]
        y = py1; bw, wy = width[y], word[y]
    prev[0][0] = x; prev[1][0] = y
    if x:
        width[x] = aw
    if y:
        width[y] = bw
    return st


def seal(arena, thin_cnt):
    prev, nxt, width, word = arena
    bot = {}
    acc = 0
    i = nxt[1][0]
    final = 0
    while i:                              # assign_bottom
        bot[i] = acc; acc += width[i]; i = nxt[1][i]; final += 1
    bands = []
    i = nxt[0][0]
    in_node = 0
    k = 0
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            wdt = min(end - k, width[i] - in_node)
            bands.append((k + wdt, bot[i] + in_node, word[i] + bytes([a])))
            in_node += wdt
            k += wdt
            if in_node == width[i]:
                i = nxt[0][i]; in_node = 0
    lit = sum(1 for b in bands if len(b[2]) == 1)
    short = sum(1 for b in bands if 1 < len(b[2]) <= INLINE)
    long_ = len(bands) - lit - short
    long_words = len({b[2] for b in bands if len(b[2]) > INLINE})
    long_bytes = sum(len(b[2]) for b in bands if len(b[2]) > INLINE)
    return bands, dict(final=final, bands=len(bands), lit=lit, short=short, long=long_, long_distinct=long_words,
                       long_copy_bytes=long_bytes)


# ------------------------------------------------------------------ tour reference per row
def reference(B):
    n = B.n
    psi = np.asarray(B.psi, dtype=np.int64)
    LF = np.empty(n, np.int64)
    LF[psi] = np.arange(n)
    thin = np.asarray(B.thin)
    drank = np.cumsum(thin) - 1
    S = np.asarray(B.S, dtype=np.int64)
    off = np.asarray(B.off, dtype=np.int64)
    wlen = np.asarray(B.wlen, dtype=np.int64)
    text = np.asarray(B.text)
    q = np.roll(S, -1)
    korder = np.argsort(LF[q], kind="stable")
    tt = np.concatenate([text, text])
    words = [tt[o + 1:o + ln + 1].tobytes() for o, ln in zip(off.tolist(), wlen.tolist())]
    return drank[S][korder], [words[i] for i in korder.tolist()]


def check(bands, ref_d, ref_w):
    k0 = 0
    for (kend, dst, wd) in bands:
        if not (ref_d[k0:kend] == np.arange(dst, dst + kend - k0)).all():
            return False
        for j in range(k0, kend):
            if ref_w[j] != wd:
                return False
        k0 = kend
    return k0 == len(ref_d)


# ------------------------------------------------------------------ one block
def run(b, C=None):
    B = load(b)
    st = np.asarray(B.strips, dtype=np.int64)
    n = B.n
    thin_cnt = np.bincount(np.asarray(B.L)[np.asarray(B.thin)], minlength=256)
    ref_d, ref_w = reference(B)
    fd = fold(st)
    succ, pred, chains, cycles = fd
    ns = len(st)
    absorbed = sum(len(ch) - 1 for ch in chains)
    out = dict(tag=f"{b[0]}-b{b[1]}", n=n, m=len(ref_d), ns=ns, absorbed=absorbed, chains=len(chains),
               chains_ge2=sum(1 for ch in chains if len(ch) > 1), longest=max(len(ch) for ch in chains),
               cycles=len(cycles))
    for name, folded in (("stock", None), ("fold", fd)):
        Pb = Pred()                       # node build branches
        arena, bc = node_build(st, n, folded, Pb)
        Pe = Pred()                       # elimination branches
        es = eliminate(arena, bc["interior"], Pe)
        bands, sc = seal(arena, thin_cnt)
        ok = check(bands, ref_d, ref_w)
        out[name] = dict(exact=ok, **bc, **es, **sc, build_br=Pb.n, build_miss_g=Pb.miss_g, build_miss_b=Pb.miss_b,
                         elim_br=Pe.n, elim_miss_g=Pe.miss_g, elim_miss_b=Pe.miss_b,
                         **{f"bsite{k}_{f}": v[j] for k, v in Pb.site.items() for j, f in enumerate(("br", "mg", "mb"))})
    # placement work items
    frm, to, w = st[:, 0], st[:, 1], st[:, 2]
    # K1 as a branchy merged walk: the "which list advances" branch through the predictor proxies
    Pm = Pred()
    tos = np.sort(to).tolist()
    fl = frm.tolist()
    i = j = 0
    while i < ns and j < ns:
        dom_first = fl[i] <= tos[j]
        Pm.br(201, dom_first)
        if dom_first:
            i += 1
        else:
            j += 1
    # K1 as a direct tile table (tile = row >> 4; strips are >= 17 wide, so one domain start a tile)
    tile_of = {int(f) >> 4: k for k, f in enumerate(fl)}
    cand = sum(1 for t in to.tolist() if (int(t) >> 4) in tile_of)
    out["work"] = dict(
        merge_items=2 * ns,                                    # one merged walk: each strip by from and by to
        merge_order_switches=int(_switches(frm, to)),          # adjacent items of the merged order from different lists
        table_probes=ns,                                       # direct tile table: one store + one probe a strip
        table_hits=int((succ >= 0).sum()),
        chain_hops=absorbed,
        tiles=(n + 15) // 16,
        table_candidates=cand,                                 # probes that find an occupied tile (validated)
        merge_branchy_br=Pm.n, merge_branchy_miss_g=Pm.miss_g, merge_branchy_miss_b=Pm.miss_b)
    if C is not None and b[0] == "x1":
        c = C[b[1]]
        s = out["stock"]
        out["prod_check"] = all(int(c[k]) == s[v] for k, v in (
            ("init_nodes", "init_nodes"), ("steps", "steps"), ("self_close", "sc"), ("bot_wins", "bw"),
            ("top_wins", "tw"), ("equal", "eq"), ("puts", "puts"), ("put_bytes", "put_bytes"),
            ("final_nodes", "final"), ("bands", "bands"), ("bands_short", "short"), ("bands_long", "long")))
    return out


def _switches(frm, to):
    a = np.concatenate([frm, to])
    lab = np.concatenate([np.zeros(len(frm), int), np.ones(len(to), int)])
    o = np.lexsort((lab, a))
    return (np.diff(lab[o]) != 0).sum()


def main():
    C = costs()
    bl = blocks()
    if len(sys.argv) == 3:
        bl = [(sys.argv[1], int(sys.argv[2]))]
    rows = []
    for b in bl:
        r = run(b, C)
        rows.append(r)
        s, f = r["stock"], r["fold"]
        print(f"{r['tag']} ns={r['ns']} abs={r['absorbed']} ({r['absorbed']/r['ns']:.3f}) exact={s['exact']}/{f['exact']}"
              f" prod={r.get('prod_check')} init {s['init_nodes']}->{f['init_nodes']} steps {s['steps']}->{f['steps']}"
              f" puts {s['puts']}->{f['puts']} bands {s['bands']}->{f['bands']} lit {s['lit']}->{f['lit']}"
              f" elim_miss_g {s['elim_miss_g']}->{f['elim_miss_g']} build_miss_g {s['build_miss_g']}->{f['build_miss_g']}",
              flush=True)
    tot = {}
    for r in rows:
        t = tot.setdefault(r["tag"][:2] if r["tag"].startswith("x1") else "dev", {})
        for k in ("ns", "absorbed", "chains", "chains_ge2", "cycles", "m", "n"):
            t[k] = t.get(k, 0) + r[k]
        t["longest"] = max(t.get("longest", 0), r["longest"])
        for arm in ("stock", "fold"):
            for k, v in r[arm].items():
                if isinstance(v, bool):
                    t[f"{arm}_{k}"] = t.get(f"{arm}_{k}", 0) + int(v)
                else:
                    t[f"{arm}_{k}"] = t.get(f"{arm}_{k}", 0) + v
        for k, v in r["work"].items():
            t[f"work_{k}"] = t.get(f"work_{k}", 0) + v
        if "prod_check" in r:
            t["prod_check"] = t.get("prod_check", 0) + int(r["prod_check"])
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()))
    if len(bl) > 1:
        (HERE / "out").mkdir(exist_ok=True)
        (HERE / "out/chainfold_place.json").write_text(json.dumps(dict(blocks=rows, totals=tot), indent=1))


if __name__ == "__main__":
    main()
