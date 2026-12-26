"""Reconstruct the shipped Open route's memory access streams for one block from the captures (distinct-residency).

The streams follow map/open-route.md s2.3-s2.9 and the cited source:
  front  ranks.rs:378-428 `queue!`: per maximal L run of width <= 16 (and the primary's singleton) one 32 B store of
         16 iota ranks at the byte's queue cursor; chunk = 1,024 u16 slots (2 KiB), 1,008 used; a run that does not
         fit stores its first k ranks at the old cursor and the rest at the base of a new chunk, ids handed out in
         demand order; initial cursor = end = 0. Strips: one 12 B record each, sequential.
  build  edges[0..3ns] <- strips (12 ns B copy); image edges[3ns..5ns]; Narrow arena edges[5ns..] 16 B a node.
  elim   per step 3 arena-node touches (uniform over the block's N0 nodes, fixed seed: an APPROXIMATION of the exact
         node sequence), per join 2 tape-word reads at uniform earlier tape offsets and the put bytes appended
         sequentially (tape = s.rle past the used queue chunks). Exact step/join/put counts from W1's replay.
  seal   4 KiB long-dedup table zeroed in edges[0..1024]; per band: an arena-node read, a tape-word read, an 8 B Band
         store; per short band a new 16 B slot; per first-seen LONG word its bytes appended to `long`.
  wire   targets y in (L[y], row) order (= byte-major queue order); per target a 2 B queue read at y's slot and a 4 B
         link store at edges[rank(x)], x = y's predecessor in the tour; an 8 B Band read per band.
  chase  out_tail_tour.rs:1606-1725: 96 anchors (root + i*m//96) % m, sentinel stores, 12 lanes x 32 steps a quantum
         step-major, one dependent 4 B link load a hop; a lane whose segment ended keeps loading its sentinel slot;
         at a quantum's end each owned lane writes len*2 B of codes to its segment's tail page (512 B pages laid
         backwards from the end of `pre`), finished lanes take the next unstarted segment; 96 restore stores.
  emit   program.rs:130-185, out_tail_tour.rs:465-520: segments in tour order from the root, each segment's pages in
         chain order; per code a 2 B page read, a 1 B widths read, a 16 B slot read; LONG codes read their bytes from
         `long`; output written sequentially; each 32 KiB tile re-read by the CRC.
Bands are the MAXIMAL bands of census/bands.py (Open's seal never merges neighbours, so it has slightly more short
bands: the slot table is understated a little on both regimes; counts are reported).

Addresses: per-worker regions keep one address across blocks (SymBuf, bitmaps, s.rle, strips, edges, bands); a
block's input, Buffer (pre, slots, widths, long) and output get fresh regions. Virtual 4 KiB pages are mapped to
pseudo-random physical frames (the i9's L2 and L3 are physically indexed; the L1 index lies inside the page).

Output: numpy uint64 entries `line << 8 | stream << 1 | write` (see lru/src/main.rs) and per-block event counts.
"""
import sys
import os
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/census")
import blocks as B
import bands as BD

STREAMS = ["in", "sym", "bmp", "q_push", "strip", "build", "arena", "tape", "seal_w", "seal_slot", "seal_long",
           "q_read", "wire_e", "wire_band", "anchor", "chase", "page_w", "page_r", "widths", "slots", "long_r", "out",
           "crc"]
SID = {s: i for i, s in enumerate(STREAMS)}
MARK = 63
SYM, BMP_LIT, BMP_ONE, RLE, STRIPS, EDGES, BANDS = (0x1000_0000, 0x1100_0000, 0x1108_0000, 0x1200_0000,
                                                     0x1300_0000, 0x1400_0000, 0x1500_0000)
COMP = {"x1": 50_900, "distinct": 90_100}   # mean compressed bytes per full block (corpus bytes / full blocks)
LIMIT, CHUNK, STRIDE, LANES, QUANTUM, NSEG = 16, 1008, 1024, 12, 32, 96


PAGE_LINES_LOG = 15 if os.environ.get("DR_FRAMES") == "huge" else 6   # 2 MiB pages with DR_FRAMES=huge, else 4 KiB


