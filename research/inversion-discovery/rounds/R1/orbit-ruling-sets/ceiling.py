"""Free-everything saving ceiling (pf prices) for translation dedup; d=1 twins (all 233) and any shift (13 blocks)."""
M1, L1 = 26_567_581, 1_707_792
twins = 12_214_218                      # all 233 blocks: m - P_1 (census-tour all233.jsonl)
cv = 1.433 + 0.493 * 60.427 / M1 * 1e6  # chase + per-visit spell, ns
cl = 0.267 * 60.427 / L1 * 1e6          # long spell, ns per long visit
long_share_twins = 0.093                # 13 blocks: skipped-long / U for strand_starts (all twins)
up_meas = twins * cv / 1e6 + twins * long_share_twins * cl / 1e6
up_all = twins * cv / 1e6 + L1 * cl / 1e6
anyshift = 0.4635 * M1 * cv / 1e6 + 0.667 * L1 * cl / 1e6   # translation_ceiling.out (13 blocks)
print(f"per-visit {cv:.3f} ns, per long {cl:.2f} ns")
print(f"ceiling (measured long share): {up_meas:.2f} ms x1; with every long visit removable: {up_all:.2f} ms x1")
print(f"any-shift translation ceiling (0.4635 m removable, 0.667 of long): {anyshift:.2f} ms x1")
print("10 GB/s from par_fused needs >= 69.74 ms x1 net (58.29 before the 0.1641 overlap haircut): ceiling < both")
