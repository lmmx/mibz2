"""R6 mtf-window, step 5: charged budget arithmetic (x1 ms = count_x1 x ns / 1e6).

Prices (map/prices.md): section 1 counts_x1 (i9p:2); section 3 stage table pf (0.5.35): pass1 2.046 ns/mtf_run
(stale), floor 0.982/1.065; elim_construct 11.69 ns/strip (8.82 ms); elimination 11.00 ns/step (29.35 ms); elim_seal
11.68 ns/band (9.67 ms); wiring 0.338 ns/m (8.99 ms). Section 2: bar 8.05 pf; Runs->Output replaced 188.90, budget
180.85, 10 GB/s cap 119.16 (7.87 ns/run); Strips->Bands replaced 47.84, budget 39.79. Section 4: seq_read_l1l2_byte
0.006 ns 10T (i9p:4874); seq_write_dram_byte 10T wall 0.062 (i9p:4889); rand_hop_l1_32k 1.024 10T (i9p:4905);
rand_hop_mlp_open_l1 0.67 10T (i9p:4954); pass1_thin_run 0.86 10T (i9p:5167). Section 5 (i9 catalogue, 1 core):
mtf_ssse3 2.84 ns/sym. Principal P10.2: ~15-20 ns of data-dependent control per band start. R1 literal-streaks: best
realised literal mechanism (full literal knowledge) saving 15.27 ms gross, net +4.91. R4 lyndon-thin-predictor: forest
DP oracle (perfect C-thin selection) 6.06 ms. Locality fractions: agg8.txt / cthin8.txt (8 blocks, this round).
"""
records, r, m = 16_320_934, 15_141_602, 26_567_581
strips, bands, steps, final_nodes = 755_021, 827_858, 2_668_970, 816_102
BAR = 8.05
ms = lambda cnt, ns: cnt * ns / 1e6  # noqa: E731

print('== Pass-1 increment ==')
print(f'record has no room for the rank: u16 = byte<<8 | length, length <= 127 (src/runs.rs:30,145-147): 1 spare bit')
lo, hi = ms(records, 2 * 0.006), ms(records, 2 * 0.062)
print(f'carry MTF rank: +1 B write (front end) +1 B read (Pass 1) per record at 0.006..0.062 ns/B: {lo:.2f}..{hi:.2f} ms')
print(f'recompute rank in Pass 1 instead (mtf_ssse3 2.84 ns/sym, catalogue): {ms(records, 2.84):.2f} ms')
print(f'one table lookup per record for any table-driven window rule: dependent L1 1.024 ns -> {ms(records, 1.024):.2f} ms;'
      f' MLP L1 0.67 ns -> {ms(records, 0.67):.2f} ms (each alone above the {BAR} bar)')
print(f'Pass-1 floor room (stale 2.046 vs floor 1.065 10T): {ms(records, 2.046 - 1.065):.2f} ms (allowance, unrealised)')

print('\n== W = 0 decisions (per-byte state) ==')
cuts = bands - final_nodes
print(f'R membership, D-rank, f_s, I-rank/thin-queue order, mark, rA_id class, record cuts: computed by Open Pass 1 now '
      f'(src/open.rs:370-438,457-574): removable 0')
print(f'bucket-boundary band cuts = bands - final nodes = {cuts:,}: at seal price 11.68 -> {ms(cuts, 11.68):.3f} ms; at '
      f'P10.2 control 20 ns -> {ms(cuts, 20):.3f} ms (upper bounds)')

print('\n== bounded windows, free evaluation (CA-W, unrealisable allowance) ==')
Ws = [1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096, 16384]
phi = {  # agg8.txt (8 blocks pooled) and cthin8.txt
    'pidx': [0.0323, 0.0430, 0.0789, 0.1292, 0.2906, 0.5023, 0.8790, 1.5715, 3.1178, 11.9260, 36.0900, 60.3868],
    'steps': [0, 0, 0, 0, 0, 0.0021, 0.0149, 0.0845, 0.3079, 2.1070, 7.3954, 14.5844],
    'bands': [0, 0, 0, 0, 0, 0.0070, 0.0492, 0.2778, 0.9950, 6.6554, 22.2199, 42.5447],
    'rows': [0, 0, 0, 0, 0, 0.0009, 0.0162, 0.1091, 0.5003, 4.8811, 17.3018, 44.0301],
    'lit': [0.0041, 0.0146, 0.0280, 0.0620, 0.1383, 0.2870, 0.5640, 1.0591, 2.1003, 7.9544, 24.8291, 62.4953],
    'csel': [0] * 10 + [0.6750, 5.0145],
}
print('W\tarena(8.82xPIDX)\telim(29.35xsteps)\tseal(9.67xbands)\twiring(8.99xrows)\tliteral(15.27xLIT)\t'
      'C-thin(6.06xsel)\t+cuts 0.235\ttotal\tvs bar')
for k, W in enumerate(Ws):
    parts = [8.82 * phi['pidx'][k], 29.35 * phi['steps'][k], 9.67 * phi['bands'][k], 8.99 * phi['rows'][k],
             15.27 * phi['lit'][k], 6.06 * phi['csel'][k]]
    parts = [p / 100 for p in parts]
    tot = sum(parts) + ms(cuts, 20)
    print(f'{W}\t' + '\t'.join(f'{p:.3f}' for p in parts) + f'\t0.235\t{tot:.2f}\t{"above" if tot > BAR else "below"}')
print('literal lever needs phi_LIT >= 8.05/15.27 = {:.1%} even at zero cost (gross bound); measured 62.5% only at W=16384'
      .format(BAR / 15.27))
print('cost-free 10 GB/s: Runs->Output needs 69.74 ms net CPU saving (prices.md section 0)')
