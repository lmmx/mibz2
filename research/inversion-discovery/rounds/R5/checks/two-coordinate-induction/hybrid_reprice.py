"""Reprice the inventor's natural tower-aligned hybrids (out/hybrid8.jsonl, read-only) at links-hop tiles.
cost is affine in TILE and PIECE: recover tiles_other and P_other from the stored price points."""
import json
D = "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction/out/hybrid8.jsonl"
rows = [json.loads(l) for l in open(D)]
M = sum(r["m"] for r in rows); MX1 = 26_567_581
names = [f["name"] for f in rows[0]["fams"]]
for nm in names:
    a = b = c = 0.0
    for r in rows:
        f = [x for x in r["fams"] if x["name"] == nm][0]["cost"]
        a += f["2.84,15.0,3.162"]; b += f["2.84,5.92,3.162"]; c += f["1.33,5.92,3.162"]
    Pn = (a - b) / (15.0 - 5.92); Tn = (b - c) / (2.84 - 1.33)
    base = b - 2.84 * Tn - 5.92 * Pn
    out = []
    for T in (2.84, 2.415, 1.75):
        for P in (15.0, 5.92):
            out.append(f"[{T},{P}] {(base + T*Tn + P*Pn) / M * MX1 / 1e6 + 14.66:6.1f}")
    print(f"{nm:5s} tiles_other {Tn/M:.4f} m  P_other {Pn/M:.4f} m | " + "  ".join(out))
print("all-Open 107.65; bar 8.05 -> need <= 99.60")
