"""R9 spell-settle-census: count census of the spell_settle stage on captured blocks (build-free).

ANALYSIS ONLY: T and sa are oracles used to place Open's own visits in time (the decoder gets the same
order from its chase) and to check the replayed words; nothing here is charged as free.

Per block:
  1. Replay Open's retained set, arena, right-end elimination and seal (verbatim logic of
     map/open-structure/verify.py, itself checked against block-costs.tsv) -> bands (k, w, dst, node, a).
  2. Code assignment as the seal does it (src/open/endpoint/out_scratch_flat.rs:723-864): literal code = a;
     inline (node word 1..15) = fresh code per band; LONG (node word >= 16, word > 16 B) = content dedup
     through the 1024-entry direct-mapped table keyed by long_hash (out_scratch_flat.rs:147), exact compare.
  3. Tour (oracle time order of the retained rows, from p) -> code sequence c_1..c_m.
     Checks: every visit's word length = its tour gap; every LONG visit's bytes == T at its time;
     block-costs.tsv bands / bands_short / bands_long / long_spells / m; RLE1 + CRC-32 == stored CRC.
  4. Counts: visits / bytes by class; long bands, Open dictionary entries, distinct long words, their bytes;
     visits per long word; adjacent / windowed repeats of long codes in tour order; LRU reuse of the
     dictionary in bytes; LONG runs and transitions; length-class (<= 64) flips; loop trip changes;
     bimodal / gshare predictor models of the shipped loop's three data-dependent branches; literal
     streaks and packing (greedy and grid-aligned, G = 4, 8, 16, 32); stores issued by the shipped kernel
     and the store floor; RLE1 frames; CRC bytes N.
usage: python3 census.py OUT.jsonl ID [ID ...]
"""
from __future__ import annotations

import csv
import json
import sys
import time
import zlib
from collections import OrderedDict

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
INLINE = 16
LONG_TABLE = 1024
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
M64 = (1 << 64) - 1
REV = np.array([int(f"{i:08b}"[::-1], 2) for i in range(256)], np.uint8)


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def long_hash(b: bytes) -> int:
    part = lambda i: int.from_bytes(b[i:i + 8], "little")  # noqa: E731
    low, high, mid = part(0), part(len(b) - 8), part(len(b) // 2 - 4)
    rot = ((high << 29) | (high >> 35)) & M64
    h = ((low * 0xBF58476D1CE4E5B9) & M64) ^ ((rot * 0x94D049BB133111EB) & M64) \
        ^ ((mid * 0xD6E8FEB86659FD93) & M64) ^ ((len(b) * 0x9E3779B97F4A7C15) & M64)
    return h ^ (h >> 30)


def crc_bzip2(data: np.ndarray) -> int:
    """CRC-32/BZIP2 (MSB-first) via the reflection identity on zlib's reflected CRC-32."""
    c = zlib.crc32(REV[data].tobytes()) & 0xFFFFFFFF
    return int(f"{c:032b}"[::-1], 2)


def rle1_decode(T: np.ndarray):
    """greedy RLE1: 4 equal bytes then a count byte k -> 4 + k copies. Returns (out, frames)."""
    t = T.tobytes()
    n = len(t)
    out = bytearray()
    i = 0
    frames = 0
    last = 0
    q = np.zeros(n, bool)
    q[: n - 3] = (T[: n - 3] == T[1: n - 2]) & (T[1: n - 2] == T[2: n - 1]) & (T[2: n - 1] == T[3:])
    cand = np.flatnonzero(q).tolist()
    ci = 0
    while ci < len(cand):
        j = cand[ci]
        if j < i:
            ci += 1
            continue
        # greedy: a frame starts at j only if no frame covers j; run starts must be aligned to greedy parse
        # the greedy parse is: from i, the first quartet start j >= i (quartet fully after the last frame)
        if j + 4 >= n:
            raise ValueError("RunUnfinished")
        out += t[last:j + 4]
        out += bytes([t[j]]) * t[j + 4]
        frames += 1
        i = j + 5
        last = i
        ci += 1
    out += t[last:]
    return np.frombuffer(bytes(out), np.uint8), frames


def replay(b):
    """Open's construction (verify.py logic). Returns m, R, bands, word, thin."""
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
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
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    thin = np.bincount(L[R], minlength=256)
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
    word = [b""] + [bytes([s[1]]) for s in strips]
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); word.append(b""); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); word.append(b""); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); word.append(b""); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); word.append(b""); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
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

    steps = 0
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        steps += 1
        left -= w
        if xx == yy:
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        nw = word[xx] + word[yy]
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1)
            else:
                width[yy] = bw - w
        else:
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    assert acc == m
    bands = []
    it = iter(final_top)
    nid = next(it); in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, nid, a))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    return m, R, bands, word, steps


