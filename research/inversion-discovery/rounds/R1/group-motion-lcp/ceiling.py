"""Charged ceilings for the group-motion-lcp variants from the corpus counts (v2_*.jsonl from gm.py --nolaws).

  python3 ceiling.py v2.jsonl

Prices (all cited; x1 ms = count x ns / 1e6):
  per removed visit inside long copy phrases: census-text oracle rows (map/census-text.md section E):
     saved 39.57 ms pf / 51.04 ms direct for the 10,592,326 Open visits inside >= 64 B LZ77 phrases
     -> 3.736 ns pf, 4.819 ns direct (includes the long-spell weight; generous for a removed visit)
  chase hop (one link read): Open chase stage 1.4331 ns pf, 1.6051 ns direct (holes.py hop prices,
     census-text E notes; prices.md section 3 chase_or_walk 1.433 / 1.605)
  copy: word_copy_le64_avx2 1.02 ns per copy (10T), word_copy_chunk32_byte 0.017 ns per byte (10T)
     (prices.md section 4, i9p:4996-5004, 4989); identical to the census oracle's 'added' scheme
  served-start detection: one mispredict per served phrase start, branch_miss 3.65 ns (10T, i9p:5146)
  bar: 8.05 ms pf / 10.58 ms direct (holes.json, prices.md section 2)
  per-byte navigation: break-even 0.3661 ns per charged lookup at one lookup per byte; fastest measured
     scalar chase 0.4500 ns on a small hot table (stops-ledger section 0, decoder-algebra README:274-298;
     prices.md section 5 chase_k4 0.450/row); MLP gather on an L3-sized table 4.05 ns (i9p:4968)
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
n = sum(r["n"] for r in rows)
m = sum(r["m"] for r in rows)
print(f"blocks {len(rows)}  n {n:,}  m {m:,}")
P = {"pf": dict(v=39.57e6 / 10_592_326, h=1.4331, bar=8.05), "direct": dict(v=51.04e6 / 10_592_326, h=1.6051, bar=10.58)}
CW, CB, MISS = 1.02, 0.017, 3.65
for L0 in (16, 64, 256):
    s = {}
    for k in ("phrases", "bytes", "groups", "vis_served", "PS_band_served", "vis_leaders", "vis_nonleaders",
              "post_nonleaders", "n_nonleaders", "bytes_nonleaders", "PS_served", "PS", "vis_src_rigid"):
        s[k] = sum(r[f"L{L0}"][k] for r in rows)
    assert s["vis_leaders"] + s["vis_nonleaders"] == s["vis_served"]
    print(f"\n== >= {L0} B: phrases {s['phrases']:,} groups {s['groups']:,} non-leader phrases {s['n_nonleaders']:,} "
          f"({s['n_nonleaders']/s['phrases']:.3f})")
    print(f"   visits served {s['vis_served']:,} = leaders {s['vis_leaders']:,} + non-leaders {s['vis_nonleaders']:,}; "
          f"non-leader post-break moves {s['post_nonleaders']:,} ({s['post_nonleaders']/max(1,s['vis_nonleaders']):.3f} of their visits)")
    for mode, p in P.items():
        removed = s["vis_nonleaders"] * p["v"]
        moves = s["post_nonleaders"] * p["h"]
        jumps = s["phrases"] * (p["h"] + CW) + s["bytes"] * CB
        detect = s["phrases"] * MISS
        net = (removed - moves - jumps) / 1e6
        net_d = net - detect / 1e6
        print(f"   V2 {mode:6s}: removed {removed/1e6:6.2f} - post-break moves {moves/1e6:5.2f} - jumps+copies {jumps/1e6:5.2f}"
              f" = {net:6.2f} ms (with detection {net_d:6.2f}); bar {p['bar']}; margin {net_d - p['bar']:+.2f} ms")
    # V1: psi-level lookups per output byte over the whole text (served-only pruning, rest by per-byte navigation)
    rest = n - s["bytes"]
    for name, look in (("served-only", s["PS_served"]), ("full group", s["PS"])):
        lpb = (look + rest) / n
        print(f"   V1 psi-level {name:11s}: {lpb:.3f} lookups/byte -> allowed {0.3661/lpb:.3f} ns/lookup "
              f"(fastest measured 0.450; L3 MLP 4.05)")
