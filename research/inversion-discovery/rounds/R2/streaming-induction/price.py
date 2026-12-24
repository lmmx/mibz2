"""Charged budget for streaming (bucket-front) induction vs Open's Pass 1 + arena + elimination + seal.

Hole: Runs -> ThinQ+Bands (holes-output.txt: "Runs -> ThinQ+Bands yes pf 73.20 direct 77.20 ms 4.49 ns/runs").
Replaced stages pf x1 (prices.md s3 / holes-output.txt par_fused stages): pass1 33.408, arena 8.823, eliminate 29.351,
seal 9.673 (sum 81.255; bar 8.052).  Counts x1 (prices.md s1): steps 2,668,970; puts 1,647,746; put_bytes 32,908,218;
strips 755,021; init nodes 1,802,974; bands 827,858.  Ratios of the streaming body to Open from fronts8-agg.json
(8 blocks; final bands identical, so seal and every downstream stage see the same Bands).

Prices (ns per unit; row cited):
  elimination step pf measured 11.00 (prices.md s3 'elimination' pf ns, incl. puts at Open's mix)
  elimination step floor 10T plausible 5.326777 (i9-floors.json elimination floor_10t_ns: 26 cyc = 13 mca + 13
     irreducible mispredicts) ; hard 13 cyc / 4.881 GHz (i9-floors.json hard_floor_cyc; clock from prices.md s4
     first-touch row '807 ns @4.881')
  put_inline_le16 10T 5.55 ; put_byte 10T 0.095 (prices.md s4, i9p:5033, i9p:5047)
  elim_construct per strip pf 11.69 -> per node 8.823 ms / 1,802,974 ; floor 10T 7.785290 / strip (38 cyc),
     hard 30 cyc / strip (i9-floors.json elim_construct)
  seq_read_l1l2_byte 10T 0.006 (prices.md s4, i9p:4874) for record/pair traffic removed by fusion
  rand_hop_l2_128k 10T 3.91 (prices.md s4, i9p:4912): one dependent L2 access
"""
import json

GHZ = 4.881
X1 = dict(steps=2_668_970, puts=1_647_746, put_bytes=32_908_218, strips=755_021, init_nodes=1_802_974,
          bands=827_858, final_nodes=816_102)
STAGES = dict(pass1=33.408, arena=8.823, eliminate=29.351, seal=9.673)
BAR = 8.052
BUDGET = 73.20          # Runs -> ThinQ+Bands, pf, after bar (holes-output.txt)
NEED_10GBS = 69.74      # prices.md s0

P = dict(step_pf=11.00, step_floor=5.326777, step_hard=13 / GHZ, put=5.55, put_byte=0.095,
         node_pf=8.823e6 / X1["init_nodes"], construct_floor_strip=7.785290, construct_hard_strip=30 / GHZ,
         seq_l1l2=0.006, hop_l2=3.91, seal_floor_band=5.920918, seal_hard_band=20 / GHZ)

agg = json.load(open("fronts8-agg.json"))
o = agg["open"]
rows = []


def ms(count, ns):
    return count * ns / 1e6


