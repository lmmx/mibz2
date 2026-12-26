"""Wave 1b: exact UUID/SHA-1 classification, LCP & multiplicity anatomy, cache-residency
distribution, and per-stage literal-visit cost attribution on x1 TRAIN and distinct DEV.
"""
import math
import os
import re
import sys
from collections import Counter
from multiprocessing import Pool

import numpy as np

SCR = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/uc"
os.environ.setdefault("UC_DATA", f"{SCR}/data")
sys.path.insert(0, f"{SCR}/tools")
import blocks as B  # noqa: E402

# Statement GUID pattern: optional digit prefix + '$' + 8-4-4-4-12 hex UUID
STMT_UUID_RE = re.compile(rb"^[0-9]*\$[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
UUID36_RE = re.compile(rb"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
SHA1_40_RE = re.compile(rb"^[0-9a-fA-F]{40}$")
HEX_RE = re.compile(rb"^[0-9a-fA-F]+$")
HEX_DASH_DOLLAR_RE = re.compile(rb"^[0-9a-fA-F\-\$]+$")
DIG_RE = re.compile(rb"^[0-9]+$")


def ent(counts):
    tot = sum(counts)
    if tot == 0:
        return 0.0
    return -sum((c / tot) * math.log2(c / tot) for c in counts if c > 0)


def one_block(args):
    sset, i = args
    b = B.load(i, sset)
    n = b.n
    L = b.L
    T = b.T
    lcp = b.lcp
    sa = b.sa
    st, ln, sym = b.runs()
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    F_tour = T[t]
    lit_mask = lens == 1
    ft_bytes = F_tour.tobytes()

    # Literal streaks
    edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_mask.astype(np.int8), [0]))))
    s_starts = edges[::2]
    s_ends = edges[1::2]
    s_lens = s_ends - s_starts

    cats = Counter()
    cat_visits = Counter()
    # Repeat tracking per category
    seen = {k: Counter() for k in ("stmt_uuid", "uuid36", "sha1_40", "other_hex_33+", "digits_all", "prose_33+", "hex_lt33", "other_lt33")}

    # Track exact entropy inside stmt_uuid and sha1_40
    sha1_pos = [Counter() for _ in range(40)]
    sha1_uniq_pos = [Counter() for _ in range(40)]
    uuid_suffix_pos = [Counter() for _ in range(36)]
    uuid_uniq_suffix_pos = [Counter() for _ in range(36)]
    stmt_prefix_lens = Counter()

    # Mark each literal visit with its category (for LCP / multiplicity breakdown)
    visit_cat = np.zeros(m, dtype=np.int8)  # 0=nonlit, 1=stmt_uuid, 2=uuid36, 3=sha1_40, 4=other_hex_33+, 5=digits, 6=hex_lt33, 7=prose_33+, 8=other_lt33
    cat_id_map = {
        "stmt_uuid": 1, "uuid36": 2, "sha1_40": 3, "other_hex_33+": 4,
        "digits_all": 5, "hex_lt33": 6, "prose_33+": 7, "other_lt33": 8,
    }

    for a, c in zip(s_starts.tolist(), s_ends.tolist()):
        s = ft_bytes[a:c]
        ln_s = c - a
        if STMT_UUID_RE.match(s):
            cat = "stmt_uuid"
            di = s.index(b"$")
            stmt_prefix_lens[di] += 1
            tail = s[di + 1:]
            for j, ch in enumerate(tail):
                uuid_suffix_pos[j][ch] += 1
        elif UUID36_RE.match(s):
            cat = "uuid36"
            for j, ch in enumerate(s):
                uuid_suffix_pos[j][ch] += 1
        elif SHA1_40_RE.match(s):
            cat = "sha1_40"
            for j, ch in enumerate(s):
                sha1_pos[j][ch] += 1
        elif ln_s >= 33 and HEX_DASH_DOLLAR_RE.match(s):
            cat = "other_hex_33+"
        elif DIG_RE.match(s):
            cat = "digits_all"
        elif ln_s >= 33:
            cat = "prose_33+"
        elif HEX_DASH_DOLLAR_RE.match(s):
            cat = "hex_lt33"
        else:
            cat = "other_lt33"
        cats[cat] += 1
        cat_visits[cat] += ln_s
        seen[cat][s] += 1
        visit_cat[a:c] = cat_id_map[cat]

    # Unique vs repeated visits per category
    uniq_visits = {}
    rep_visits = {}
    uniq_streaks = {}
    for cat, ctr in seen.items():
        uniq_visits[cat] = sum(len(k) for k in ctr)
        rep_visits[cat] = sum(len(k) * (v - 1) for k, v in ctr.items())
        uniq_streaks[cat] = len(ctr)
        if cat == "sha1_40":
            for k in ctr:
                for j, ch in enumerate(k):
                    sha1_uniq_pos[j][ch] += 1
        elif cat == "stmt_uuid":
            for k in ctr:
                tail = k[k.index(b"$") + 1:]
                for j, ch in enumerate(tail):
                    uuid_uniq_suffix_pos[j][ch] += 1
        elif cat == "uuid36":
            for k in ctr:
                for j, ch in enumerate(k):
                    uuid_uniq_suffix_pos[j][ch] += 1

    # LCP anatomy: max(lcp[row], lcp[row+1]) measures longest shared prefix with ANY other row in the block!
    lcp_max_nbr = np.maximum(lcp, np.roll(lcp, -1))
    lcp_max_nbr[-1] = lcp[-1]
    lcp_tour = lcp_max_nbr[rows]  # exact longest context shared with a neighbor in sorted block

    # Histogram of lcp_tour: 0, 1, 2, 3, 4-7, 8-15, 16-31, 32-63, 64+
    lbins = [0, 1, 2, 3, 4, 8, 16, 32, 64, 10**9]
    def lhist(arr):
        out = np.zeros(len(lbins) - 1, dtype=np.int64)
        for j in range(len(lbins) - 1):
            out[j] = int(((arr >= lbins[j]) & (arr < lbins[j + 1])).sum())
        return out

    vclass = np.zeros(m, dtype=np.int8)
    vclass[(lens >= 2) & (lens <= 16)] = 1
    vclass[lens > 16] = 2
    lcp_by_vc = np.stack([lhist(lcp_tour[vclass == k]) for k in range(3)])
    lcp_stmt_uuid = lhist(lcp_tour[visit_cat == 1])
    lcp_sha1 = lhist(lcp_tour[visit_cat == 3])
    lcp_sha1_rep_mask = np.zeros(m, bool)
    for a, c in zip(s_starts.tolist(), s_ends.tolist()):
        s = ft_bytes[a:c]
        if visit_cat[a] == 3 and seen["sha1_40"][s] > 1:
            lcp_sha1_rep_mask[a:c] = True
    lcp_sha1_rep = lhist(lcp_tour[lcp_sha1_rep_mask])
    lcp_sha1_uniq = lhist(lcp_tour[(visit_cat == 3) & ~lcp_sha1_rep_mask])

    # OutQ16 & links residency per block
    thin_cnt = int((ln <= 16).sum())
    nonlit_m = int((vclass > 0).sum())
    lit_m = int((vclass == 0).sum())
    # Exact OutQ16 payload (2B/m) + links (4B/m) + tape (2B/m)
    outq_payload_kib = 2.0 * m / 1024.0
    links_kib = 4.0 * m / 1024.0
    # Links size if only non-lit rows were kept
    links_nonlit_kib = 4.0 * nonlit_m / 1024.0
    # Tape size if literal codes were 1 byte instead of 2 bytes (plus 1b/code tag)
    tape_compact_kib = (1.0 * lit_m + 2.0 * nonlit_m + m / 8.0) / 1024.0

    # Exact thin-run multiplicity for literal rows in L (sum of widths across rows):
    # Wait: how many rows of a repeated sha1_40 (rep >= 2) have lcp_tour >= 16?
    # Also compute exact fraction of ALL visits that are literal visits belonging to a substring
    # occurring ONLY ONCE with lcp_tour <= 3 (literally random/unique 4-gram context!)
    lit_lcp_le3 = int((lit_mask & (lcp_tour <= 3)).sum())
    lit_lcp_le4 = int((lit_mask & (lcp_tour <= 4)).sum())
    lit_lcp_ge8 = int((lit_mask & (lcp_tour >= 8)).sum())
    lit_lcp_ge16 = int((lit_mask & (lcp_tour >= 16)).sum())
    all_lcp_le3 = int((lcp_tour <= 3).sum())

    # Check exact F-bucket sizes for literal vs nonlit rows
    F_lit_cnt = np.bincount(F_tour[lit_mask], minlength=256)
    # Number of distinct literal F-bytes covering 90% / 95%
    order_f = np.sort(F_lit_cnt)[::-1]
    cs_f = np.cumsum(order_f) / max(1, lit_m)
    k90 = int(np.searchsorted(cs_f, 0.90) + 1)
    k95 = int(np.searchsorted(cs_f, 0.95) + 1)

    # Check exact L-bucket count for literal rows: how many distinct L[x] bytes cover 90% / 95%
    # AND exact: within the 17 bytes '0'-'9','a'-'f','A'-'F','-' what is Thin[b] vs total m?
    # Wait: check exact F[x] in stmt_uuid / sha1_40: how many visits are purely in F in top-17 bytes
    # AND what fraction of ALL m visits are in the 4-bit random core (unique sha1 + stmt_uuid)?
    # Check thin-run count: how many thin runs have their L-row inside a literal visit vs nonlit?
    run_w = np.repeat(ln, ln)
    # Check how many literal visits are in width==1 thin runs AND lcp_tour <= 3
    lit_w1_lcp3 = int((lit_mask & (run_w[rows] == 1) & (lcp_tour <= 3)).sum())

    return dict(
        id=i, n=n, m=m, lit=lit_m, nonlit=nonlit_m,
        cats=cats, cat_visits=cat_visits,
        uniq_visits=uniq_visits, rep_visits=rep_visits, uniq_streaks=uniq_streaks,
        sha1_pos=sha1_pos, sha1_uniq_pos=sha1_uniq_pos,
        uuid_suffix_pos=uuid_suffix_pos, uuid_uniq_suffix_pos=uuid_uniq_suffix_pos,
        stmt_prefix_lens=stmt_prefix_lens,
        lcp_by_vc=lcp_by_vc, lcp_stmt_uuid=lcp_stmt_uuid,
        lcp_sha1=lcp_sha1, lcp_sha1_rep=lcp_sha1_rep, lcp_sha1_uniq=lcp_sha1_uniq,
        outq_payload_kib=outq_payload_kib, links_kib=links_kib,
        links_nonlit_kib=links_nonlit_kib, tape_compact_kib=tape_compact_kib,
        lit_lcp_le3=lit_lcp_le3, lit_lcp_le4=lit_lcp_le4, lit_lcp_ge8=lit_lcp_ge8, lit_lcp_ge16=lit_lcp_ge16,
        all_lcp_le3=all_lcp_le3, lit_w1_lcp3=lit_w1_lcp3,
        k90=k90, k95=k95,
    )


