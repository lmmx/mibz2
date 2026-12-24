"""Independent recount for the R4 feasibility-envelope check (checker's own code; does NOT import counts.py or ct.py).

Per block (one JSON line):
  - Open's event shape from L, p alone: r, thin runs, records (127-cut, primary split), strips (primary split),
    m (thin rows + primary) -> compared with manifest.tsv and cost-map block-costs.tsv.
  - Tour by an explicit psi walk from p over psi = stable argsort(L) (no sa): single-cycle check (periodicity),
    decoded bytes F[x_t] == T, retained visit times, return-word lengths, visit classes, long visits.
  - RLE1 frames by the decoder state machine on T, n' (post-RLE1 bytes) vs block-costs out_bytes, and the bzip2
    CRC-32 (MSB-first) of the expanded bytes vs the stored block CRC.
  - LZ77 (self-referential, copy-or-fresh-letter, linear text) by stack PSV/NSV over sa in rank order and a
    sparse-table RMQ over lcp (ORACLES sa/lcp, counting only); z vs census-text lz_corpus; identifier-streak
    phrase shares (envelope C2), length classes.
Usage: python3 recount.py ID ... > recount.jsonl     (<= 4 blocks per call; ~15-25 s per block)
"""
import binascii
import csv
import glob
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT, CAP = 16, 127
costs = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for row in csv.DictReader(f, delimiter="\t"):
        costs[int(row["block"])] = row
man = {x["id"]: x for x in B.manifest()}
lzc = {}
for fn in glob.glob("/home/user/mibz2/research/inversion-discovery/map/census-text/results/lz_corpus.*.tsv"):
    with open(fn) as f:
        for row in csv.DictReader(f, delimiter="\t"):
            lzc[int(row["id"])] = row

REV8 = np.array([int(f"{i:08b}"[::-1], 2) for i in range(256)], np.uint8)


def rev32(x):
    return int(f"{x:032b}"[::-1], 2)


def crc_bzip2(arr):
    """CRC-32/BZIP2 (poly 0x04C11DB7, MSB-first, init/xorout 0xFFFFFFFF) via the reflected zlib CRC on
    bit-reversed bytes, bit-reversed back."""
    return rev32(binascii.crc32(REV8[arr].tobytes()) & 0xFFFFFFFF)


assert crc_bzip2(np.frombuffer(b"123456789", np.uint8)) == 0xFC891918  # catalogue check value


def rle1_expand(T):
    n = len(T)
    eq4 = (T[:-3] == T[1:-2]) & (T[:-3] == T[2:-1]) & (T[:-3] == T[3:])
    cand = np.flatnonzero(eq4)
    frames = []
    i = 0
    ci = 0
    while True:
        while ci < len(cand) and cand[ci] < i:
            ci += 1
        if ci == len(cand):
            break
        j = int(cand[ci])
        if j + 4 >= n:
            raise ValueError("RLE1 overrun: run of 4 at block end without count byte")
        frames.append((j, int(T[j + 4])))
        i = j + 5
    segs, last = [], 0
    for j, k in frames:
        segs.append(T[last:j + 4])
        segs.append(np.full(k, T[j], np.uint8))
        last = j + 5
    segs.append(T[last:])
    return np.concatenate(segs), frames


def sparse(a):
    lv = [a]
    h = 1
    while 2 * h <= len(a):
        lv.append(np.minimum(lv[-1][:-h], lv[-1][h:]))
        h *= 2
    return lv


def rmq(lv, lo, hi):  # inclusive, lo <= hi
    ln = hi - lo + 1
    j = np.zeros(len(ln), np.int64)
    while True:
        up = (1 << (j + 1)) <= ln
        if not up.any():
            break
        j += up
    out = np.empty(len(lo), lv[0].dtype)
    for jj in np.unique(j):
        s = np.flatnonzero(j == jj)
        out[s] = np.minimum(lv[jj][lo[s]], lv[jj][hi[s] - (1 << jj) + 1])
    return out


def lz77(b):
    n = b.n
    a = b.sa.astype(np.int64).tolist()
    psv = [-1] * n
    st = []
    for k in range(n):
        v = a[k]
        while st and a[st[-1]] > v:
            st.pop()
        psv[k] = st[-1] if st else -1
        st.append(k)
    nsv = [-1] * n
    st = []
    for k in range(n - 1, -1, -1):
        v = a[k]
        while st and a[st[-1]] > v:
            st.pop()
        nsv[k] = st[-1] if st else -1
        st.append(k)
    psv = np.array(psv, np.int64)
    nsv = np.array(nsv, np.int64)
    lv = sparse(b.lcp.astype(np.int32))
    k = np.arange(n)
    l1 = np.zeros(n, np.int64)
    s = np.flatnonzero(psv >= 0)
    l1[s] = rmq(lv, psv[s] + 1, k[s])
    l2 = np.zeros(n, np.int64)
    s = np.flatnonzero(nsv >= 0)
    l2[s] = rmq(lv, k[s] + 1, nsv[s])
    lpf_rank = np.maximum(l1, l2)
    sa = b.sa.astype(np.int64)
    LPF = np.empty(n, np.int64)
    LPF[sa] = np.minimum(lpf_rank, n - sa)
    starts, lens = [], []
    i = 0
    LP = LPF.tolist()
    while i < n:
        l = LP[i] if LP[i] > 0 else 1
        starts.append(i)
        lens.append(l)
        i += l
    starts = np.array(starts, np.int64)
    lens = np.array(lens, np.int64)
    copy = LPF[starts] > 0
    # verify the first 500 copies byte-exactly against T with a brute-force earlier-occurrence test
    T = b.T
    bad = 0
    for s0, l0 in list(zip(starts[copy], lens[copy]))[:300]:
        pat = T[s0:s0 + l0].tobytes()
        hay = T[:s0 + l0 - 1].tobytes()
        if hay.find(pat) < 0:
            bad += 1
        elif s0 + l0 < len(T) and T[:s0 + l0].tobytes().find(T[s0:s0 + l0 + 1].tobytes()) >= 0:
            bad += 1  # not maximal: a longer earlier factor exists
    return starts, lens, copy, bad


