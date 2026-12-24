"""R4 feasibility-envelope: fresh-block counts for the envelope (ANALYSIS ORACLES sa, lcp, T used for counting only).

Per block (one JSON line):
  C1  event counts of Open's shape: n, r, records, m, thin runs, strips (p split), visit classes (literal / inline
      <= 16 / long > 16), identifier-streak literal visits (streaks >= 32 in tour order, census-tour 2.2), thin-run
      record share per visit class (1/w per retained row), long-visit bytes; checked against manifest/block-costs.
  C2  LZ77 (census-text ct.lpf + ct.greedy, exact linear self-referential parse): z; phrase-length classes and
      source text-distance classes (the copy consumer's mix); phrases that START inside identifier-streak bytes and
      phrases that MEET identifier bytes; identifier bytes covered by phrases >= 8 B.
Usage: python3 counts.py ID... > counts.jsonl      (<= 8 blocks, ~10 s each)
"""
import csv
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

CAP = 127      # src/runs.rs record cut
LIMIT = 16

costs = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for row in csv.DictReader(f, delimiter="\t"):
        costs[int(row["block"])] = row
man = {x["id"]: x for x in B.manifest()}


def streaks(flag):
    """maximal runs of True in a 1-D bool array: (start, length)"""
    d = np.diff(np.concatenate(([0], flag.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


for bid in map(int, sys.argv[1:]):
    b = B.load(bid)
    n, p = b.n, b.p
    st, ln, by = b.runs()
    r = len(st)
    mask = b.open_retained(LIMIT)
    m = int(mask.sum())
    rows, t, lens = b.tour(mask)          # tour order: rows, times, return-word lengths
    assert t[0] == 0 and rows[0] == p
    lit = lens == 1
    inl = (lens >= 2) & (lens <= 16)
    lng = lens > 16
    # identifier streaks: maximal literal streaks of length >= 32 in tour order
    s0, sl = streaks(lit)
    ident = np.zeros(m, bool)
    for a, l in zip(s0[sl >= 32], sl[sl >= 32]):
        ident[a:a + l] = True
    cls = np.where(ident, 0, np.where(lit, 1, np.where(inl, 2, 3)))   # 0 ident-lit, 1 other-lit, 2 inline, 3 long
    # thin-run record share per visit (1/w per retained row of a thin run)
    vis_of_row = np.full(n, -1, np.int64)
    vis_of_row[rows] = np.arange(m)
    thin = ln <= LIMIT
    w_row = np.repeat(np.where(thin, ln, 0), ln)          # width of the thin run holding each row (0 = thick)
    share = np.zeros(m)
    tr = np.flatnonzero(w_row > 0)
    share[vis_of_row[tr]] = 1.0 / w_row[tr]
    # thick strips, primary split (Open splits a thick run at p): records = ceil(piece/127) per piece
    thick_w = ln[~thin]
    thick_st = st[~thin]
    pin = np.flatnonzero((thick_st <= p) & (p < thick_st + thick_w))
    pieces = list(thick_w)
    if len(pin):
        k = pin[0]
        a = p - thick_st[k]
        bb = thick_w[k] - a - 1
        pieces[k] = 0
        pieces += [x for x in (a, bb) if x > 0]
    pieces = np.array([x for x in pieces if x > 0], np.int64)
    strips = len(pieces)
    records_est = int(thin.sum()) + int(np.ceil(pieces / CAP).sum())
    # ---- C2 LZ77
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    ps, pl = ct.greedy(LPF)
    z = len(ps)
    copy = LPF[ps] > 0
    tdist = np.where(copy, ps - SRC[ps], 0)
    ident_byte = np.zeros(n, bool)
    ident_byte[t[ident]] = True                          # a literal visit at time t emits byte t
    ps_in_ident = ident_byte[ps]
    # phrases meeting identifier bytes: prefix count over [ps, ps+pl)
    cs = np.concatenate(([0], np.cumsum(ident_byte)))
    meet = (cs[ps + pl] - cs[ps]) > 0
    big8 = pl >= 8
    cover8 = np.zeros(n + 1, np.int64)
    np.add.at(cover8, ps[big8], 1)
    np.add.at(cover8, ps[big8] + pl[big8], -1)
    in8 = np.cumsum(cover8)[:n] > 0
    lclass = np.digitize(pl, [17, 33, 65])               # 0: <=16, 1: 17-32, 2: 33-64, 3: >64
    dclass = np.where(~copy, -1, np.digitize(tdist, [32 * 1024 + 1, 256 * 1024 + 1]))  # 0 L1, 1 L2, 2 beyond
    c = costs[bid]
    rec = dict(
        id=bid, n=n, r=r, r_manifest=man[bid]["runs"], records_manifest=man[bid]["records"], records_est=records_est,
        m=m, m_costs=int(c["m"]), strips=strips, strips_costs=int(c["strips"]), thin_runs=int(thin.sum()),
        steps_costs=int(c["steps"]), bands_costs=int(c["bands"]), long_spells_costs=int(c["long_spells"]),
        visits_by_class=[int((cls == k).sum()) for k in range(4)],
        bytes_by_class=[int(lens[cls == k].sum()) for k in range(4)],
        thin_share_by_class=[float(share[cls == k].sum()) for k in range(4)],
        lit_streaks=int(len(s0)), ident_streaks=int((sl >= 32).sum()),
        z=z, z_copies=int(copy.sum()), z_by_len=[int((lclass == k).sum()) for k in range(4)],
        z_copy_by_dist=[int((dclass == k).sum()) for k in range(3)],
        z_bytes_by_len=[int(pl[lclass == k].sum()) for k in range(4)],
        ident_bytes=int(ident_byte.sum()), z_start_in_ident=int(ps_in_ident.sum()),
        z_start_in_ident_bytes=int(pl[ps_in_ident].sum()), z_meet_ident=int(meet.sum()),
        ident_bytes_in_ge8=int((ident_byte & in8).sum()),
        z_start_in_ident_by_len=[int((ps_in_ident & (lclass == k)).sum()) for k in range(4)],
    )
    print(json.dumps(rec), flush=True)
