"""Corrected charged budget for prefix reuse (x1 ms pf, map/prices.md rows; allowances labelled) and the VM reject
screen with per-band costs held fixed. Counts: native x1 (principal P10) cross-checked by recount_*.jsonl."""
steps = 11_244_755; bands = 827_858; strips = 755_021; lookups_p8 = 12_072_613
own_native = 4_186_735; reused_native = 7_111_248; term_full = 53_228
lane_loss = (0.021, 0.067)            # lanes_check.py S=256 dynamic segments: fraction of reused lost
mlp, chase = 1.33, 1.4331             # rand_hop_mlp_open_l2 10T i9p:4961 (CONDITIONAL, as P8) .. chase pf
seal_floor, strip_floor = 5.92, 7.79  # i9f 10T floors (prices.md s3)
bmiss = 3.65                          # branch_miss 10T i9p:5146
chunk = 0.017                         # word_copy_chunk32_byte 10T i9p:4989 (proxy for streaming stores)
own = [own_native + reused_native * f for f in lane_loss]
rows = []
rows.append(('own strip lookups (S=256 lanes)', own[0] * mlp / 1e6, own[1] * chase / 1e6))
rows.append(('band finish (terminal lookup+record), minus terminal-reused', (bands - term_full) * seal_floor / 1e6, (bands - term_full) * seal_floor / 1e6))
rows.append(('reused entries (byte copy .. 7 B)', reused_native * chunk / 1e6, reused_native * 7 * chunk / 1e6))
rows.append(('cache writes per own step (row, piece, prefix-min, byte = 13 B)', own[0] * 13 * chunk / 1e6, own[1] * 13 * chunk / 1e6))
rows.append(('per-band exits: 1-2 mispredicts (P10 callgrind)', bands * bmiss / 1e6, 2 * bands * bmiss / 1e6))
rows.append(('lane fix-ups: 255 cuts/block, merge check + mispredict', 233 * 255 * (bmiss + 5) / 1e6, 233 * 255 * (bmiss + 5) / 1e6))
rows.append(('F-piece table (strip floor)', strips * strip_floor / 1e6, strips * strip_floor / 1e6))
lo = sum(r[1] for r in rows); hi = sum(r[2] for r in rows)
for r in rows: print(f"| {r[0]} | {r[1]:.2f}-{r[2]:.2f} |")
print(f"corrected body at the allowance: {lo:.2f}-{hi:.2f} ms (central {(lo+hi)/2:.2f})")
p8 = (steps * mlp / 1e6 + bands * seal_floor / 1e6 + strips * strip_floor / 1e6, steps * chase / 1e6 + bands * seal_floor / 1e6 + strips * strip_floor / 1e6)
print(f"P8 at the same allowance: {p8[0]:.2f}-{p8[1]:.2f}; saving vs P8 {p8[0]-hi:.2f}..{p8[1]-lo:.2f} ms (bar 8.05)")
print(f"vs Open replaced Strips->Bands 47.84 (bar budget 39.79): saving {47.84-hi:.2f}-{47.84-lo:.2f} at the allowance")
bal = (15 * 233 / 1000, 35 * 233 / 1000)
print(f"+ balancing for a branchless window (P10 est. 15-35 us/blk VM): {bal[0]:.1f}-{bal[1]:.1f} ms -> {lo+bal[0]:.2f}-{hi+bal[1]:.2f}")
# chain precomposition on top (V2r ~0.115 of steps; table = (strip,target) entries ~1.2 x strips)
v2r = 0.115 * steps; table = 1.2 * strips
gain = ((own_native - v2r) * mlp / 1e6, (own_native - v2r) * chase / 1e6)
print(f"chains on top: lookups saved {(own_native - v2r)/1e6:.2f}M = {gain[0]:.2f}-{gain[1]:.2f} ms; table {table/1e6:.2f}M entries x 3-7.79 ns = {table*3/1e6:.2f}-{table*strip_floor/1e6:.2f} ms")
# ---- VM screen (reject-only): P8 piece-index 8-lane B = 342-383 us/blk (P9); hold per-band cost b fixed
spb = steps / 233; bpb = bands / 233
own_f = own_native / steps
for B in (342, 383):
    for b in (8.5, 15, 20):
        s = (B * 1000 - bpb * b) / spb
        logic = 0.427 * bpb * (8.5 + 4), 0.427 * bpb * (8.5 + 8)
        for cw in (0.4, 0.8):
            Br = (own_f * spb * (s + cw) + bpb * b + logic[0] + (1 - own_f) * spb * 0.1) / 1000
            Br2 = (own_f * spb * (s + cw) + bpb * b + logic[1] + (1 - own_f) * spb * 0.2) / 1000
            print(f"B_P8 {B} b {b:>4} s {s:.2f} cw {cw}: B_reuse {Br:.0f}-{Br2:.0f} us/blk (candidate reject line 174)")
print("candidate's own screen: per original step", [round(own_f * a + (1 - own_f) * c + bands / steps * 8.48, 2) for a, c in ((7.1, 0.25), (7.9, 0.5))],
      "ns ->", [round((own_f * a + (1 - own_f) * c + bands / steps * 8.48) * spb / 1000) for a, c in ((7.1, 0.25), (7.9, 0.5))], "us/blk")
