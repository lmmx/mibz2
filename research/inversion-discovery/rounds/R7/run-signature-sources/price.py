"""R7 run-signature-sources: charged budget from the 8-block counts (x1 pf, ms, corpus-scaled).

Inputs (this directory): wincount8.jsonl, greedy8.jsonl, robust8.jsonl, construct8.jsonl.
Scaling: visit/band quantities by m_corpus/m_sample, run quantities by r_corpus/r_sample, bytes by n ratio.
Prices (ns, x1 pf) -- map/prices.md rows:
  HOP   1.433  one chase hop avoided (s7, holes.py copies())
  SPELL 1.729  one spelled row avoided (s7, holes.py copies())
  MEMCPY 1.02  word_copy_le64_avx2 per copy (s4, i9p:5004);  BYTE 0.017 word_copy_chunk32_byte (i9p:4989)
  CMP   0.2815 per decision probe / copied-visit verification (R1 cylinder-copies optimistic price; s5 cmp32 0.282)
  SEQB  0.006  seq_read_l1l2_byte (i9p:4874)
  WIRE  0.214  wire_row, one scattered store (i9p:5075)
  L1 0.67 / L2 1.33 / L3 4.45  rand_hop_mlp_open_l1/l2/l3 (i9p:4954/4961/4968)
  FUSED 0.282  cmp32_avx2 per run (s5): CONDITIONAL-A price for a table probe fused into Pass 1
  WALK  2.85   exact AVX2 interval-walk event (principal P9, VM: may only reject); 6.0 serial dependent step (P10.2)
Open shares: Strips->Bands replaced 47.84 = arena 8.82 + elimination 29.35 + seal 9.67 (R4/MANIFEST).
"""
import json, collections

M_C, R_C, N_C = 26_567_581, 15_141_602, 209_697_662
HOP, SPELL, MEMCPY, BYTE, CMP, SEQB, WIRE = 1.433, 1.729, 1.02, 0.017, 0.2815, 0.006, 0.214
L1, L2, L3, FUSED, WALK_AVX2, WALK_SERIAL = 0.67, 1.33, 4.45, 0.282, 2.85, 6.0
BAR = 8.05
D = "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources/"


def load(f):
    return [json.loads(l) for l in open(D + f)]


def tot(rows, key):
    s = collections.Counter()
    for d in rows:
        for k in ("n", "m", "r"):
            if k in d:
                s[k] += d[k]
        for v in ("free", "strict"):
            if v in d:
                for kk, vv in d[v].items():
                    if isinstance(vv, int):
                        s[v + "." + kk] += vv
        for k in key:
            if k in d:
                s[k] += d[k]
    return s


wc = load("wincount8.jsonl")
wcs = {W: tot([d for d in wc if d["W"] == W], ["cert_ret", "classes", "B_windows"]) for W in (1, 2, 3, 4, 6, 8)}
r_s = wcs[1]["r"]
m_s = wcs[1]["m"]
n_s = wcs[1]["n"]
fm, fr, fn = M_C / m_s, R_C / r_s, N_C / n_s
maxcls = {W: max(d["classes"] for d in wc if d["W"] == W) for W in (1, 2, 3, 4, 6, 8)}


def tab_price(W, q):
    """per-run probe+update of the Pass-1 window table; per-block table bytes -> residency (i9: 32 KiB L1d, 256 KiB L2)"""
    entries = 4096 if W == 1 else maxcls[W]
    nbytes = entries * q * (4 if W == 1 else 8)
    if nbytes <= 32 * 1024:
        return L1, nbytes
    if nbytes <= 256 * 1024:
        return L2, nbytes
    return L3, nbytes