class Bimodal:
    def __init__(self, bits=12):
        self.t = np.full(1 << bits, 2, np.int8)  # weakly taken
        self.mask = (1 << bits) - 1

    def step(self, pc, taken, hist=0):
        i = (pc ^ hist) & self.mask
        c = self.t[i]
        pred = c >= 2
        if taken:
            self.t[i] = min(3, c + 1)
        else:
            self.t[i] = max(0, c - 1)
        return pred != taken


def predictor_sim(lens_tour, is_long, hist_bits):
    """Mispredicts of the shipped loop's data-dependent branches under a 2-bit counter table indexed by
    pc xor global history (hist_bits = 0: bimodal). Branches: B1 `len != LONG` per visit; for LONG visits
    B2 `len <= 64`; for len > 64, B3 loop `i + 64 <= len` per iteration (taken = continue).
    The loop-closing branch of the visit loop is excluded (predictable)."""
    pr = Bimodal(14)
    h = 0
    hm = (1 << hist_bits) - 1 if hist_bits else 0
    mis = dict(b1=0, b2=0, b3=0)
    PC1, PC2, PC3 = 0x1111, 0x2222, 0x3333

    def br(pc, taken, key):
        nonlocal h
        if pr.step(pc, taken, h if hist_bits else 0):
            mis[key] += 1
        if hist_bits:
            h = ((h << 1) | int(taken)) & hm

    for L_, lg in zip(lens_tour.tolist(), is_long.tolist()):
        br(PC1, lg, "b1")            # taken = goes to LONG path
        if lg:
            le64 = L_ <= 64
            br(PC2, le64, "b2")
            if not le64:
                trips = L_ // 64      # while i + 64 <= len: trips iterations, then exit
                for _ in range(trips):
                    br(PC3, True, "b3")
                br(PC3, False, "b3")
    return mis


def long_only_sim(ll, hist_bits):
    """B2/B3 mispredicts when LONG copies run in a separate loop (deferred: no B1 entry branch).
    ll = LONG lengths in the order the deferred loop copies them."""
    z = np.zeros(len(ll), bool)
    mis = predictor_sim(ll, ~z, hist_bits)
    # the B1 entry branch is always taken in a LONG-only loop: count it separately (should be ~0)
    return mis


def grid_branch_sim(blk, hist_bits=12):
    """mispredicts of one data-dependent branch per G-code group: 'all literal?'"""
    pr = Bimodal(14)
    h = 0
    hm = (1 << hist_bits) - 1
    mis = 0
    for x in blk.tolist():
        if pr.step(0x4444, x, h):
            mis += 1
        h = ((h << 1) | int(x)) & hm
    return mis


