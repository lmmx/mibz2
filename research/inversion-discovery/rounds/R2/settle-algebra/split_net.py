"""per-split (fit/held, B.split()) net of the word-level settle at LAM 16, g 16, pf-model and atlas bases."""
import json
import sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import price as P  # noqa  (prints the price tables on import; output discarded by caller)

rows = {r["id"]: r for r in (json.loads(l) for l in open(P.D + "all233.jsonl"))}
fit, held = B.split()


def net(ids, basis):
    k = "lam16"
    G = lambda x: sum(rows[i][k][x] for i in ids)
    kept, kk, dist, db = G("kept"), G("kk_adjacent"), G("distinct"), G("distinct_bytes")
    ch, sk, sr = G("chunks16"), G("skip16"), G("skipreg16")
    tiles = sum(rows[i]["tiles"] for i in ids)
    fr = sum(rows[i]["frames"] for i in ids)
    add = (kept * 2 * P.CLMUL + kept * 16 * P.L1B + (2 * kept + 2 * (sk - sr)) * P.OP + ch / 64 * (P.CLMUL + P.MISS)
           + (ch - sk) * P.OP + (2 * kept - kk) * P.OP + db * basis + dist * (P.MULMOD + P.MISS) + tiles * 12 * P.CLMUL
           + fr * (P.MULMOD + P.MISS)) / 1e6
    saved = sk * 16 * basis / 1e6
    N = sum(rows[i]["N"] for i in ids)
    return saved, add, saved - add, sk * 16 / N


for nm, ids in (("fit", fit), ("held", held), ("all", fit + held)):
    a = net(ids, P.SETTLE_PF)
    b = net(ids, P.SETTLE_L1)
    print(f"{nm:4s} blocks {len(ids)}: skippable {a[3]:.4f} N | pf-model saved {a[0]:.2f} added {a[1]:.2f} net {a[2]:.2f} | settle_l1 saved {b[0]:.2f} added {b[1]:.2f} net {b[2]:.2f}")