def models(tag, W, q, s, cand_share):
    m = s["m"]
    out = []
    p_tab, tbytes = tab_price(W, q)
    table = R_C * p_tab / 1e6
    table_fused = R_C * FUSED / 1e6
    store = R_C * q * 4 * BYTE / 1e6
    # Model F: free certification and resume (R1-style adaptive accounting; NOT exact, see fooling pairs)
    sk, cp, by = s["free.skipped"], s["free.copies"], s["free.copied_bytes"]
    SK, CP, BY = sk * fm, cp * fm, by * fm
    chased = M_C - SK
    F = dict(gross=SK * 3.162 / 1e6, copies=-(CP * (HOP + MEMCPY) + BY * BYTE) / 1e6,
             verify=-SK * CMP / 1e6, decide=-chased * cand_share * q * CMP / 1e6,
             register=-chased * WIRE / 1e6, table=-table_fused if (W == 1 and q == 1) else -table, store=-store)
    F["net"] = sum(F.values())
    # floor accounting: free certification, resume, selection and verification; only copies (+ source read),
    # one registration store per chased visit, the table at the FUSED price for every q (CONDITIONAL-A, generous) and the store
    F["floor_net"] = F["gross"] + F["copies"] + F["register"] - table_fused + F["store"]
    # Model C: certified through Open's band records (chase kept): spelling only
    sk, cp, by = s["strict.skipped"], s["strict.copies"], s["strict.copied_bytes"]
    SK, CP, BY = sk * fm, cp * fm, by * fm
    chased = M_C - SK
    C = dict(gross=SK * SPELL / 1e6, compare=-SK * (CMP + 4 * SEQB) / 1e6, copies=-(CP * MEMCPY + BY * BYTE) / 1e6,
             push=-chased * cand_share * q * WIRE / 1e6, reverse=-R_C * WIRE / 1e6,
             table=-table_fused if (W == 1 and q == 1) else -table, store=-store)
    C["net"] = sum(C.values())
    return dict(variant=tag, W=W, q=q, table_bytes=tbytes, table_price=p_tab if not (W == 1 and q == 1) else FUSED,
                free_skip_per_m=round(s["free.skipped"] / m, 4), strict_skip_per_m=round(s["strict.skipped"] / m, 4),
                visits_per_copy=round(s["free.skipped"] / max(s["free.copies"], 1), 2),
                bytes_per_copied_visit=round(s["free.copied_bytes"] / max(s["free.skipped"], 1), 1),
                ceiling_free_ms=round(s["free.skipped"] * fm * 3.162 / 1e6, 2),
                ceiling_chase_kept_ms=round(s["strict.skipped"] * fm * SPELL / 1e6, 2),
                F={k: round(v, 2) for k, v in F.items()}, C={k: round(v, 2) for k, v in C.items()})


res = []
rb = load("robust8.jsonl")
for W in (1, 2):
    for q in (1, 4, 16):
        s = tot([d for d in rb if d["W"] == W and d["q"] == q], [])
        res.append(models("ending-window,q-nearest", W, q, s, wcs[W]["cert_ret"] / wcs[W]["m"]))
gr = load("greedy8.jsonl")
for W in (1, 2, 3, 4, 6, 8):
    s = tot([d for d in gr if d["W"] == W], ["cand_rows"])
    res.append(models("covering-windows,nearest", W, 1, s, s["cand_rows"] / s["m"]))
for r in res:
    print(json.dumps(r))

# construction side (W = 1 ending window, q = 1)
cs = collections.Counter()
for d in load("construct8.jsonl"):
    for k, v in d.items():
        if k != "block":
            cs[k] += v
share_cnt = cs["touched_bands"] / cs["nonlit_bands"]
share_len = cs["touched_band_wordlen"] / cs["nonlit_band_wordlen"]
first_share = cs["first_succ"] / cs["nonlit_bands"]
ceil_cnt = share_cnt * 47.84
ceil_first = first_share * 47.84
steps_until = cs["steps_until"] * fm
steps_first = cs["first_steps"] * fm
bands_touched = cs["touched_bands"] * fm
copy_words = (bands_touched * MEMCPY + cs["touched_band_wordlen"] * fm * BYTE) / 1e6
print(json.dumps(dict(construction=dict(
    touched_share_count=round(share_cnt, 4), touched_share_wordlen=round(share_len, 4),
    first_candidate_share_count=round(first_share, 4),
    ceiling_zero_cost_until_success_ms=round(ceil_cnt, 2), ceiling_zero_cost_first_only_ms=round(ceil_first, 2),
    walk_steps_until_success_corpus=round(steps_until), walk_steps_first_only_corpus=round(steps_first),
    net_until_success_L2hop=round(ceil_cnt - steps_until * L2 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    net_until_success_walk285=round(ceil_cnt - steps_until * WALK_AVX2 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    net_first_only_L2hop=round(ceil_first - steps_first * L2 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    net_first_only_walk285=round(ceil_first - steps_first * WALK_AVX2 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    net_until_success_L3hop=round(ceil_cnt - steps_until * L3 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    net_first_only_L3hop=round(ceil_first - steps_first * L3 / 1e6 - copy_words - R_C * FUSED / 1e6, 2),
    p9_pipeline_emission_only_ms=round(bands_touched * 5.0 / 1e6, 2),
    table_fused_ms=round(R_C * FUSED / 1e6, 2), copy_words_ms=round(copy_words, 2)))))
print(json.dumps(dict(scale=dict(m_sample=m_s, r_sample=r_s, n_sample=n_s, fm=round(fm, 3), fr=round(fr, 3), fn=round(fn, 3),
                                 bar=BAR, max_classes_per_block=maxcls))))
