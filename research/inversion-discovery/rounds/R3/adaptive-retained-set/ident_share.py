"""Identifier rows under the K=8 width rule: share of removed rows with an identifier L byte [0-9a-fA-F$-],
and share of identifier thin rows that stay retained."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
AID = np.zeros(256, bool)
for ch in b'0123456789abcdefABCDEF$-':
    AID[ch] = True
tot = np.zeros(4, np.int64)
for i in [int(x) for x in sys.argv[1:]]:
    c = S.Ctx(i)
    thin = c.ln <= 16
    Srun = thin & (c.ln >= 8); Srun[c.prun] = False
    aid = AID[c.ch]
    v = np.array([int(c.ln[Srun].sum()), int(c.ln[Srun & aid].sum()), int(c.ln[thin & aid].sum()), int(c.ln[thin & aid & ~Srun].sum())])
    tot += v
    print(json.dumps(dict(block=i, removed_rows=int(v[0]), removed_identifier_rows=int(v[1]), identifier_thin_rows=int(v[2]), identifier_thin_rows_kept=int(v[3]))))
print(json.dumps(dict(TOTAL=True, removed_identifier_share=round(tot[1] / tot[0], 4), identifier_thin_rows_kept_share=round(tot[3] / tot[2], 4))))
