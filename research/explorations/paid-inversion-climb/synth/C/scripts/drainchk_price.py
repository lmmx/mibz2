"""Independent check of chase-drain-huff-fill, part 4: the charged ledger (x1 ms), from the outputs of
drainchk_replay.py, drainchk_bound.py and drainchk_model.py (run those first). Every line prints its derivation.
Classes: PRICED (counts x prices), UNKNOWN (window model or an argued range), BOUND (model-free inequality).

    python3 drainchk_price.py      # writes out/drainchk_price.json
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
O = HERE / "out"
rep = json.loads((O / "drainchk_replay.json").read_text())
bnd = json.loads((O / "drainchk_bound.json").read_text())
mod = json.loads((O / "drainchk_model.json").read_text())

CHASE = 29.2                  # x1 ms, corrected chase (map/prices.md:120-124; derived)
BAR = 10.58
GHZ = 4.881
M_X1, SYMS_X1, OPEN = 26_567_581, 24_970_771, 233
SYMS_PER_BATCH = 4 * 2.033    # shipped 4-lookup batch, 2.033 symbols a lookup (INV1/huffman.md:165)
L3_STREAM_FLOOR, L3_STREAM_REAL, L2_STREAM = 0.035, 0.0695, 0.006   # ns/B: 4.45 x 0.5 / 64, 4.45 / 64, atlas
DRAM_READ = 0.3035            # seq_read_dram_byte, 10T
BRANCH_MISS = 3.65            # ns
HELDOUT_VISITS_PER_X1 = 47.12e6   # w-feed-w-distinct.md:116 (m/n 0.2247 over x1's bytes)
HELDOUT_CALL = 590.0          # x1-eq ms, w-feed-w-distinct.md:243; bar 3% = 17.7
out = {}


def line(key, value, how, cls):
    out[key] = dict(ms=round(value, 3), how=how, cls=cls)
    print(f"{key:44s} {value:8.3f}  [{cls}] {how}")


px, pd = rep["pooled_x1"], rep["pooled_dev"]
bx, bd = bnd["pooled_x1"], bnd["pooled_dev"]
# --- the cap on every drain filler (model-free) ---------------------------------------------------------------
line("T_drain_generous", px["drain_share_of_quanta"] * CHASE,
     f"{px['drain_share_of_quanta']:.4f} of quanta x {CHASE} (a drain quantum is a subset of a full one's lanes)",
     "BOUND")
line("T_drain_critical_path", bx["cp_drain_share_atlas10T"] * CHASE,
     f"{bx['cp_drain_share_atlas10T']:.4f} critical-path share (5/19/104 cycles) x {CHASE}", "PRICED")
line("T_drain_critical_path_L3_61", bx["cp_drain_share_model61"] * CHASE,
     f"{bx['cp_drain_share_model61']:.4f} x {CHASE}", "PRICED")
# --- the body's gross saving (window model) -------------------------------------------------------------------
gx = mod["pool_x1"]["saving_share_of_chase"]
line("gross_fill_model_pooled", gx * CHASE, f"pooled 8 x1 blocks {gx:.4f} of chase cycles x {CHASE}", "UNKNOWN")
cx = mod["pool_x1"]["compact_share_of_chase"]
line("of_which_compaction_alone", cx * CHASE, f"{cx:.4f} x {CHASE}", "UNKNOWN")
line("gross_fill_model_b325_inventor", mod["A"]["saving_share_of_chase"] * CHASE,
     f"x1-b325 {mod['A']['saving_share_of_chase']:.4f} x {CHASE} (reproduces 82,272 cycles)", "UNKNOWN")
# placed symbols: model batches a host m, scaled by m (drain length follows m/N)
rows = mod["pool"]
xb = {k: v for k, v in rows.items() if k.startswith("x1")}
m_hosts = sum(r["m"] for r in rep["blocks"] if r["block"].startswith("x1"))
batches_hosts = sum(v["batches"] for v in xb.values())
placed_syms = batches_hosts / m_hosts * M_X1 * SYMS_PER_BATCH
out["placed_syms_x1"] = placed_syms
print(f"{'placed SymBuf bytes x1':44s} {placed_syms/1e6:8.2f} MB ({batches_hosts} batches over m {m_hosts}, "
      f"x {M_X1} m, x {SYMS_PER_BATCH:.2f} syms; {placed_syms / SYMS_X1:.3f} of Syms)")
reread_floor = placed_syms * (L3_STREAM_FLOOR - L2_STREAM) / 1e6
reread_real = placed_syms * (L3_STREAM_REAL - L2_STREAM) / 1e6
reread_dram = placed_syms * (DRAM_READ - L2_STREAM) / 1e6
line("cost_symbuf_reread_floor", reread_floor, f"{placed_syms/1e6:.2f} MB x ({L3_STREAM_FLOOR}-{L2_STREAM}) ns/B", "PRICED")
line("cost_symbuf_reread_real", reread_real, f"{placed_syms/1e6:.2f} MB x ({L3_STREAM_REAL}-{L2_STREAM}) ns/B", "PRICED")
line("cost_symbuf_reread_dram", reread_dram, "if a Finish job between plan(i) and plan(j) evicts it (worst)", "PRICED")
ends = 10 / OPEN * gx * CHASE
line("cost_unpaired_ends", ends, f"10 workers' last Open block has no partner: 10/233 x gross", "PRICED")
kch = px["mean_k_changes"] * OPEN
line("cost_dispatch_and_compaction", kch * (BRANCH_MISS + 11 * 0.25) / 1e6,
     f"{kch:.0f} k-changes x1 (exact replay) x (3.65 ns miss + 11 moves)", "PRICED")
line("cost_claim_ahead_floor", OPEN * 0.1e-3, "233 pool-lock claims inside plan(i) at 0.1 us", "PRICED")
line("cost_claim_ahead_real", OPEN * 0.5e-3, "at 0.5 us with ten workers contending", "UNKNOWN")
code_lines = px["mean_k_changes"] * 32          # about 2 KiB of loop + inline batch + boundary + epilogue a monomorph
line("cost_code_footprint_floor", OPEN * code_lines * 5 / GHZ / 1e6,
     f"{code_lines:.0f} cold i-lines a block x 5 cycles (next-line prefetch)", "UNKNOWN")
line("cost_code_footprint_real", OPEN * code_lines * 20 / GHZ / 1e6, "x 20 cycles (L2/L3 fetch)", "UNKNOWN")
line("cost_lut_rewarm_floor", OPEN * 384 * 5 / GHZ / 1e6,
     "6 x 64 root lines re-fetched on the serial chain when plan(j) resumes, 5 cycles each (L2, overlapped)",
     "UNKNOWN")
line("cost_lut_rewarm_real", OPEN * 384 * 9 / GHZ / 1e6, "9 extra cycles each on the chain", "UNKNOWN")
floors = (reread_floor + ends + out["cost_dispatch_and_compaction"]["ms"] + out["cost_claim_ahead_floor"]["ms"]
          + out["cost_code_footprint_floor"]["ms"] + out["cost_lut_rewarm_floor"]["ms"])
real = (reread_real + ends + out["cost_dispatch_and_compaction"]["ms"] + out["cost_claim_ahead_real"]["ms"]
        + out["cost_code_footprint_real"]["ms"] + out["cost_lut_rewarm_real"]["ms"])
worst = (reread_dram + ends + out["cost_dispatch_and_compaction"]["ms"] + out["cost_claim_ahead_real"]["ms"]
         + 2 * out["cost_code_footprint_real"]["ms"] + 3 * out["cost_lut_rewarm_real"]["ms"])
line("costs_at_floor", floors, "sum of the floors", "PRICED/UNKNOWN")
line("costs_realistic", real, "sum of the realistic terms", "PRICED/UNKNOWN")
line("ceiling", gx * CHASE - floors, "model gross (uncut) - floors", "UNKNOWN")
line("ceiling_any_filler_bound", out["T_drain_generous"]["ms"] - floors, "T_drain generous - floors", "BOUND")
# realistic transfer: L112 (inventor: measured/model 0.27-0.44) and k_l14 scalar partner interpolated at the
# x1 live-hop L3 share (big-leaps.md:204: L2-warm -13.2/-8.7 %, L3-cold +19.4/+24.1 % of the partner hidden)
l3 = bx["l3"]
hid = [(-13.2 + l3 * (19.4 + 13.2)), (-8.7 + l3 * (24.1 + 8.7))]
# the partner's hidden share, net of the compaction's own saving (k_l14 measures the partner alone)
model_hidden = (sum(v["saving_cycles"] - (v["chase_alone"] - v["compact_alone"]) for v in xb.values())
                / sum(v["huff_alone"] for v in xb.values()) * 100)
k14 = [max(h, 0) / model_hidden for h in hid]
out["transfer"] = dict(L112=[0.27, 0.44], k_l14_scalar=k14, k_l14_hidden_pct=hid, model_hidden_pct=model_hidden)
print(f"transfer: L112 0.27-0.44; k_l14 scalar at L3 share {l3:.3f}: hidden {hid[0]:.1f}..{hid[1]:.1f}% against the "
      f"model's {model_hidden:.1f}% -> {k14[0]:.2f}..{k14[1]:.2f}")
lo_t, hi_t = min(k14), 0.44
mid_t = 0.5 * ((0.27 + 0.44) / 2 + (k14[0] + k14[1]) / 2)     # mean of the two controls' midpoints
line("realistic_gross", gx * CHASE * mid_t,
     f"gross x {mid_t:.3f} (mean of the L112 mid 0.355 and the k_l14-scalar mid {(k14[0] + k14[1]) / 2:.3f})", "UNKNOWN")
line("realistic", gx * CHASE * mid_t - real, "realistic gross - realistic costs", "UNKNOWN")
line("realistic_best", gx * CHASE * hi_t - floors, "gross x 0.44 - floors", "UNKNOWN")
line("realistic_worst", gx * CHASE * lo_t - worst, "gross x low transfer - worst costs (DRAM re-read)", "UNKNOWN")
line("inventor_ceiling_reproduced", mod["A"]["saving_share_of_chase"] * CHASE - 0.54 - 0.3, "3.89 - 0.54 - 0.3",
     "UNKNOWN")
line("inventor_realistic_reproduced_mid", mod["A"]["saving_share_of_chase"] * CHASE * 0.355 - 1.22 - 0.3,
     "3.89 x 0.355 - 1.22 - 0.3", "UNKNOWN")
# held-out (x1-eq): chase from 47.12 M visits at the model's dev/x1 cycles-a-hop ratio
hx = HELDOUT_VISITS_PER_X1 * (CHASE / M_X1) * (mod["pool_dev"]["cycles_per_useful"] / mod["pool_x1"]["cycles_per_useful"])
out["heldout_chase_x1eq"] = hx
line("heldout_T_drain_generous", pd["drain_share_of_quanta"] * hx, f"{pd['drain_share_of_quanta']:.4f} x {hx:.1f}", "BOUND")
line("heldout_gross_fill_model", mod["pool_dev"]["saving_share_of_chase"] * hx,
     f"{mod['pool_dev']['saving_share_of_chase']:.4f} x {hx:.1f}", "UNKNOWN")
line("heldout_bar", 0.03 * HELDOUT_CALL, "3% of about 590 ms x1-eq", "PRICED")
line("bar", BAR, "3% of 352.677", "PRICED")
(O / "drainchk_price.json").write_text(json.dumps(out, indent=1))