for bid in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    L = b.L
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    r = len(st)
    thin = ln <= LIMIT
    # primary split of the thick run holding p (Open splits a thick run at p; p itself is the mark)
    thick_st, thick_w = st[~thin], ln[~thin]
    pieces = list(thick_w)
    k_in = np.flatnonzero((thick_st <= p) & (p < thick_st + thick_w))
    p_in_thick = len(k_in) > 0
    if p_in_thick:
        kk = int(k_in[0])
        a_ = p - int(thick_st[kk])
        b_ = int(thick_w[kk]) - a_ - 1
        pieces[kk] = 0
        pieces += [x for x in (a_, b_) if x > 0]
    pieces = np.array([x for x in pieces if x > 0], np.int64)
    strips = len(pieces)
    records = int(thin.sum()) + int(np.ceil(pieces / CAP).sum())
    records_nosplit = int(thin.sum()) + int(np.ceil(thick_w / CAP).sum())
    mask = np.repeat(thin, ln)
    mask[p] = True
    m = int(mask.sum())
    # ---- explicit psi walk from p (L only)
    psi = np.argsort(L, kind="stable")
    F = L[psi]
    psil = psi.tolist()
    maskl = mask.tolist()
    x = p
    rows = [0] * n
    times = []
    first_return = -1
    for t in range(n):
        rows[t] = x
        if maskl[x]:
            times.append(t)
        x = psil[x]
        if x == p and first_return < 0:
            first_return = t + 1
    rows = np.array(rows, np.int64)
    decode_ok = bool((F[rows] == b.T).all())
    single_cycle = first_return == n
    times = np.array(times, np.int64)
    lens_v = np.diff(np.append(times, n))
    lit = lens_v == 1
    # identifier streaks: maximal runs of literal visits of length >= 32 in tour order (linear, as census-tour)
    d = np.diff(np.concatenate(([0], lit.astype(np.int8), [0])))
    s0 = np.flatnonzero(d == 1)
    e0 = np.flatnonzero(d == -1)
    sl = e0 - s0
    ident = np.zeros(len(times), bool)
    for aa, ll in zip(s0[sl >= 32], sl[sl >= 32]):
        ident[aa:aa + ll] = True
    cls = np.where(ident, 0, np.where(lit, 1, np.where(lens_v <= 16, 2, 3)))
    # ---- RLE1 + CRC
    out, frames = rle1_expand(b.T)
    crc_ok = crc_bzip2(out) == b.crc
    # ---- LZ77 (own implementation)
    ps, pl, copy, bad = lz77(b)
    z = len(ps)
    ident_byte = np.zeros(n, bool)
    ident_byte[times[ident]] = True
    sin = ident_byte[ps]
    cs = np.concatenate(([0], np.cumsum(ident_byte)))
    meet = (cs[ps + pl] - cs[ps]) > 0
    cov8 = np.zeros(n + 1, np.int64)
    big = pl >= 8
    np.add.at(cov8, ps[big], 1)
    np.add.at(cov8, ps[big] + pl[big], -1)
    in8 = np.cumsum(cov8)[:n] > 0
    lcl = np.digitize(pl, [17, 33, 65])
    c = costs[bid]
    lz = lzc.get(bid, {})
    rec = dict(
        id=bid, n=n, p=p, r=r, r_manifest=man[bid]["runs"], records=records, records_nosplit=records_nosplit,
        records_manifest=man[bid]["records"], thin_runs=int(thin.sum()), strips=strips, strips_costs=int(c["strips"]),
        m=m, m_costs=int(c["m"]), p_in_thick=bool(p_in_thick), p_retained=bool(mask[p]),
        single_cycle=bool(single_cycle), max_lcp=int(b.lcp.max()), decode_ok=decode_ok,
        visits=int(len(times)), long_visits=int((lens_v > 16).sum()), long_costs=int(c["long_spells"]),
        visits_by_class=[int((cls == q).sum()) for q in range(4)], ident_bytes=int(ident_byte.sum()),
        rle1_frames=len(frames), rle1_costs=int(c["rle1_runs"]), n_out=int(len(out)), out_costs=int(c["out_bytes"]),
        crc_ok=bool(crc_ok),
        z=z, z_census=int(lz.get("z", -1)), z_copies=int(copy.sum()), lz_brute_bad=bad,
        z_by_len=[int((lcl == q).sum()) for q in range(4)],
        z_start_in_ident=int(sin.sum()), z_meet_ident=int(meet.sum()), ident_in_ge8=int((ident_byte & in8).sum()),
        z_start_in_ident_le16=int((sin & (lcl == 0)).sum()), secs=round(time.time() - t0, 1),
    )
    print(json.dumps(rec), flush=True)