out = []
for mode in ("online_closed", "online", "online_fifo", "offline", "single"):
    t = agg[mode]
    r_steps = t["steps"] / o["steps"]
    r_puts = t["puts"] / o["puts"]
    r_pb = t["put_bytes"] / o["put_bytes"]
    r_nodes = t["initial_nodes"] / o["init_nodes"]
    d_steps = (r_steps - 1) * X1["steps"]
    x_puts = max(0.0, (r_puts - r_steps)) * X1["puts"]          # puts beyond the per-step mix
    x_pb = max(0.0, (r_pb - r_steps)) * X1["put_bytes"]
    d_nodes = (r_nodes - 1) * X1["init_nodes"]
    # fusion-specific removals: strip records (3 words: Pass 1 write + arena read, retained.rs:67-84) and the image
    # pair array's sequential re-read (2 words, retained.rs:80-82, 91-100) -> 12+12+8 = 32 B per strip
    removed = ms(X1["strips"] * 32, P["seq_l1l2"])
    meas = dict(d_steps=ms(d_steps, P["step_pf"]), x_puts=ms(x_puts, P["put"]), x_put_bytes=ms(x_pb, P["put_byte"]),
                d_nodes=ms(d_nodes, P["node_pf"]))
    flo = dict(d_steps=ms(d_steps, P["step_floor"]), x_puts=0.0, x_put_bytes=0.0,
               d_nodes=ms(d_nodes, P["construct_floor_strip"] * X1["strips"] / X1["init_nodes"]))
    hard = dict(d_steps=ms(d_steps, P["step_hard"]), x_puts=0.0, x_put_bytes=0.0,
                d_nodes=ms(d_nodes, P["construct_hard_strip"] * X1["strips"] / X1["init_nodes"]))
    res = dict(mode=mode, in_stream=t["steps_in_stream"] / t["steps"], r_steps=r_steps, r_puts=r_puts, r_put_bytes=r_pb,
               r_nodes=r_nodes, d_steps_x1=round(d_steps), removed_ms=removed)
    for name, cost in (("measured", meas), ("floor", flo), ("hard_floor", hard)):
        added = sum(cost.values())
        net = removed - added
        body = sum(STAGES.values()) - net
        res[name] = dict(added_ms={k: round(v, 3) for k, v in cost.items()}, added=round(added, 3), net_saving=round(net, 3),
                         body_ms=round(body, 2), clears_bar=net > BAR)
    out.append(res)

# Over-generous allowance (NOT a fusion prize): credit fusion with ALL headroom of the arena and seal stages above
# their floors (headroom the separate stages can claim equally), steps at the same floor.
gen = {}
for name, cf, sf, stp in (("plausible", P["construct_floor_strip"], P["seal_floor_band"], P["step_floor"]),
                          ("hard", P["construct_hard_strip"], P["seal_hard_band"], P["step_hard"])):
    head = (STAGES["arena"] - ms(X1["strips"], cf)) + (STAGES["seal"] - ms(X1["bands"], sf))
    d = [r for r in out if r["mode"] == "online_closed"][0]["d_steps_x1"]
    gen[name] = dict(stage_headroom_ms=round(head, 2), minus_extra_steps=round(ms(d, stp), 2),
                     net=round(head - ms(d, stp), 2), clears_bar=head - ms(d, stp) > BAR)

# Seal walk vs wiring: skipping the I-ordered final walk moves one random queue access per band into wiring
seal_trade = ms(X1["bands"], P["hop_l2"])

doc = dict(stages=STAGES, sum=round(sum(STAGES.values()), 3), bar=BAR, budget=BUDGET, need_10gbs=NEED_10GBS,
           prices=P, modes=out, over_generous=gen, seal_walk_trade_ms=round(seal_trade, 2))
json.dump(doc, open("price.json", "w"), indent=1)
print(f"replaced (pass1+arena+eliminate+seal) = {doc['sum']} ms pf x1; bar {BAR}; budget {BUDGET}; 10 GB/s needs {NEED_10GBS}")
for r in out:
    print(f"{r['mode']:14s} steps x{r['r_steps']:.4f} (+{r['d_steps_x1']:,} x1)  puts x{r['r_puts']:.4f}  put_bytes x{r['r_put_bytes']:.4f}  "
          f"nodes x{r['r_nodes']:.4f}  in-stream {r['in_stream']:.4f}  removed {r['removed_ms']:.3f} ms")
    for name in ("measured", "floor", "hard_floor"):
        c = r[name]
        print(f"    {name:10s} added {c['added']:6.3f} {c['added_ms']}  net saving {c['net_saving']:+.3f} ms  body {c['body_ms']} ms"
              f"  clears bar: {c['clears_bar']}")
print("over-generous allowance (stage headroom above floors credited to fusion; not a fusion prize):", gen)
print(f"seal walk skipped -> wiring needs one random queue read per band: {seal_trade:.2f} ms (>= the walk it replaces)")

