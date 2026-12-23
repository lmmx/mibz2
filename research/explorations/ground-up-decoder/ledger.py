"""Per-primitive ledger: counts_x1 x measured atlas_primitives (10-thread prices) and the three design bounds."""
import json
D = json.load(open('/home/user/mibz2/research/cost-map/results/i9-prices.json'))
c = D['counts_x1']; P = D['atlas_primitives']
p = lambda k: P[k]['ns_10t']
ms = lambda cnt, ns: cnt * ns / 1e6
m, n, strips, long_ = c['m'], c['n'], c['strips'], c['long_spells']
L = {}
L['huffman']   = ms(c['huff_syms'], p('huff_sym'))
L['mtf_rle2']  = ms(c['mtf_runs'], p('mtf_run'))
L['pass1']     = ms(c['mtf_runs'] - strips, p('pass1_thin_run')) + ms(strips, p('pass1_thick_strip'))
L['induction'] = (ms(c['steps'], p('elim_step_l2_prod')) + ms(c['puts'], p('put_inline_le16')) + ms(c['put_bytes'], p('put_byte'))
                  + ms(strips, p('elim_construct_strip')) + ms(c['bands'], p('elim_seal_band')) + ms(c['bands_long'], p('elim_seal_long_band')))
L['wiring']    = ms(m, p('wire_row')) + ms(c['bands'], p('wire_band'))
L['chase']     = ms(m, p('rand_hop_mlp_open_l2'))
L['spelling']  = ms(m - long_, p('word_copy_le16')) + ms(long_, p('word_copy_long_exit'))
L['settle']    = ms(c['out_bytes'], p('settle_l1_byte'))
tot = sum(L.values())
print('LEDGER (x1 pass, 10-thread CPU ms):')
for k, v in L.items(): print('  %-10s %7.1f  %4.1f%%' % (k, v, 100 * v / tot))
print('  %-10s %7.1f   (measured stage-counters 10t_par_fused ~ 1070/4 = 267 incl. magic 6)' % ('TOTAL', tot))
wall_per_cpu = 0.102                      # wall ~ CPU x 0.100-0.104 at 10 threads (journal cost map)
print('  wall estimate x4: %.1f ms (A1 retained-ranks default measured 94.5, 10t_par_fused 109.1)' % (tot * 4 * wall_per_cpu))
budget_wall = 83.88
print('  CPU/x1 needed for 83.88 ms wall: %.1f -> %.1f%% below ledger' % (budget_wall / wall_per_cpu / 4, 100 * (1 - budget_wall / wall_per_cpu / 4 / tot)))
print('  fresh api_s 143.6 ms: needs %.1f%% off wall; best warm 94.49 ms: %.1f%% off' % (100 * (1 - 83.88 / 143.6), 100 * (1 - 83.88 / 94.49)))
print()
print('Share of regimes (ledger):')
lit = c['m'] * 0.8158
print('  LONG visits %.2fM cost %.1f ms = %.1f%% of CPU for %.1f%% of bytes; unit %.2f ns for 99.8 B (pure copy %.2f ns, chunk price 0.017/B)'
      % (long_ / 1e6, ms(long_, p('word_copy_long_exit')), 100 * ms(long_, p('word_copy_long_exit')) / tot, 81.0, p('word_copy_long_exit'), 99.8 * 0.017))
print()
# ---- Design A: n hops through run space instead of m hops through the contracted rows
saved = L['induction'] + ms(strips, p('pass1_thick_strip')) + L['wiring']
for name, k in (('L1 hit', 'rand_hop_mlp_open_l1'), ('L2 hit', 'rand_hop_mlp_open_l2')):
    cost = ms(n - m, p(k))                                  # the extra hops over thick rows (thin rows already hopped)
    print('A: extra %.1fM hops at %s %.2f ns = %.1f ms  vs constructor deleted (strip pass1 + induction + wiring) %.1f ms  -> %.2fx' % ((n - m) / 1e6, name, p(k), cost, saved, cost / saved))
# ---- Design B: anchors; best case all chase hops at L1 price
b_gain = ms(m, p('rand_hop_mlp_open_l2') - p('rand_hop_mlp_open_l1'))
print('B: chase headroom if every hop were an L1 hit: %.1f ms = %.1f%% of ledger (anchor placement itself is free: 17,561 singleton seeds < 0.04 ms, dead-ends row 142)' % (b_gain, 100 * b_gain / tot))
# ---- Design C
crc_floor = ms(c['out_bytes'], P['crc_unfused_byte']['ns_10t'])
print('C: settle %.1f ms; CRC-only floor %.1f ms; best case %.1f ms = %.1f%% of ledger' % (L['settle'], crc_floor, L['settle'] - crc_floor, 100 * (L['settle'] - crc_floor) / tot))