def summarize(sset, ids):
    with Pool(4) as p:
        res = list(p.map(one_block, [(sset, i) for i in ids]))

    N = sum(r["n"] for r in res)
    M = sum(r["m"] for r in res)
    LIT = sum(r["lit"] for r in res)
    nb = len(res)

    cats = Counter()
    cat_v = Counter()
    uniq_v = Counter()
    rep_v = Counter()
    uniq_s = Counter()
    sha1_p = [Counter() for _ in range(40)]
    sha1_up = [Counter() for _ in range(40)]
    uuid_p = [Counter() for _ in range(36)]
    uuid_up = [Counter() for _ in range(36)]
    for r in res:
        cats.update(r["cats"])
        cat_v.update(r["cat_visits"])
        for k, v in r["uniq_visits"].items():
            uniq_v[k] += v
        for k, v in r["rep_visits"].items():
            rep_v[k] += v
        for k, v in r["uniq_streaks"].items():
            uniq_s[k] += v
        for j in range(40):
            sha1_p[j].update(r["sha1_pos"][j])
            sha1_up[j].update(r["sha1_uniq_pos"][j])
        for j in range(36):
            uuid_p[j].update(r["uuid_suffix_pos"][j])
            uuid_up[j].update(r["uuid_uniq_suffix_pos"][j])

    print(f"============================================================")
    print(f"LIMITS & ANATOMY: {sset} ({nb} blocks, TRAIN/DEV ONLY)")
    print(f"============================================================")
    print(f"n={N:,}  m={M:,}  lit={LIT:,} ({100*LIT/M:.2f}% of m)")
    print("\n--- Exact literal streak classification (with repetition split) ---")
    for k, v in sorted(cat_v.items(), key=lambda kv: -kv[1]):
        uv = uniq_v[k]
        rv = rep_v[k]
        print(f"  {k:15s}: {cats[k]:8,} streaks ({uniq_s[k]:7,} uniq) | {v:10,} visits ({100*v/LIT:5.2f}% lit, {100*v/M:5.2f}% m) | uniq={100*uv/v:5.1f}% rep={100*rv/v:5.1f}%")

    # Entropy of unique SHA-1 and unique UUID suffix
    if uniq_s["sha1_40"] > 0:
        e_all = [ent(sha1_p[j].values()) for j in range(40)]
        e_uniq = [ent(sha1_up[j].values()) for j in range(40)]
        print(f"\n--- SHA-1 40-hex entropy (bits/char) ---")
        print(f"  all  (mean {sum(e_all)/40:.3f}, sum {sum(e_all):.1f}/320 b): min={min(e_all):.2f} max={max(e_all):.2f}")
        print(f"  uniq (mean {sum(e_uniq)/40:.3f}, sum {sum(e_uniq):.1f}/320 b): min={min(e_uniq):.2f} max={max(e_uniq):.2f}")
    if uniq_s["stmt_uuid"] + uniq_s["uuid36"] > 0:
        e_all = [ent(uuid_p[j].values()) for j in range(36)]
        e_uniq = [ent(uuid_up[j].values()) for j in range(36)]
        print(f"\n--- UUID 36-char suffix entropy (bits/char) ---")
        print(f"  all  (sum {sum(e_all):.1f}/288 b): " + " ".join(f"{e:.1f}" for e in e_all))
        print(f"  uniq (sum {sum(e_uniq):.1f}/288 b): " + " ".join(f"{e:.1f}" for e in e_uniq))

    print("\n--- LCP max-neighbor context length (oracle: longest shared prefix in block) ---")
    lbls = ["0", "1", "2", "3", "4-7", "8-15", "16-31", "32-63", "64+"]
    lvc = sum(r["lcp_by_vc"] for r in res)
    for k, nm in enumerate(["lit(1B)", "short(2-16)", "long(>16)"]):
        tot = lvc[k].sum()
        print(f"  {nm:12s}: " + " ".join(f"{lbls[j]}:{100*lvc[k,j]/tot:4.1f}%" for j in range(9)))
    for nm, key in [("stmt_uuid", "lcp_stmt_uuid"), ("sha1_all", "lcp_sha1"), ("sha1_uniq", "lcp_sha1_uniq"), ("sha1_rep", "lcp_sha1_rep")]:
        h = sum(r[key] for r in res)
        tot = max(1, h.sum())
        print(f"  {nm:12s}: " + " ".join(f"{lbls[j]}:{100*h[j]/tot:4.1f}%" for j in range(9)))

    l3 = sum(r["lit_lcp_le3"] for r in res)
    l4 = sum(r["lit_lcp_le4"] for r in res)
    l8 = sum(r["lit_lcp_ge8"] for r in res)
    l16 = sum(r["lit_lcp_ge16"] for r in res)
    lw13 = sum(r["lit_w1_lcp3"] for r in res)
    print(f"\n  lit with lcp<=3: {l3:,} ({100*l3/LIT:.2f}% of lit, {100*l3/M:.2f}% of ALL m)  [and w=1: {lw13:,}, {100*lw13/LIT:.2f}% of lit]")
    print(f"  lit with lcp<=4: {l4:,} ({100*l4/LIT:.2f}% of lit, {100*l4/M:.2f}% of ALL m)")
    print(f"  lit with lcp>=8: {l8:,} ({100*l8/LIT:.2f}% of lit, {100*l8/M:.2f}% of ALL m)")
    print(f"  lit with lcp>=16:{l16:,} ({100*l16/LIT:.2f}% of lit, {100*l16/M:.2f}% of ALL m)")

    print("\n--- Per-block physical structure residency (KiB; L2 = 256 KiB) ---")
    for label, key in [
        ("OutQ16 payload (2m B)", "outq_payload_kib"),
        ("links (4m B)", "links_kib"),
        ("links nonlit-only (4*m_nl B)", "links_nonlit_kib"),
        ("compact tape (lit=1B, nl=2B+1b)", "tape_compact_kib"),
    ]:
        vals = sorted(r[key] for r in res)
        fit256 = sum(v <= 256 for v in vals)
        print(f"  {label:32s}: mean={sum(vals)/nb:6.1f}  p50={vals[nb//2]:6.1f}  p90={vals[int(0.9*nb)]:6.1f}  max={vals[-1]:6.1f}  <=256KiB: {fit256}/{nb}")

    k90 = [r["k90"] for r in res]
    k95 = [r["k95"] for r in res]
    print(f"  Distinct F-bytes covering 90% of lit: mean={sum(k90)/nb:.1f}, min={min(k90)}, max={max(k90)}")
    print(f"  Distinct F-bytes covering 95% of lit: mean={sum(k95)/nb:.1f}, min={min(k95)}, max={max(k95)}")
    print()


if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        tr, _ = B.split(sset)
        summarize(sset, tr)