# ---------------------------------------------------------------------------------------------------------------
# Fusion ceiling (what fusing can remove at all) and the per-run cost of being online.
# Removed by fusion: the whole arena stage (8.823 ms pf, prices.md s3) + Pass 1's strips_raw write (12 B/strip,
# seq_read_l1l2_byte 0.006 ns/B as the sequential-traffic price, i9p:4874).  Added: node creation inside Pass 1's
# thick-strip handler.  Its STORE FLOOR: per strip 2.388 nodes (init_nodes/strips) x one 16 B node store + 2.388
# bottom-link patches + 0.70 top-link patches (I-gaps, per-byte F order) + 2 per-byte tail stores ~= 7.5 stores;
# 2 stores/cycle at 4.881 GHz (prices.md s4 first-touch row clock).  CONDITIONAL (no sheet row prices a fused
# node write; the store-port bound is a hard lower bound, not a price).
STRIPS = X1["strips"]
stores_per_strip = 2 * X1["init_nodes"] / STRIPS + 0.70 + 2
store_floor_ms = STRIPS * stores_per_strip / 2 / GHZ / 1e6
removed_all = STAGES["arena"] + STRIPS * 12 * P["seq_l1l2"] / 1e6
ceiling = removed_all - store_floor_ms
need_ns = (removed_all - BAR) / STRIPS * 1e6
# plausible fused node creation: arena plausible floor 38 cyc/strip (i9-floors.json elim_construct) minus the
# record read + loop control it no longer needs (CONDITIONAL allowance: 5 cyc)
plaus_ms = STRIPS * (38 - 5) / GHZ / 1e6
print(f"\nFUSION CEILING (arena-in-Pass-1, right-end elimination after the stream, no online steps):")
print(f"  removed <= arena {STAGES['arena']} + strips_raw write {STRIPS*12*P['seq_l1l2']/1e6:.3f} = {removed_all:.3f} ms")
print(f"  added >= store floor {stores_per_strip:.2f} stores/strip / 2 per cyc = {store_floor_ms:.3f} ms  -> ceiling {ceiling:.3f} ms vs bar {BAR}")
print(f"  break-even fused node creation <= {need_ns:.3f} ns/strip = {need_ns*GHZ:.2f} cyc (store floor {stores_per_strip/2:.2f} cyc;"
      f" standalone arena 60.4 cyc, plausible floor 38, hard 30)")
print(f"  plausible (38-5 cyc/strip, CONDITIONAL): added {plaus_ms:.3f} ms -> saving {removed_all-plaus_ms:.3f} ms (bar {BAR})")
# Online variant on top: step inflation + wake checks per thin-run arrival (each grows one D-gap and one I-gap:
# 2 compares, >= 1 cycle each, CONDITIONAL) + fired triggers (unpredictable: branch_miss 3.65 ns 10T, i9p:5146)
THIN = 14_386_594   # prices.md s1 thin_runs
t = agg["online_closed"]
useful_per_step = t["useful_wakeups"] / t["steps"]
steps_online_x1 = X1["steps"] * t["steps"] / o["steps"]
wake_ms = THIN * 2 / GHZ / 1e6
fire_ms = useful_per_step * steps_online_x1 * 3.65 / 1e6
r0 = [r for r in out if r["mode"] == "online_closed"][0]
for name, extra in (("floor", r0["floor"]["added"]), ("measured", r0["measured"]["added"])):
    net = ceiling - extra - wake_ms - fire_ms
    print(f"  ONLINE ({name}): ceiling {ceiling:.3f} - steps/puts {extra:.3f} - wake checks {wake_ms:.3f} - fired triggers {fire_ms:.3f}"
          f" = {net:+.3f} ms (bar {BAR})")
doc.update(fusion=dict(removed_all=removed_all, stores_per_strip=stores_per_strip, store_floor_ms=store_floor_ms, ceiling=ceiling,
                       breakeven_ns_per_strip=need_ns, plausible_added_ms=plaus_ms, wake_ms=wake_ms, fire_ms=fire_ms))
json.dump(doc, open("price.json", "w"), indent=1)
