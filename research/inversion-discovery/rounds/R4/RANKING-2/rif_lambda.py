"""RANKING-2 (R4 skeptical ranker), ARITHMETIC ONLY: re-price RIF (R4 offset-rule-visits, decoder view of its
check) with the literal-visit spell price lambda (R2 RANKING-2 K3) in place of the stale per-visit model split
1.121 ns, and against both the 8.05 bar and the composed-change haircut bar 9.63 (R1 RANKING-2; plan.py:51).

Counts: the check's decoder-view rifc outputs (20 blocks, read-only).  Pricing: the check's own ledger
(price_check.agg/price, imported read-only, run with python3 -B so nothing is written there), except
SPELL := lambda per removed visit.  Removed long visits keep the long share 9.448 via d_long, as in the check.
usage: python3 -B rif_lambda.py
"""
import sys
import json

CHK = '/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits'
sys.path.insert(0, CHK)
import price_check as P  # noqa: E402

FILES = [f'{CHK}/rifc_fresh8.jsonl', f'{CHK}/rifc_inv_fit6.jsonl', f'{CHK}/rifc_inv_held6.jsonl']
R = [json.loads(l) for f in FILES for l in open(f)]
VARIANTS = [("code6", "cat", "max", "as specified (code test, 96 anchors, C1 per element)"),
            ("code6", "A1", "max", "as specified + A1 (C1 fused 0.05/row)"),
            ("cont6_markonly", "A1", "max", "A1 + anchors moved onto kept rows (chase change)"),
            ("code8", "A1", "max", "code8 + A1")]
LAMS = [(1.121, "stale split"), (0.67, "VM top"), (0.52, "le16 10T"), (0.48, "le16 1T")]
EVS = (0.0, 2.85, 3.77, 7.9)
HAIR = 8.052 / (1 - 0.1641)
print(f"blocks {len(R)}; bars: 8.05 pf, haircut {HAIR:.2f} pf")
for fam, c1, grp, lab in VARIANTS:
    c = P.agg(R, fam)
    for lam, ll in LAMS:
        P.SPELL = lam
        o = P.price(c, c1, grp)
        s = P.M1 / c["m"]
        nets = []
        for ev in EVS:
            nets.append((o["save"] - o["fixed"]) - c["events"] * ev * s / 1e6)
        ev_bar = (o["save"] - o["fixed"] - 8.052) / (c["events"] * s / 1e6)
        ev_hair = (o["save"] - o["fixed"] - HAIR) / (c["events"] * s / 1e6)
        print(f"{lab:52s} | lambda {lam:5.3f} {ll:11s} | save {o['save']:5.2f} fixed {o['fixed']:5.2f} | net @ev "
              + " ".join(f"{e}:{n:+6.2f}" for e, n in zip(EVS, nets))
              + f" | ev* bar {ev_bar:5.2f} haircut {ev_hair:5.2f} | removed x1 {o['removed_x1'] / 1e6:.2f}M ev x1 {o['events_x1'] / 1e6:.2f}M")
P.SPELL = 0.493 * 60.43e6 / P.M1