def frame(lines):
    """virtual line -> physical line: pages to pseudo-random frames (splitmix64), offset in page kept.
    DR_FRAMES=huge maps 2 MiB pages instead of 4 KiB ones (every L2 and L3-share set index then equals the virtual one)"""
    v = lines.astype(np.uint64)
    if os.environ.get("DR_FRAMES") == "virtual":     # identity: virtual addresses (for the TLB replay, run.py DR_TLB)
        return v
    pg = v >> np.uint64(PAGE_LINES_LOG)
    z = pg * np.uint64(0x9E3779B97F4A7C15) + np.uint64(0x632BE59BD9B4E019)
    z = (z ^ (z >> np.uint64(30))) * np.uint64(0xBF58476D1CE4E5B9)
    z = (z ^ (z >> np.uint64(27))) * np.uint64(0x94D049BB133111EB)
    z = z ^ (z >> np.uint64(31))
    return ((z & np.uint64((1 << 34) - 1)) << np.uint64(PAGE_LINES_LOG)) | (v & np.uint64((1 << PAGE_LINES_LOG) - 1))


class Tr:
    def __init__(self):
        self.parts = []

    def add(self, stream, byte_addr, write=False, collapse=True):
        a = np.asarray(byte_addr, np.int64) >> 6
        if a.ndim == 0:
            a = a[None]
        if collapse and len(a) > 1:
            keep = np.ones(len(a), bool); keep[1:] = a[1:] != a[:-1]
            a = a[keep]
        w = np.full(len(a), 1 if write else 0, np.uint64) if np.isscalar(write) else np.asarray(write, np.uint64)
        self.parts.append((a, np.full(len(a), SID[stream], np.uint64), w))

    def add_mixed(self, lines, sids, writes):
        self.parts.append((np.asarray(lines, np.int64), np.asarray(sids, np.uint64), np.asarray(writes, np.uint64)))

    def span(self, stream, start, nbytes, write=False):
        if nbytes <= 0:
            return
        self.add(stream, np.arange(start >> 6, ((start + nbytes - 1) >> 6) + 1, dtype=np.int64) << 6, write)

    def build(self):
        if not self.parts:
            return np.zeros(0, np.uint64)
        a = np.concatenate([p[0] for p in self.parts])
        s = np.concatenate([p[1] for p in self.parts])
        w = np.concatenate([p[2] for p in self.parts])
        return (frame(a) << np.uint64(8)) | (s << np.uint64(1)) | w


def lines_of(starts, lens):
    """all 64 B lines touched by byte spans [starts, starts+lens), in span order"""
    starts = np.asarray(starts, np.int64); lens = np.asarray(lens, np.int64)
    a = starts >> 6; b = (starts + np.maximum(lens, 1) - 1) >> 6
    k = b - a + 1
    rep = np.repeat(a - np.concatenate(([0], np.cumsum(k)[:-1])), k)
    return (rep + np.arange(int(k.sum()))) << 6, k


