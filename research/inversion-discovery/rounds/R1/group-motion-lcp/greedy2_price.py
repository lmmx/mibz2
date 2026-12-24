"""Exact pricing of greedy2.py output against Open's cost model, both routes.

  python3 greedy2_price.py FILE.jsonl

Open per-unit prices (map/census-text.md section E notes; cost map 0.5.35 via holes.py; prices.md section 3/4):
  pf:     chase 1.4331 ns/visit; spell_settle 60.43 ms split m 0.4935 / long_spells 0.2665 / out_bytes 0.24
          -> spell m-part 0.4935*60.43e6/26,567,581 = 1.1225 ns/visit; long part 0.2665*60.43e6/1,708,133 = 9.428 ns
  direct: chase 1.6051 ns/visit; spelling 111.45 ms split m 0.4846 / long 0.1445 / out_bytes_all 0.3709
          -> spell m-part 2.0330 ns/visit; long part 9.428 ns
  copy:   word_copy_le64_avx2 1.02 ns per copy, word_copy_chunk32_byte 0.017 ns/B (10T; i9p:4996-5004, 4989)
  jump:   one dependent load = chase hop (1.4331 / 1.6051); leaders and non-leaders both copy from the dictionary
  detection: one mispredict per taken phrase, branch_miss 3.65 ns (10T, i9p:5146)
  bar:    8.05 ms pf / 10.58 ms direct (holes.json)
Counts are summed over the file's blocks; x1 projection scales visit-like counts by m and bytes by n.
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
m = sum(r["m"] for r in rows)
n = sum(r["n"] for r in rows)
M_X1, N_X1 = 26_567_581, 209_697_662
full = len(rows) == 233
PR = {"pf": dict(h=1.4331, sm=0.4935 * 60.43e6 / 26_567_581, lg=0.2665 * 60.43e6 / 1_708_133, bar=8.05),
      "direct": dict(h=1.6051, sm=0.4846 * 111.45e6 / 26_567_581, lg=0.1445 * 111.45e6 / 1_708_133, bar=10.58)}
print(f"blocks {len(rows)}  n {n:,}  m {m:,}  (x1 projection {'not needed: full corpus' if full else 'by m and n'})")
for L0 in (16, 64):
    K = ("nonleaders", "nonleader_bytes", "V", "rigid_visits", "chase_sv", "spell_sv", "long_sv", "long_in",
         "leaders", "leader_bytes", "leader_visits", "covered_bytes")
    s = {k: sum(r[f"L{L0}"].get(k, 0) for r in rows) for k in K}
    taken = s["nonleaders"] + s["leaders"]
    print(f"\n>= {L0} B: groups used {s['leaders']:,}; taken phrases {taken:,}; non-leaders {s['nonleaders']:,} "
          f"({s['nonleader_bytes']/n:.3f} of n, mean {s['nonleader_bytes']/max(1,s['nonleaders']):.1f} B); covered {s['covered_bytes']/n:.3f} of n")
    print(f"   non-leader visits {s['V']:,} = {s['V']/m:.4f} m (rigid {s['rigid_visits']/m:.4f} m); long spells inside {s['long_in']:,};"
          f" saved: chase {s['chase_sv']:,}, spell {s['spell_sv']:,}, long {s['long_sv']:,}; leader visits {s['leader_visits']/m:.4f} m")
    for mode, p in PR.items():
        val = s["chase_sv"] * p["h"] + s["spell_sv"] * p["sm"] + s["long_sv"] * p["lg"]
        c_visit = taken * (p["h"] + 3.65 + 1.02)  # every taken phrase (leaders too) jumps, detects and copies
        c_byte = (s["nonleader_bytes"] + 2 * s["leader_bytes"]) * 0.017  # leaders: dictionary write + copy out
        scale_v = 1.0 if full else M_X1 / m
        scale_b = 1.0 if full else N_X1 / n
        net = ((val - c_visit) * scale_v - c_byte * scale_b) / 1e6
        net_nodet = ((val - c_visit + taken * 3.65) * scale_v - c_byte * scale_b) / 1e6
        print(f"   {mode:6s}: value {val*scale_v/1e6:6.2f} - jumps/detect/copies {c_visit*scale_v/1e6:5.2f} - bytes {c_byte*scale_b/1e6:5.2f}"
              f" = {net:+6.2f} ms x1 (without detection {net_nodet:+6.2f}); bar {p['bar']}; margin {net - p['bar']:+.2f};"
              f" constructor allowance per taken phrase {(net - p['bar'])*1e6/(taken*scale_v):.2f} ns")
