"""Deep dive into the bimodal len 33-64 literal streaks, exact byte/entropy bounds,
literal-bucket structure, and cache/representation costs on x1 TRAIN and distinct DEV.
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

UUID_RE = re.compile(rb"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
HEX_DASH_RE = re.compile(rb"^[0-9a-fA-F\-]+$")
HEX_RE = re.compile(rb"^[0-9a-fA-F]+$")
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
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    F_tour = T[t]
    L_tour = L[rows]
    lit_mask = lens == 1

    # Literal streaks
    edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_mask.astype(np.int8), [0]))))
    s_starts = edges[::2]
    s_ends = edges[1::2]
    s_lens = s_ends - s_starts
    ft_bytes = F_tour.tobytes()

    # Classify streaks by pattern
    cats = Counter()
    cat_visits = Counter()
    len33_64_hist = Counter()
    samples_33_64 = []
    samples_17_32 = []
    samples_5_16 = []
    samples_ctx = []
    # Also compute exact conditional byte positions inside UUID-shaped streaks
    uuid_pos_ent = [Counter() for _ in range(40)]
    uuid_count = 0
    uuid_visits = 0
    # Track exact predecessor/successor byte context for len 33-64
    prev_after_33_64 = Counter()

    # Check exact bytes of prev word (last 4 bytes) and next word (first 4 bytes) for len 33-64
    for a, c in zip(s_starts.tolist(), s_ends.tolist()):
        ln = c - a
        s = ft_bytes[a:c]
        if ln >= 33 and ln <= 64:
            len33_64_hist[ln] += 1
            if len(samples_33_64) < 5:
                pw_s = int(t[(a - 1) % m])
                pw_l = int(lens[(a - 1) % m])
                nw_s = int(t[c % m])
                nw_l = int(lens[c % m])
                pw = bytes(T[(pw_s + max(0, pw_l - 8)) % n : pw_s + pw_l]) if pw_s + pw_l <= n else b"?"
                nw = bytes(T[nw_s : min(n, nw_s + min(8, nw_l))])
                samples_33_64.append((ln, s, pw, nw))
            pw_last = bytes([T[(int(t[(a - 1) % m]) + int(lens[(a - 1) % m]) - 1) % n]])
            nw_first = bytes([T[int(t[c % m])]])
            prev_after_33_64[(pw_last, nw_first)] += 1
        elif 17 <= ln <= 32 and len(samples_17_32) < 3:
            samples_17_32.append((ln, s))
        elif 5 <= ln <= 16 and len(samples_5_16) < 3:
            samples_5_16.append((ln, s))

        # Check UUID substring inside s (e.g. exact 36-byte UUID or prefixed/suffixed)
        if UUID_RE.match(s):
            cat = "exact_uuid_36"
            uuid_count += 1
            uuid_visits += ln
            for p_i, ch in enumerate(s):
                uuid_pos_ent[p_i][ch] += 1
        elif len(s) >= 33 and HEX_DASH_RE.match(s) and s.count(b"-") == 4:
            cat = "uuid_like_hexdash4"
            uuid_count += 1
            uuid_visits += ln
            for p_i, ch in enumerate(s[:40]):
                uuid_pos_ent[p_i][ch] += 1
        elif len(s) >= 33 and HEX_DASH_RE.match(s):
            cat = "long_hexdash_33+"
        elif len(s) >= 33 and HEX_RE.match(s):
            cat = "long_hex_33+"
        elif len(s) >= 33:
            cat = "long_other_33+"
        elif DIG_RE.match(s):
            cat = "pure_digits_<33"
        elif HEX_DASH_RE.match(s):
            cat = "hexdash_<33"
        else:
            cat = "other_<33"
        cats[cat] += 1
        cat_visits[cat] += ln

    # Check exact information-theoretic link size:
    # 1) sum_a thin[a] * log2(thin[a]) (if you knew F[x] and wanted queue_a index)
    # 2) sum_a |F_lit(a)| * log2(thin[a]) (only lit)
    # 3) exact BWT-order run-length entropy of L on retained rows
    srt = np.flatnonzero(mask)
    Ls = L[srt]
    l_cnts = np.bincount(Ls, minlength=256)
    bits_queue_idx = sum(int(c) * math.log2(int(c)) for c in l_cnts if c > 0)
    # Count exact monotone-band lower bound: sum_i log2(C(n_i, k_i)) for lit bands
    # How many bits to specify which rows of L are retained (thin runs) and which are in each F-bucket?
    # Compare with Open's 4B/row = 32*m bits, OutQ16 = 16*m bits, page tape = 16*m bits.
    # Also check: for ALL 33-64 streaks, how many are inside F-order literal bands that map to
    # DIFFERENT hex bytes (i.e. random permutation between hex buckets)?
    is_hexdash = np.zeros(256, bool)
    for ch in b"0123456789abcdefABCDEF-":
        is_hexdash[ch] = True
    hd_lit = int((lit_mask & is_hexdash[F_tour]).sum())
    # Transitions within hex+dash literals
    hd_both = lit_mask & is_hexdash[F_tour] & np.roll(lit_mask & is_hexdash[F_tour], -1)
    hd_trans = int(hd_both.sum())
    # Count exact (cur, next) pairs inside hd_both
    hd_pairs = (F_tour[hd_both].astype(np.int64) << 8) | np.roll(F_tour, -1)[hd_both].astype(np.int64)
    hd_pair_cnt = np.bincount(hd_pairs, minlength=65536)

    # Check exact position of '-' inside len 33-64 streaks
    dash_pos = Counter()
    dash_streaks = 0
    for a, c in zip(s_starts.tolist(), s_ends.tolist()):
        ln = c - a
        if 33 <= ln <= 64:
            s = ft_bytes[a:c]
            if b"-" in s:
                dash_streaks += 1
                pos = tuple(k for k, ch in enumerate(s) if ch == ord("-"))
                dash_pos[(ln, pos)] += 1

    # Check exact number of distinct bytes in lit F[x] covering 90% and 99%
    # And check literal visits' share of ALL retained rows for each block (min/med/max)
    # Check: how many literal visits occur in a thin run of L[x] == c where c is hex+dash?
    hd_L = int((lit_mask & is_hexdash[L_tour]).sum())

    # Check: inside a literal streak of length >= 2, what fraction of transitions have
    # L_t == F_{t-1}? (Always 100% since wlen==0 means no eliminated rows!)
    # Check: what fraction of literal visits have a UNIQUE 3-byte context (prev, cur, next)?
    # Check: how many bits does a single lit visit take in the COMPRESSED bzip2 stream? (approx n_bz_bits / n)

    return dict(
        id=i, n=n, m=m, lit=int(lit_mask.sum()),
        cats=cats, cat_visits=cat_visits,
        len33_64_hist=len33_64_hist,
        samples_33_64=samples_33_64,
        samples_17_32=samples_17_32,
        samples_5_16=samples_5_16,
        prev_after_33_64=prev_after_33_64,
        uuid_pos_ent=uuid_pos_ent,
        uuid_count=uuid_count,
        uuid_visits=uuid_visits,
        bits_queue_idx=bits_queue_idx,
        hd_lit=hd_lit, hd_L=hd_L, hd_trans=hd_trans, hd_pair_cnt=hd_pair_cnt,
        dash_pos=dash_pos, dash_streaks=dash_streaks,
    )


def run(sset, ids):
    with Pool(4) as p:
        res = list(p.map(one_block, [(sset, i) for i in ids]))

    N = sum(r["n"] for r in res)
    M = sum(r["m"] for r in res)
    LIT = sum(r["lit"] for r in res)
    nb = len(res)
    cats = Counter()
    cat_v = Counter()
    lh = Counter()
    pa = Counter()
    dp = Counter()
    hd_pc = sum(r["hd_pair_cnt"] for r in res)
    upe = [Counter() for _ in range(40)]
    for r in res:
        cats.update(r["cats"])
        cat_v.update(r["cat_visits"])
        lh.update(r["len33_64_hist"])
        pa.update(r["prev_after_33_64"])
        dp.update(r["dash_pos"])
        for j in range(40):
            upe[j].update(r["uuid_pos_ent"][j])

    print(f"============================================================")
    print(f"DEEP STREAKS: {sset} ({nb} blocks, TRAIN/DEV ONLY)")
    print(f"============================================================")
    print(f"n={N:,}  m={M:,}  lit={LIT:,} ({100*LIT/M:.2f}% of m, {100*LIT/N:.2f}% of n)")
    print("\n--- Streak classification ---")
    for k, v in sorted(cat_v.items(), key=lambda kv: -kv[1]):
        print(f"  {k:22s}: {cats[k]:9,} streaks  {v:10,} visits ({100*v/LIT:5.2f}% of lit, {100*v/M:5.2f}% of ALL m)")

    print("\n--- Top 12 lengths in 33..64 ---")
    for ln, cnt in lh.most_common(12):
        print(f"  len={ln:2d}: {cnt:8,} streaks ({cnt*ln:10,} visits, {100*cnt*ln/LIT:5.2f}% of lit)")

    print("\n--- Top 10 (prev_byte, next_byte) flanking len 33..64 streaks ---")
    for (pb, nb_), cnt in pa.most_common(10):
        print(f"  {pb!r:6s} .. {nb_!r:6s}: {cnt:8,} streaks")

    print("\n--- Top 10 (len, dash_positions) inside len 33..64 streaks ---")
    for key, cnt in dp.most_common(10):
        print(f"  {key}: {cnt:8,} streaks")

    print("\n--- Hex+dash ('0-9a-fA-F-') share and transition entropy ---")
    hdl = sum(r["hd_lit"] for r in res)
    hdt = sum(r["hd_trans"] for r in res)
    hd_L = sum(r["hd_L"] for r in res)
    m_cur = hd_pc.reshape(256, 256).sum(axis=1)
    h_hd_cond = ent(hd_pc) - ent(m_cur)
    print(f"  hex+dash F[x] in lit: {hdl:,} ({100*hdl/LIT:.2f}% of lit, {100*hdl/M:.2f}% of ALL m)")
    print(f"  hex+dash L[x] in lit: {hd_L:,} ({100*hd_L/LIT:.2f}% of lit, {100*hd_L/M:.2f}% of ALL m)")
    print(f"  hex+dash -> hex+dash lit transitions: {hdt:,} ({100*hdt/LIT:.2f}% of lit, {100*hdt/M:.2f}% of ALL m)")
    print(f"  H(F_next | F_cur) inside hex+dash->hex+dash: {h_hd_cond:.3f} bits/byte")

    uc = sum(r["uuid_count"] for r in res)
    uv = sum(r["uuid_visits"] for r in res)
    if uc > 0:
        ents = [ent(upe[j].values()) for j in range(40) if upe[j]]
        print(f"\n--- UUID-like streaks ({uc:,} streaks, {uv:,} visits, mean len {uv/uc:.2f}) ---")
        print(f"  Per-position entropy (bits): " + " ".join(f"{e:.2f}" for e in ents))
        print(f"  Sum of per-position entropies: {sum(ents):.1f} bits (vs 36*8=288 raw bits)")

    print("\n--- Sample len 33..64 streaks (from block 0) ---")
    for ln, s, pw, nw in res[0]["samples_33_64"]:
        print(f"  len={ln:2d}  prev={pw!r}  S={s!r}  next={nw!r}")
    print("--- Sample len 17..32 streaks (from block 0) ---")
    for ln, s in res[0]["samples_17_32"]:
        print(f"  len={ln:2d}  S={s!r}")
    print("--- Sample len 5..16 streaks (from block 0) ---")
    for ln, s in res[0]["samples_5_16"]:
        print(f"  len={ln:2d}  S={s!r}")

    bqi = sum(r["bits_queue_idx"] for r in res)
    print(f"\n--- Info-theoretic queue-index bits ---")
    print(f"  sum_a thin[a]*log2(thin[a]) = {bqi/M:.2f} bits/visit (vs m*log2(m) = {sum(r['m']*math.log2(r['m']) for r in res)/M:.2f} bits/visit, Open link = 32.00 bits/visit)")
    print()


if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        tr, _ = B.split(sset)
        run(sset, tr)