def block_traces(sset, bid, serial, rep_info):
    b = B.load(bid, sset)
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    st = np.asarray(st, np.int64); ln = np.asarray(ln, np.int64); by = np.asarray(by, np.int64)
    mask = b.open_retained(LIMIT)
    srt = np.flatnonzero(mask); m = len(srt)
    rank = np.full(n, -1, np.int64); rank[srt] = np.arange(m)
    rows, t, wl = b.tour(mask)                       # tour order from p (t = 0)
    assert rows[0] == p
    r = len(st)
    INPUT = 0x2000_0000 + serial * 0x0100_0000
    BUF = 0x4000_0000 + serial * 0x0200_0000
    OUT = 0x8000_0000 + serial * 0x0100_0000
    ev = dict(m=m, r=r, n=n)
    plan, fin = Tr(), Tr()

    # ---- Huffman: input read + SymBuf write; bitmaps: SymBuf read + lit/one write
    dig = np.floor(np.log2(ln)).astype(np.int64)
    S = int(r + dig.sum() + 1); ev["S"] = S
    comp = COMP[sset]
    sym_lines = np.arange((S + 63) >> 6, dtype=np.int64)
    in_lines = (sym_lines * comp // max(S, 1)) >> 6
    lines = np.empty(2 * len(sym_lines), np.int64); sids = np.empty(2 * len(sym_lines), np.uint64)
    lines[0::2] = (INPUT >> 6) + in_lines; sids[0::2] = SID["in"]
    lines[1::2] = (SYM >> 6) + sym_lines; sids[1::2] = SID["sym"]
    wr = np.zeros(len(lines), np.uint64); wr[1::2] = 1
    keep = np.ones(len(lines), bool); keep[2::2] = lines[2::2] != lines[0:-2:2]
    plan.add_mixed(lines[keep], sids[keep], wr[keep])
    nb = (S + 63) // 64 + 3                           # u64 words per bitmap
    bl = np.arange((S + 63) >> 6, dtype=np.int64)
    x = np.empty(3 * len(bl), np.int64); s3 = np.empty(3 * len(bl), np.uint64); w3 = np.zeros(3 * len(bl), np.uint64)
    x[0::3] = (SYM >> 6) + bl; s3[0::3] = SID["bmp"]
    x[1::3] = (BMP_LIT >> 6) + (bl >> 3); s3[1::3] = SID["bmp"]; w3[1::3] = 1
    x[2::3] = (BMP_ONE >> 6) + (bl >> 3); s3[2::3] = SID["bmp"]; w3[2::3] = 1
    plan.add_mixed(x, s3, w3)

    # ---- front: bitmap reads in run order, queue pushes, strip records
    sym_at = np.concatenate(([0], np.cumsum(1 + dig)[:-1]))       # symbol index of each run's literal
    thin = ln <= LIMIT
    has_p = (st <= p) & (p < st + ln)
    # push events: thin runs; the primary's singleton inside a strip
    cur = np.zeros(256, np.int64); end = np.zeros(256, np.int64)
    chunks = 0
    slot_of = np.full(n, -1, np.int64)               # u16 slot index (in s.rle) of each retained row
    fl, fs, fw = [], [], []                          # front line, stream, write
    strip_count = 0
    last_bl = -1
    for j in range(r):
        sb = int(sym_at[j]) >> 9                     # 512 symbols per bitmap line
        if sb != last_bl:
            fl.append((BMP_LIT >> 6) + sb); fs.append(SID["bmp"]); fw.append(0)
            fl.append((BMP_ONE >> 6) + sb); fs.append(SID["bmp"]); fw.append(0)
            last_bl = sb
        a = int(by[j]); s0 = int(st[j]); w = int(ln[j])
        if thin[j]:
            pushes = [(s0, w)]
        elif has_p[j]:
            pushes = [(p, 1)]
            nst = (1 if p > s0 else 0) + (1 if p < s0 + w - 1 else 0)
            for _ in range(nst):
                fl.append((STRIPS + 12 * strip_count) >> 6); fs.append(SID["strip"]); fw.append(1); strip_count += 1
        else:
            pushes = []
            fl.append((STRIPS + 12 * strip_count) >> 6); fs.append(SID["strip"]); fw.append(1); strip_count += 1
        for (s1, w1) in pushes:
            c = int(cur[a])
            if c + w1 <= end[a]:
                for ad in {(RLE + 2 * c) >> 6, (RLE + 2 * c + 31) >> 6}:
                    fl.append(ad); fs.append(SID["q_push"]); fw.append(1)
                slot_of[s1:s1 + w1] = np.arange(c, c + w1)
                cur[a] = c + w1
            else:
                k = int(end[a]) - c
                if k > 0:
                    for ad in {(RLE + 2 * c) >> 6, (RLE + 2 * c + 31) >> 6}:
                        fl.append(ad); fs.append(SID["q_push"]); fw.append(1)
                    slot_of[s1:s1 + k] = np.arange(c, c + k)
                base = chunks * STRIDE; chunks += 1
                for ad in {(RLE + 2 * base) >> 6, (RLE + 2 * base + 31) >> 6}:
                    fl.append(ad); fs.append(SID["q_push"]); fw.append(1)
                slot_of[s1 + k:s1 + w1] = np.arange(base, base + w1 - k)
                cur[a] = base + w1 - k; end[a] = base + CHUNK
    plan.add_mixed(np.array(fl, np.int64), np.array(fs, np.uint64), np.array(fw, np.uint64))
    ns = strip_count
    ev.update(ns=ns, chunks=chunks, pushes=int(thin.sum()) + int((has_p & ~thin).sum()))
    assert (slot_of[srt] >= 0).all()
    TAPE = RLE + chunks * 2 * STRIDE

    # ---- construction (arena build, elimination, seal) with W1's exact counts
    rp = rep_info[bid]["L16"]
    assert rp["m"] == m and rp["ns"] == ns, (bid, rp["m"], m, rp["ns"], ns)
    N0, St, J, TB, Nf, Bo = rp["N0"], rp["steps"], rp["joins"], rp["tape"], rp["Nf"], rp["bands"]
    ev.update(N0=N0, steps=St, joins=J, tape=TB, Nf=Nf, bands_open=Bo, short_open=rp["short_bands"],
              long_open=rp["long_bands"])
    plan.span("build", STRIPS, 12 * ns)
    plan.span("build", EDGES, 12 * ns, True)
    plan.span("build", EDGES + 12 * ns, 8 * ns, True)
    ARENA = EDGES + 20 * ns
    plan.span("build", ARENA, 16 * N0, True)
    rng = np.random.default_rng(1_000_003 * serial + bid)
    nodes = rng.integers(0, max(N0, 1), size=(St, 3))
    arena_l = ARENA + 16 * nodes
    jstep = np.zeros(St, bool); jstep[rng.choice(St, size=min(J, St), replace=False)] = True
    put_per = TB / max(J, 1)
    el, es, ew = [], [], []
    tape_off = 256.0
    for s_ in range(St):
        for a_ in arena_l[s_]:
            el.append(a_ >> 6); es.append(SID["arena"]); ew.append(1)
        if jstep[s_]:
            for _ in range(2):
                o = int(rng.integers(0, max(int(tape_off), 1)))
                el.append((TAPE + o) >> 6); es.append(SID["tape"]); ew.append(0)
            a0 = TAPE + int(tape_off); a1 = TAPE + int(tape_off + put_per)
            for ad in range(a0 >> 6, (a1 >> 6) + 1):
                el.append(ad); es.append(SID["tape"]); ew.append(1)
            tape_off += put_per
    for a_ in ARENA + 16 * rng.integers(0, max(N0, 1), size=Nf):      # assign_bottom
        el.append(a_ >> 6); es.append(SID["arena"]); ew.append(1)
    plan.add_mixed(np.array(el, np.int64), np.array(es, np.uint64), np.array(ew, np.uint64))
    plan.span("seal_w", EDGES, 4096, True)

    # bands (maximal), codes, dictionary
    srt_, nxt, wst, wlr = BD.first_return(b, mask)       # by R-rank
    m_ = len(srt_)
    same = np.zeros(m_, bool)
    cand = np.flatnonzero((wlr[1:] == wlr[:-1]) & (nxt[1:] == nxt[:-1] + 1))
    T = b.T
    TT = np.concatenate([T, T[:16384]])
    ok = np.ones(len(cand), bool)
    Lc = wlr[cand]; a0 = wst[cand]; b0 = wst[cand + 1]
    for k in range(int(Lc.max()) if len(Lc) else 0):
        live = ok & (Lc > k)
        if not live.any():
            break
        idx = np.flatnonzero(live)
        ok[idx[TT[(a0[idx] + k) % n] != TT[(b0[idx] + k) % n]]] = False
    same[cand[ok] + 1] = True
    band_id = np.cumsum(~same) - 1                        # per R-rank
    nband = int(band_id[-1]) + 1
    bstart = np.flatnonzero(~same)
    border = np.argsort(nxt[bstart], kind="stable")       # seal order = (target byte, target queue rank)
    seal_pos = np.empty(nband, np.int64); seal_pos[border] = np.arange(nband)
    bwl = wlr[bstart]
    code_b = np.empty(nband, np.int64)
    long_start = np.zeros(nband, np.int64)
    nxt_code = 256; long_off = 0; seen = {}
    slot_writes, long_writes = [], []
    for bi in border:
        w_ = int(bwl[bi])
        if w_ == 1:
            code_b[bi] = int(T[int(wst[bstart[bi]]) % n])
        elif w_ <= 16:
            code_b[bi] = nxt_code; slot_writes.append(nxt_code); nxt_code += 1
        else:
            s0 = int(wst[bstart[bi]])
            key = bytes(TT[s0:s0 + w_]) if s0 + w_ <= len(TT) else bytes(np.concatenate([T[s0:], T[:w_]])[:w_])
            if key in seen:
                code_b[bi], long_start[bi] = seen[key]
            else:
                seen[key] = (nxt_code, long_off)
                code_b[bi] = nxt_code; long_start[bi] = long_off
                slot_writes.append(nxt_code); long_writes.append((long_off, w_))
                nxt_code += 1; long_off += w_
    D = nxt_code
    ev.update(bands_max=nband, D=D, long_dict_bytes=long_off, short_max=int(((bwl > 1) & (bwl <= 16)).sum()),
              long_max=int((bwl > 16).sum()), long_distinct=len(seen))
    SLOTS, WIDTHS, LONG = BUF + 0x80000, BUF + 0xC0000, BUF + 0x100000
    # seal stream in seal order: arena read, tape word read, band store, slot store / long append
    sl, ss, sw = [], [], []
    li = iter(long_writes); si = 0
    slot_set = set(slot_writes)
    sw_tape = rng.integers(0, max(int(tape_off), 1), size=nband)
    sw_node = rng.integers(0, max(N0, 1), size=nband)
    for q, bi in enumerate(border):
        sl.append((ARENA + 16 * int(sw_node[q])) >> 6); ss.append(SID["arena"]); sw.append(0)
        sl.append((TAPE + int(sw_tape[q])) >> 6); ss.append(SID["tape"]); sw.append(0)
        sl.append((BANDS + 8 * q) >> 6); ss.append(SID["seal_w"]); sw.append(1)
        c = int(code_b[bi])
        if c >= 256 and c in slot_set:
            slot_set.discard(c)
            sl.append((SLOTS + 16 * c) >> 6); ss.append(SID["seal_slot"]); sw.append(1)
            sl.append((WIDTHS + c) >> 6); ss.append(SID["seal_slot"]); sw.append(1)
            if int(bwl[bi]) > 16:
                o, w_ = next(li)
                for ad in range((LONG + o) >> 6, ((LONG + o + w_ - 1) >> 6) + 1):
                    sl.append(ad); ss.append(SID["seal_long"]); sw.append(1)
    plan.span("seal_slot", SLOTS, 16 * 256, True)
    plan.add_mixed(np.array(sl, np.int64), np.array(ss, np.uint64), np.array(sw, np.uint64))

    # ---- wiring: targets in (L[y], row) order
    pos_in_tour = np.empty(m, np.int64); pos_in_tour[rank[rows]] = np.arange(m)
    tour_rank = rank[rows]                               # R-rank at each tour position
    pred_rank = np.roll(tour_rank, 1)                    # predecessor of tour position j
    y_rank = np.arange(m)                                # targets by R-rank (row order)
    Ly = L[srt].astype(np.int64)
    order = np.argsort(Ly, kind="stable")
    src = pred_rank[pos_in_tour[y_rank[order]]]
    ql = (RLE + 2 * slot_of[srt[order]]) >> 6
    el_ = (EDGES + 4 * src) >> 6
    keep_q = np.ones(m, bool); keep_q[1:] = ql[1:] != ql[:-1]
    keep_e = np.ones(m, bool); keep_e[1:] = el_[1:] != el_[:-1]
    # band reads at band starts in seal order (each band's first target)
    bfirst = np.zeros(m, bool)
    bs_rank = bstart[border]                             # source R-rank of each band's first row, seal order
    is_bstart = np.zeros(m, bool); is_bstart[bstart] = True
    bfirst = is_bstart[src]
    bseq = np.cumsum(bfirst) - 1
    bl_ = (BANDS + 8 * np.maximum(bseq, 0)) >> 6
    keep_b = bfirst.copy(); keep_b[1:] &= bl_[1:] != bl_[:-1]
    L3 = np.stack([bl_, ql, el_], 1); K3 = np.stack([keep_b, keep_q, keep_e], 1)
    S3 = np.broadcast_to(np.array([SID["wire_band"], SID["q_read"], SID["wire_e"]], np.uint64), (m, 3))
    W3 = np.broadcast_to(np.array([0, 0, 1], np.uint64), (m, 3))
    plan.add_mixed(L3[K3], S3[K3], W3[K3])
    ev["wire_lines_e"] = int(keep_e.sum())

    # ---- chase
    code_r = code_b[band_id]                             # code per R-rank (source)
    root = int(rank[p])
    at = (root + (np.arange(NSEG) * m) // NSEG) % m
    anc_pos = np.sort(pos_in_tour[at])
    assert anc_pos[0] == 0
    seg_of_anchor = {int(pos_in_tour[at[i]]): i for i in range(NSEG)}
    seg_start = np.array([int(pos_in_tour[at[i]]) for i in range(NSEG)])
    nxt_anchor = {int(anc_pos[k]): int(anc_pos[(k + 1) % NSEG]) for k in range(NSEG)}
    seg_len = np.array([((nxt_anchor[int(s)] - int(s)) % m) or m for s in seg_start])
    plan.add("anchor", EDGES + 4 * at, True, collapse=False)
    max_pages = m // 256 + NSEG + 2
    PRE_END = BUF + max_pages * 512
    owner = list(range(LANES)); nxt_seg = LANES
    last_sent = [0] * LANES
    done_hops = np.zeros(NSEG, np.int64)                # hops done per segment
    tail_len = np.zeros(NSEG, np.int64); seg_pages = [[] for _ in range(NSEG)]
    num_pages = 0; complete = 0; rounds = 0; turns = 0
    cl, cs, cw = [], [], []
    while complete < NSEG:
        rounds += 1
        addr = np.empty((QUANTUM, LANES), np.int64)
        lens = [0] * LANES
        for lane in range(LANES):
            sg = owner[lane]
            if sg is None:
                addr[:, lane] = last_sent[lane]
                continue
            s0 = int(seg_start[sg]); h0 = int(done_hops[sg]); Lg = int(seg_len[sg])
            k = min(QUANTUM, Lg - h0)
            posn = (s0 + h0 + 1 + np.arange(k)) % m       # loads: rows after the current one
            addr[:k, lane] = tour_rank[posn]
            sent = tour_rank[(s0 + Lg) % m]
            if k < QUANTUM:
                addr[k:, lane] = sent
            lens[lane] = k
            last_sent[lane] = sent
        turns += QUANTUM * LANES
        cl.append((EDGES + 4 * addr.reshape(-1)) >> 6); cs.append(np.full(QUANTUM * LANES, SID["chase"], np.uint64))
        cw.append(np.zeros(QUANTUM * LANES, np.uint64))
        pl = []
        for lane in range(LANES):
            sg = owner[lane]
            if sg is None:
                continue
            k = lens[lane]
            if not seg_pages[sg] or tail_len[sg] == 256:
                seg_pages[sg].append(num_pages); num_pages += 1; tail_len[sg] = 0
            pg = seg_pages[sg][-1]
            base = PRE_END - (pg + 1) * 512 + 2 * int(tail_len[sg])
            for ad in range(base >> 6, ((base + 2 * k - 1) >> 6) + 1):
                pl.append(ad)
            tail_len[sg] += k; done_hops[sg] += k
            if done_hops[sg] == seg_len[sg]:
                complete += 1
                if nxt_seg < NSEG:
                    owner[lane] = nxt_seg; nxt_seg += 1
                else:
                    owner[lane] = None
        cl.append(np.array(pl, np.int64)); cs.append(np.full(len(pl), SID["page_w"], np.uint64))
        cw.append(np.ones(len(pl), np.uint64))
    plan.add_mixed(np.concatenate(cl), np.concatenate(cs), np.concatenate(cw))
    plan.add("anchor", EDGES + 4 * at, True, collapse=False)
    ev.update(rounds=rounds, turns=turns, pages=num_pages, max_pages=max_pages)

    # ---- emit (finish): segments in tour order, pages in chain order
    seg_by_pos = np.searchsorted(np.sort(seg_start), np.arange(m), side="right") - 1
    order_seg = np.argsort(seg_start)
    sstart_sorted = np.sort(seg_start)
    seg_id = order_seg[seg_by_pos]                       # segment of each tour position
    off = np.arange(m) - sstart_sorted[seg_by_pos]       # code index within segment
    pg_tab = np.full((NSEG, max(len(x) for x in seg_pages)), -1, np.int64)
    for i, ps in enumerate(seg_pages):
        pg_tab[i, :len(ps)] = ps
    pid = pg_tab[seg_id, off // 256]
    assert (pid >= 0).all()
    page_addr = PRE_END - (pid + 1) * 512 + 2 * (off % 256)
    code_t = code_r[tour_rank]                           # code at each tour position
    wl_t = wl                                            # word length at each tour position
    is_long = wl_t > 16
    outpos = np.concatenate(([0], np.cumsum(wl_t)[:-1]))
    lstart = long_start[band_id[tour_rank]]
    # per code: page, widths, slots, [long lines], [out lines]; out lines: lines first reached by this code
    out_first = OUT + outpos
    out_lines_end = (OUT + outpos + wl_t - 1) >> 6
    prev_end = np.concatenate(([((OUT) >> 6) - 1], out_lines_end[:-1]))
    n_out = out_lines_end - prev_end                     # new output lines opened by this code (>= 0)
    nlong = np.where(is_long, ((LONG + lstart + wl_t - 1) >> 6) - ((LONG + lstart) >> 6) + 1, 0)
    per = 3 + nlong + n_out
    tot = int(per.sum())
    lines = np.empty(tot, np.int64); sid = np.empty(tot, np.uint64); wrt = np.zeros(tot, np.uint64)
    base = np.concatenate(([0], np.cumsum(per)[:-1]))
    lines[base] = page_addr >> 6; sid[base] = SID["page_r"]
    lines[base + 1] = (WIDTHS + code_t) >> 6; sid[base + 1] = SID["widths"]
    lines[base + 2] = (SLOTS + 16 * code_t) >> 6; sid[base + 2] = SID["slots"]
    # long lines
    li_idx = np.flatnonzero(nlong > 0)
    if len(li_idx):
        k = nlong[li_idx]
        rep = np.repeat(li_idx, k)
        within = np.arange(int(k.sum())) - np.repeat(np.concatenate(([0], np.cumsum(k)[:-1])), k)
        pos = np.repeat(base[li_idx] + 3, k) + within
        lines[pos] = ((LONG + lstart[rep]) >> 6) + within; sid[pos] = SID["long_r"]
    oi = np.flatnonzero(n_out > 0)
    k = n_out[oi]
    rep = np.repeat(oi, k)
    within = np.arange(int(k.sum())) - np.repeat(np.concatenate(([0], np.cumsum(k)[:-1])), k)
    pos = np.repeat(base[oi] + 3 + nlong[oi], k) + within
    lines[pos] = prev_end[rep] + 1 + within; sid[pos] = SID["out"]; wrt[pos] = 1
    keep = np.ones(tot, bool)
    for s_ in ("page_r",):
        msk = sid == SID[s_]
        ix = np.flatnonzero(msk)
        dup = np.zeros(len(ix), bool); dup[1:] = lines[ix[1:]] == lines[ix[:-1]]
        keep[ix[dup]] = False
    # CRC re-read of each completed 32 KiB tile, inserted after the code that completes it
    lines, sid, wrt = lines[keep], sid[keep], wrt[keep]
    out_ix = np.flatnonzero(sid == SID["out"])
    tile_done = np.flatnonzero(((lines[out_ix] - (OUT >> 6) + 1) % 512) == 0)
    pieces_l, pieces_s, pieces_w = [], [], []
    prev = 0
    for td in tile_done:
        cut = out_ix[td] + 1
        pieces_l.append(lines[prev:cut]); pieces_s.append(sid[prev:cut]); pieces_w.append(wrt[prev:cut])
        tl = lines[out_ix[td]] - 511 + np.arange(512)
        pieces_l.append(tl); pieces_s.append(np.full(512, SID["crc"], np.uint64)); pieces_w.append(np.zeros(512, np.uint64))
        prev = cut
    pieces_l.append(lines[prev:]); pieces_s.append(sid[prev:]); pieces_w.append(wrt[prev:])
    fin.add_mixed(np.concatenate(pieces_l), np.concatenate(pieces_s), np.concatenate(pieces_w))
    ev.update(long_visits=int(is_long.sum()), out_bytes=int(wl_t.sum()), out_lines=int(n_out.sum()),
              long_lines=int(nlong.sum()))
    return plan.build(), fin.build(), ev

