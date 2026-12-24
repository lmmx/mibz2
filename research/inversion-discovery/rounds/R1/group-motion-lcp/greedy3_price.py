"""Price V5-D (group-aligned parse, D-space link rewrite, certified piece motion) from greedy3.py output.

  python3 greedy3_price.py FILE.jsonl

Open prices as greedy2_price.py (h = chase hop 1.4331 pf / 1.6051 direct; spell m-part 1.1225 / 2.0330 ns per
visit; long spell 9.428 ns). Primitive prices (map/prices.md section 4, 10T column):
  branch_miss 3.65; word_copy_le64 1.02; word_copy_chunk32_byte 0.017/B; rand_hop_mlp_open_l1 0.67 (bitmap test,
  bitmap bit set); rand_hop_mlp_open_l2 1.33 (scattered link rewrite); word_copy_le16 0.52 (copy-entry write).
V5-D rules (exact mechanism in ../group-motion-lcp.md):
  * drop non-leaders with no visit inside the phrase (v0: zero value) and with no rigid visit (r0: the pre-pass
    cannot locate their first visit, so they cannot be marked): their value and cost are removed;
  * each kept taken phrase (kept non-leaders + leaders): rewritten link at visit 1 is read by the main pass
    (+1 h over greedy2's accounting), copy entry read (jump h), mispredict, word copy, link rewrite + entry write;
  * piece certification: every multi-member piece at every retained level pays a tail link read + bitmap test;
  * every split inside a phrase: mispredict + 2 link reads (split search inside a <= 16-row piece);
  * band-boundary bitmap: one bit set per sealed band, 827,858 x 0.67 ns (x1, fixed).
FREE (CONDITIONAL allowance A1): the parse — groups, members, depths, leader start states.
"""
import json
import sys

OPT = "--opt" in sys.argv  # optimistic certification: two L1 bitmap tests per piece-step (band boundaries +
# L_R byte changes over D-ranks), split located by a bit-select (sel64_ref 0.745/word, prices.md section 5),
# the L_R byte-change bitmap itself FREE (conditional allowance A4; ~14.4M thin-run boundary bits)
rows = [json.loads(s) for s in open([a for a in sys.argv[1:] if not a.startswith("--")][0])]
m = sum(r["m"] for r in rows)
n = sum(r["n"] for r in rows)
M_X1, N_X1 = 26_567_581, 209_697_662
full = len(rows) == 233
sv = 1.0 if full else M_X1 / m
sb = 1.0 if full else N_X1 / n
PR = {"pf": dict(h=1.4331, sm=0.4935 * 60.43e6 / 26_567_581, lg=0.2665 * 60.43e6 / 1_708_133, bar=8.05),
      "direct": dict(h=1.6051, sm=0.4846 * 111.45e6 / 26_567_581, lg=0.1445 * 111.45e6 / 1_708_133, bar=10.58)}
BITMAP_MS = 827_858 * 0.67 / 1e6
print(f"blocks {len(rows)}  n {n:,}  m {m:,}  (x1 {'exact' if full else 'projected by m and n'})"
      f"{'  OPTIMISTIC certification (A4 free L_R bitmap)' if OPT else ''}")
L0S = [int(k[1:]) for k in rows[0] if k.startswith("L") and k[1:].isdigit()]
for L0 in L0S:
    K = ("nonleaders", "kept_nl", "r0_n", "v0_n", "r0_spell", "r0_long", "r0_bytes", "ps_multi", "splits",
         "lvl0_ret", "leaders", "leader_bytes", "nonleader_bytes", "V", "rigid_visits", "chase_sv", "spell_sv", "long_sv")
    s = {k: sum(r[f"L{L0}"].get(k, 0) for r in rows) for k in K}
    kept = s["kept_nl"] + s["leaders"]
    print(f"\n>= {L0} B: non-leaders {s['nonleaders']:,} = kept {s['kept_nl']:,} + no-visit {s['v0_n']:,} + no-rigid-visit {s['r0_n']:,};"
          f" leaders {s['leaders']:,}; piece-steps {s['ps_multi']:,} ({s['ps_multi']/max(1,s['kept_nl']):.2f} per kept non-leader);"
          f" splits {s['splits']:,}")
    for mode, p in PR.items():
        h = p["h"]
        val = s["chase_sv"] * h + (s["spell_sv"] - s["r0_spell"]) * p["sm"] + (s["long_sv"] - s["r0_long"]) * p["lg"]
        c_phr = kept * (2 * h + 3.65 + 1.02 + 1.33 + 0.52)
        c_ps = s["ps_multi"] * ((2 * 0.67) if OPT else (h + 0.67))
        c_spl = s["splits"] * ((3.65 + 0.745) if OPT else (3.65 + 2 * h))
        c_b = ((s["nonleader_bytes"] - s["r0_bytes"]) + 2 * s["leader_bytes"]) * 0.017
        net = ((val - c_phr - c_ps - c_spl) * sv - c_b * sb) / 1e6 - BITMAP_MS
        free_ps = ((val - c_phr - c_spl) * sv - c_b * sb) / 1e6 - BITMAP_MS
        print(f"   {mode:6s}: value {val*sv/1e6:6.2f} - phrases {c_phr*sv/1e6:5.2f} - piece-steps {c_ps*sv/1e6:5.2f} - splits {c_spl*sv/1e6:5.2f}"
              f" - bytes {c_b*sb/1e6:5.2f} - bitmap {BITMAP_MS:.2f} = {net:+6.2f} ms x1; bar {p['bar']}; margin {net - p['bar']:+.2f}"
              f" (piece-steps free: {free_ps:+.2f}); parse allowance per kept phrase {(net - p['bar'])*1e6/(kept*sv):+.2f} ns,"
              f" per group {(net - p['bar'])*1e6/(s['leaders']*sv):+.1f} ns")
