"""RANKING-2 (R4 skeptical ranker): the visit-removal family across the lambda interval the i9 counters allow.

lambda points: 0.62 (i9-counter floor at IPC 4; i9_lambda.py), 0.90 (counter central, I_long 40), 1.00 (long
visits exactly at their H row), 1.121 (stale split).  0.52 (word_copy_le16, R2 RANKING-2 K3) is shown as the
catalogue copy row; the counters put it at the macro-fusion extreme only.
Inputs (all read-only): RIF decoder-view counts of the R4 check (price_check.agg/price, SPELL := lambda);
C-thin pooled 12-block results (cthin_A_s0.txt, cthin_B4_s0.txt; convex in lambda, so the chord is an UPPER
bound); orbit lazy claim L=8 (R1 RANKING-2 sum_lazy.out); identifier-core D2 (R2 identifier-core.md:258 table,
slope 19.56 ms/ns; A1 LRU credit 8.98 ms, R2 RANKING-2 row 3); literal-streaks (5,980,130 dead rows x (1.433 +
lambda) - 10.36, R2 RANKING-2 row 7); adaptive-retained-set M2 (R3 check: 7.06M removed, margin 0.17 ns at 1.121).
usage: python3 -B family_sweep.py
"""
import sys
import json
import re

CHK = '/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits'
sys.path.insert(0, CHK)
import price_check as P  # noqa: E402

BAR = 8.052
HAIR = BAR / (1 - 0.1641)
LAMS = (0.52, 0.62, 0.90, 1.00, 1.121)
rows = []

R = [json.loads(l) for f in ('rifc_fresh8.jsonl', 'rifc_inv_fit6.jsonl', 'rifc_inv_held6.jsonl')
     for l in open(f'{CHK}/{f}')]
for fam, c1, lab in (("code6", "cat", "RIF as specified"), ("code6", "A1", "RIF + A1"),
                     ("cont6_markonly", "A1", "RIF + A1 + anchors moved")):
    c = P.agg(R, fam)
    s = P.M1 / c["m"]
    for ev in (2.85, 4.45, 7.9):
        vals = []
        for lam in LAMS:
            P.SPELL = lam
            o = P.price(c, c1, "max")
            vals.append(o["save"] - o["fixed"] - c["events"] * ev * s / 1e6)
        rows.append((f"{lab}, events {ev} ns", vals))


def pooled(txt_a, txt_b, sel, lam_tag):
    tot = 0.0
    msum = 0
    for fn in (txt_a, txt_b):
        lines = open(fn).read().splitlines()
        m = int(re.search(r"m (\d+)", lines[0]).group(1))
        for ln in lines[1:]:
            if ln.startswith(sel) and lam_tag in ln:
                tot += m * float(re.search(r"net\s+([-\d.]+)", ln).group(1))
                msum += m
    return tot / msum


for sel, lab in (("check links+L2", "C-thin DP, realistic selection"), ("check favourable", "C-thin DP, favourable"),
                 ("inventor", "C-thin DP, inventor selection")):
    lo = pooled('cthin_A_s0.txt', 'cthin_B4_s0.txt', sel, "lambda 0.67")
    hi = pooled('cthin_A_s0.txt', 'cthin_B4_s0.txt', sel, "lambda 1.121")
    lo52 = pooled('cthin_A_s0.txt', 'cthin_B4_s0.txt', sel, "lambda 0.52")
    vals = []
    for lam in LAMS:
        if lam <= 0.52:
            v = lo52
        elif lam <= 0.67:
            v = lo52 + (lam - 0.52) / (0.67 - 0.52) * (lo - lo52)
        else:
            v = lo + (lam - 0.67) / (1.121 - 0.67) * (hi - lo)
        vals.append(v - 1.0)                       # ~1 ms D->run table build (R4 lyndon check)
    rows.append((f"{lab} (s=0, after 1 ms build; chord = upper bound)", vals))

U = 0.2622 * 26_567_581 / 1e6
for lab, net0, ct in (("lazy claim L=8 honest hot, c_t 0.05", 10.21, 0.05), ("lazy claim L=8 honest DRAM, c_t 0.05", 7.34, 0.05),
                      ("lazy claim L=8 honest hot, c_t 0", 10.21, 0.0)):
    rows.append((lab, [net0 - (1.121 - lam) * U - 19.60 * ct for lam in LAMS]))

for lab, s052, a1 in (("identifier-core D2 opt (with A1 LRU)", 6.42, 0.0), ("identifier-core D2 opt, no A1 LRU", 6.42, 8.98),
                      ("identifier-core D2 meas branch-free (with A1)", 2.18, 0.0),
                      ("identifier-core D2 meas branch-free, no A1", 2.18, 8.98)):
    rows.append((lab, [s052 + (lam - 0.52) * 19.56 - a1 for lam in LAMS]))
rows.append(("literal-streaks", [5.980130 * (1.433 + lam) - 10.36 for lam in LAMS]))
rows.append(("adaptive-retained-set M2", [7.06 * (0.17 - (1.121 - lam)) for lam in LAMS]))

print(f"net saving ms x1 pf; bar {BAR}, haircut bar {HAIR:.2f} (all members are composed changes)")
print(f"{'member':62s} " + " ".join(f"l={l:5.3f}" for l in LAMS))
for lab, vals in rows:
    flag = " ".join(("**" if v >= HAIR else ("*" if v >= BAR else " ")) for v in vals)
    print(f"{lab:62s} " + " ".join(f"{v:7.2f}" for v in vals) + f"   [{flag}]")
print("* clears 8.05; ** clears the haircut bar 9.63")
P.SPELL = 0.493 * 60.43e6 / P.M1