def runs_of_true(v):
    d = np.diff(np.concatenate(([0], v.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def process(i):
    t0 = time.time()
    b = B.load(i)
    n, p = b.n, b.p
    ref = costs_row(i)
    m, R, bands, word, steps = replay(b)
    # ---- code assignment (seal order) ----
    rows_d = np.flatnonzero(R)
    D = np.full(n, -1, np.int64); D[rows_d] = np.arange(m)
    code_of_D = np.empty(m, np.int64)
    band_of_D = np.empty(m, np.int64)
    blen = []          # word length per band
    bcls = []          # 0 literal, 1 inline, 2 long
    bcode = []
    table = [0] * LONG_TABLE
    entries = {}       # code -> word bytes (Open dictionary entries, LONG)
    distinct = {}      # content -> first code
    next_code = 256
    for bi, (k0, wdt, dst, nd, a) in enumerate(bands):
        nw = word[nd]
        W = nw + bytes([a])
        if len(nw) == 0:
            code, cls = a, 0
        elif len(nw) < INLINE:
            code, cls = next_code, 1
            next_code += 1
        else:
            cls = 2
            idx = long_hash(W) & (LONG_TABLE - 1)
            old = table[idx]
            if old != 0 and entries.get(old) == W:
                code = old
            else:
                code = next_code; next_code += 1
                entries[code] = W
                table[idx] = code
            distinct.setdefault(W, code)
        code_of_D[dst:dst + wdt] = code
        band_of_D[dst:dst + wdt] = bi
        blen.append(len(W)); bcls.append(cls); bcode.append(code)
    blen = np.array(blen); bcls = np.array(bcls); bcode = np.array(bcode)
    widths = np.array([bd[1] for bd in bands])
    # ---- tour (oracle time order) ----
    trows, tt, tl = b.tour(R)
    assert tt[0] == 0 and trows[0] == p and tl.sum() == n
    dv = D[trows]
    bv = band_of_D[dv]
    cv = code_of_D[dv]
    lv = blen[bv]
    assert np.array_equal(lv, tl), "word length != tour gap"
    clsv = bcls[bv]
    is_long = clsv == 2
    # check every LONG visit's bytes against T (oracle) and code content
    Tb = b.T.tobytes()
    bad = 0
    for t_, c_ in zip(tt[is_long].tolist(), cv[is_long].tolist()):
        W = entries[c_]
        if Tb[t_:t_ + len(W)] != W:
            bad += 1
    assert bad == 0
    # sample check of inline visits
    inl = np.flatnonzero(clsv == 1)
    for j in inl[:: max(1, len(inl) // 2000)].tolist():
        k0, wdt, dst, nd, a = bands[bv[j]]
        W = word[nd] + bytes([a])
        assert Tb[tt[j]:tt[j] + len(W)] == W
    # ---- RLE1 + CRC ----
    out, frames = rle1_decode(b.T)
    crc_ok = crc_bzip2(out) == b.crc
    Nout = len(out)
    rec = dict(id=i, n=n, N=Nout, crc_ok=bool(crc_ok), rle1_frames=frames, m=m, steps=steps,
               ref_ok=dict(m=int(ref["m"]) == m, bands=int(ref["bands"]) == len(bands),
                           bands_short=int(ref["bands_short"]) == int((bcls == 1).sum()),
                           bands_long=int(ref["bands_long"]) == int((bcls == 2).sum()),
                           long_spells=int(ref["long_spells"]) == int(is_long.sum()),
                           out_bytes=int(ref["out_bytes"]) == Nout, steps=int(ref["steps"]) == steps))
    # ---- class counts ----
    for name, c in (("literal", 0), ("inline", 1), ("long", 2)):
        sel = clsv == c
        rec[f"visits_{name}"] = int(sel.sum())
        rec[f"bytes_{name}"] = int(lv[sel].sum())
        rec[f"bands_{name}"] = int((bcls == c).sum())
    # ---- long words ----
    lb = np.flatnonzero(bcls == 2)
    rec["long_bands"] = len(lb)
    rec["dict_entries"] = len(entries)
    rec["distinct_long_words"] = len(distinct)
    rec["dict_bytes"] = int(sum(len(w) for w in entries.values()))
    rec["distinct_bytes"] = int(sum(len(w) for w in distinct))
    lw = widths[lb]
    rec["long_band_width_hist"] = {f"{lo}-{hi}": int(((lw >= lo) & (lw <= hi)).sum())
                                   for lo, hi in ((1, 1), (2, 3), (4, 7), (8, 15), (16, 31), (32, 127), (128, 10 ** 9))}
    rec["long_visits_in_width1_bands"] = int(lw[lw == 1].sum())
    # visits per distinct word and concentration
    lc = cv[is_long]
    _, cnts = np.unique(lc, return_counts=True)
    cnts = np.sort(cnts)[::-1]
    rec["long_visits_per_entry_mean"] = float(cnts.mean())
    rec["long_entries_visited_once"] = int((cnts == 1).sum())
    cs = np.cumsum(cnts)
    for q in (0.5, 0.9):
        rec[f"entries_for_{int(q * 100)}pct_long_visits"] = int(np.searchsorted(cs, q * cs[-1]) + 1)
    # tour-order repeats among long visits
    rep1 = int((lc[1:] == lc[:-1]).sum()) if len(lc) > 1 else 0
    rec["long_adjacent_same_code"] = rep1            # consecutive LONG visits (in the LONG subsequence)
    li = np.flatnonzero(is_long)
    imm = int(((li[1:] == li[:-1] + 1) & (lc[1:] == lc[:-1])).sum())
    rec["long_back_to_back_same_code"] = imm         # same code at tour positions t, t+1
    win = {}
    for K in (2, 4, 8, 16):
        hit = 0
        for j in range(1, len(lc)):
            if lc[j] in lc[max(0, j - K):j]:
                hit += 1
        win[K] = hit
    rec["long_repeat_within_last_K_long"] = win
    # LRU reuse distance in distinct dictionary bytes (source residency of the one-copy dictionary)
    lru = OrderedDict()
    hits = {16384: 0, 32768: 0, 65536: 0, 262144: 0}
    cold = 0
    for c_ in lc.tolist():
        if c_ in lru:
            dist = 0
            for k_ in reversed(lru):
                if k_ == c_:
                    break
                dist += len(entries[k_])
            for cap in hits:
                if dist + len(entries[c_]) <= cap:
                    hits[cap] += 1
            lru.move_to_end(c_)
        else:
            cold += 1
            lru[c_] = True
    rec["long_lru_hits_within_bytes"] = hits
    rec["long_cold_first_use"] = cold
    # ---- LONG runs, transitions, length classes ----
    s, l = runs_of_true(is_long)
    rec["long_runs"] = len(l)
    rec["long_run_len_hist"] = {f"{lo}-{hi}": int(((l >= lo) & (l <= hi)).sum()) for lo, hi in ((1, 1), (2, 2), (3, 4), (5, 8), (9, 10 ** 9))}
    rec["long_transitions"] = int((is_long[1:] != is_long[:-1]).sum())
    ll = lv[is_long]
    le64 = ll <= 64
    rec["long_le64"] = int(le64.sum())
    rec["long_le64_flips"] = int((le64[1:] != le64[:-1]).sum())
    trips = np.where(ll > 64, ll // 64, -1)
    tg = trips[trips >= 0]
    rec["long_gt64"] = int(len(tg))
    rec["long_gt64_trip_changes"] = int((tg[1:] != tg[:-1]).sum())
    rec["long_gt64_trips_total"] = int(tg.sum())
    rec["long_len_hist"] = {f"{lo}-{hi}": int(((ll >= lo) & (ll <= hi)).sum())
                            for lo, hi in ((17, 32), (33, 64), (65, 128), (129, 256), (257, 512), (513, 10 ** 9))}
    rec["long_len_hist_bytes"] = {f"{lo}-{hi}": int(ll[(ll >= lo) & (ll <= hi)].sum())
                                  for lo, hi in ((17, 32), (33, 64), (65, 128), (129, 256), (257, 512), (513, 10 ** 9))}
    # class transitions under length-class sorting per 256-code page (classes as above)
    cls_id = np.searchsorted(np.array([32, 64, 128, 256, 512]), lv, side="left")  # 0..5 for long visits
    pages = np.arange(m) // 256
    distinct_cls_per_page = 0
    for pg in np.unique(pages[is_long]):
        sel = is_long & (pages == pg)
        distinct_cls_per_page += len(np.unique(cls_id[sel]))
    rec["long_pages_with_long"] = int(len(np.unique(pages[is_long])))
    rec["long_class_groups_sorted_per_page"] = int(distinct_cls_per_page)
    # predictor models
    rec["pred_bimodal"] = predictor_sim(lv, is_long, 0)
    rec["pred_gshare12"] = predictor_sim(lv, is_long, 12)
    # deferred LONG copies (S2: tour order, separate loop) and per-page class-sorted (S3)
    rec["pred_deferred_gshare12"] = long_only_sim(ll, 12)
    rec["pred_deferred_bimodal"] = long_only_sim(ll, 0)
    keyv = np.where(lv <= 64, 0, lv // 64)
    order = []
    lpos = np.flatnonzero(is_long)
    lpage = lpos // 256
    for pg in np.unique(lpage):
        sel = lpos[lpage == pg]
        order.extend(sel[np.argsort(keyv[sel], kind="stable")].tolist())
    ll_sorted = lv[np.array(order)]
    rec["pred_sorted_gshare12"] = long_only_sim(ll_sorted, 12)
    rec["sorted_key_groups"] = int(1 + (np.diff(keyv[np.array(order)]) != 0).sum())
    # ---- literal streaks and packing ----
    lit = clsv == 0
    s, l = runs_of_true(lit)
    rec["lit_streaks"] = len(l)
    for G in (4, 8, 16, 32):
        rec[f"pack{G}_greedy"] = int((G * (l // G)).sum())
        rec[f"streaks_ge{G}"] = int((l >= G).sum())
        nb = m // G
        blk = lit[: nb * G].reshape(nb, G).all(axis=1)
        rec[f"grid{G}_blocks"] = int(nb)
        rec[f"grid{G}_all_literal"] = int(blk.sum())
        rec[f"grid{G}_transitions"] = int((blk[1:] != blk[:-1]).sum())
        rec[f"grid{G}_branch_mis_gshare12"] = grid_branch_sim(blk, 12)
    # same-code runs (any class) in tour order
    rec["same_code_adjacent"] = int((cv[1:] == cv[:-1]).sum())
    # ---- stores of the shipped kernel and the store floor ----
    short = ~is_long
    st_short = int(short.sum())                                   # one 16 B store per short code
    st_long = int(np.where(ll <= 64, 4, 2 * (ll // 64) + 2).sum())  # bl64 copy stores
    rec["stores_shipped"] = st_short + st_long
    rec["stores_floor_32B"] = int((n + 31) // 32)
    # structural-bound inputs: 32 B units of long words, variable-length literal packs (one 16 B store per
    # <= 16 consecutive literals of a streak), class changes in tour order
    rec["long_ceil32_units"] = int(((ll + 31) // 32).sum())
    rec["long_max_len"] = int(ll.max()) if len(ll) else 0
    rec["lit_varpack16_stores"] = int(((l + 15) // 16).sum())
    rec["lit_nonlit_transitions"] = int((lit[1:] != lit[:-1]).sum())
    rec["class_changes"] = int((clsv[1:] != clsv[:-1]).sum())
    # RLE1 candidates in pre-RLE1 T: quartet starts j (T[j..j+3] equal); inside one word vs spanning a seam;
    # seams with equal bytes across (necessary for a spanning quartet); words with an interior quartet
    T = b.T
    q = np.zeros(n, bool)
    q[: n - 3] = (T[: n - 3] == T[1: n - 2]) & (T[1: n - 2] == T[2: n - 1]) & (T[2: n - 1] == T[3:])
    qs = np.flatnonzero(q)
    vidx = np.searchsorted(tt, qs, side="right") - 1          # visit containing j
    inside = qs + 3 < tt[vidx] + tl[vidx]
    rec["rle1_quartets"] = int(len(qs))
    rec["rle1_quartets_inside_word"] = int(inside.sum())
    rec["rle1_quartets_spanning_seam"] = int((~inside).sum())
    seam_eq = T[tt[1:] - 1] == T[tt[1:]]
    rec["seams_equal_byte"] = int(seam_eq.sum())
    lit2 = lit[1:] & lit[:-1]
    rec["seams_equal_byte_lit_lit"] = int((seam_eq & lit2).sum())
    rec["visits_with_interior_quartet"] = int(len(np.unique(vidx[inside])))
    rec["secs"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    outp = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    with open(outp, "w") as f:
        for i in ids:
            r = process(i)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, r["secs"], r["crc_ok"], all(r["ref_ok"].values()), file=sys.stderr, flush=True)
