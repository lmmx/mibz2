"""R5 qfree-consumer: charged budgets for consumers (A) inverse-G wiring and (B) Q-free chase (x1 ms, 10T pf).
Counts: x1 totals (map/prices.md s1) and pooled 16-block ratios from agg_16.txt (qfa/qfb). Prices: map/prices.md
rows (i9p:N = i9-prices.json line) or DERIVED as labelled. ms = count x ns / 1e6."""
X = dict(thin=14_386_587, bands=827_858, m=26_567_581, r=15_141_602, records=16_320_934, strips=755_021, n=209_697_662)
# pooled 16-block ratios (agg_16.txt)
seg_per_thin = 1.00386            # store segments = thin entries + straddles (qfa)
strad_per_thin = 0.00386
trans_per_band = 0.97694
B2_lit_per_thin, B2_nl_per_thin = 897_015 / 1_002_539, 109_391 / 1_002_539
B2_bal = 1.0091
L2_open, L2_b8, L2_b12, L2_b32 = 0.2896, 0.4026, 0.6851, 0.6133
# prices (ns)
P = dict(thin_run=0.86,          # pass1_thin_run 10T, i9p:5167 (prices.md s4)
         uop=0.86 / 22,          # DERIVED: shipped thin path 22 uops (docs/site/stages/pass-1.md) -> 0.0391 ns/uop
         wire_row=0.2212, wire_band=3.760,   # wiring stage pf (prices.md s3 row wiring; provisional) = 8.99 ms
         wire_row_i9p=0.214, wire_band_i9p=8.65,  # i9p:5075-5082 (H)
         miss=3.65,              # branch_miss 10T, i9p:5146
         seq_l12=0.006,          # seq_read_l1l2_byte 10T, i9p:4874
         chunk_B=0.017,          # word_copy_chunk32_byte 10T, i9p:4989
         mlp_l2=1.33, mlp_l3=4.45,  # rand_hop_mlp_open_l2 / _l3 10T, i9p:4961 / 4968
         isect=7.4,              # interval_isect 10T, i9p:5089 (M, VM-derived)
         merge=2.74 * 0.389,     # DERIVED proxy: filter_thin_runs VM x pass1 anchor (prices.md s6; R3 pass1-without-arena)
         chase=1.433,            # chase_or_walk pf per visit (prices.md s3)
         radix8=4.1)             # radix_pass_8b 10T, i9p:5118
ms = lambda cnt, ns: cnt * ns / 1e6
lines = []
def L(name, cnt, ns, note):
    v = ms(cnt, ns); lines.append((name, cnt, ns, v, note)); return v
def show(title, items):
    print(f'\n## {title}')
    tot = 0
    for name, cnt, ns, v, note in items:
        print(f'| {name} | {cnt:,.0f} | {ns:.4g} | {v:.2f} | {note} |'); tot += v
    print(f'| **total** | | | **{tot:.2f}** | |')
    return tot

# ---------------- Open's replaced span for (A)
lines.clear()
L('Pass 1 thin path (decode, class, cursor, 32 B iota store, m)', X['thin'], P['thin_run'], 'pass1_thin_run i9p:5167')
L('wiring rows', X['m'], P['wire_row'], 'wiring pf s3 (provisional)')
L('wiring bands', X['bands'], P['wire_band'], 'wiring pf s3 (provisional; measured marginal 3.5-4.0)')
lines.append(('Q scratch zero-fill (7.81 MB)', 7.81e6, 0.045, 0.35, 'pass1_out_zero_byte i9p:5181 (R3 price.txt)'))
L('push_slow queue-chunk mispredicts (0.056/strip)', 0.056 * X['strips'], P['miss'], 'branch_miss i9p:5146 (R3 M5)')
OPEN_A = show('Open span replaced by (A): Pass 1 thin path + Q + wiring', list(lines))

# ---------------- (A1): Pass 1a keeps a thin pass (counters) + 1b
lines.clear()
L('1a thin pass without the queue store (19 of 22 uops)', X['thin'], P['thin_run'] * 19 / 22, 'DERIVED share of pass1_thin_run')
L('1b thin path skeleton (decode, class, per-byte band state, store, m)', X['thin'], P['thin_run'], 'pass1_thin_run i9p:5167')
L('1b extra uops per segment (code OR, 2nd vector, remaining test, masked tail): +6..+10 -> +8', seg_per_thin * X['thin'], 8 * P['uop'], 'DERIVED 0.0391 ns/uop')
L('1b band transitions (one per band per bucket stream)', X['bands'], P['wire_band'], 'as wiring band price (cancels)')
L('1b record re-read (2 B x records, L2/L3 resident)', 2 * X['records'], P['seq_l12'], 'seq_read_l1l2_byte i9p:4874')
A1 = show('(A1) inverse-G wiring with a counting Pass 1a', list(lines))

# ---------------- (A2): strip ranks from the MTF front (CONDITIONAL allowance), 1b is the only thin pass
lines.clear()
L('MTF-side strip rank snapshot: 12 B store + 3 uops per strip (CONDITIONAL: split-flatq SplitMtf exists, #3800)', X['strips'], 12 * P['chunk_B'] + 3 * P['uop'], 'i9p:4989 + DERIVED')
L('1b thin path skeleton', X['thin'], P['thin_run'], 'pass1_thin_run i9p:5167')
L('1b extra uops per segment (+8; range +6..+10)', seg_per_thin * X['thin'], 8 * P['uop'], 'DERIVED')
L('1b band transitions', X['bands'], P['wire_band'], 'as wiring band price (cancels)')
L('1b record re-fetch after construction', 2 * X['records'], P['seq_l12'], 'i9p:4874')
A2 = show('(A2) inverse-G wiring, strip ranks from MTF (CONDITIONAL), single thin pass', list(lines))
A2_lo = A2 - ms(seg_per_thin * X['thin'], 2 * P['uop']); A2_hi = A2 + ms(seg_per_thin * X['thin'], 2 * P['uop'])
ceil_A = OPEN_A - (ms(X['thin'], P['thin_run']) + ms(X['bands'], P['wire_band']))
print(f'\n(A) Open replaced {OPEN_A:.2f}; A1 {A1:.2f} -> saving {OPEN_A - A1:+.2f}; A2 {A2_lo:.2f}..{A2_hi:.2f} -> saving {OPEN_A - A2_hi:+.2f}..{OPEN_A - A2_lo:+.2f}')
print(f'(A) CEILING (1b at the Pass 1 thin-path price, transitions at the wiring band price, MTF snapshot and re-read free): {ceil_A:.2f} ms = wiring rows {ms(X["m"], P["wire_row"]):.2f} + zero-fill 0.35 + push_slow {ms(0.056 * X["strips"], P["miss"]):.2f}; bar 8.05 -> {ceil_A / 8.05:.2f} bar')
ceil_A_i9p = ms(X['m'], P['wire_row_i9p']) + 0.35 + ms(0.056 * X['strips'], P['miss'])
print(f'    with i9p wire_row/wire_band (0.214/8.65) the band term cancels again: ceiling {ceil_A_i9p:.2f} ms')
p8_sort = ms(2 * X['bands'], P['mlp_l2'])
print(f'(A) with P8 bands (row order) the (c, isucc) order needs head[isucc] scatter + loads: 2 x bands x 1.33 = {p8_sort:.2f} ms (CONDITIONAL MLP allowance; radix alternative 2-3 x bands x 4.1 = {ms(2 * X["bands"], P["radix8"]):.2f}-{ms(3 * X["bands"], P["radix8"]):.2f}); Open seal order: 0')

# ---------------- (B2): Q-free chase over row-coordinate entries
OPEN_B = OPEN_A + ms(X['m'], P['chase'])
ent = seg_per_thin * X['thin'] * B2_bal
nl = B2_nl_per_thin * X['thin']
def B2(rs, L2b, ptr_ns_per_entry, ent_ns, extra_uop_visit=5):
    lines.clear()
    L('thin piece placement (per-byte cursor, one record per thin run: Pass 1 skeleton)', X['thin'], P['thin_run'], 'pass1_thin_run i9p:5167')
    L('non-literal entries (band x terminal thin run): I->row step + store', nl, ent_ns, 'merge-step DERIVED .. interval_isect i9p:5089')
    L(f'table compaction into row order ({rs} B records)', ent, rs * P['chunk_B'], 'word_copy_chunk32_byte i9p:4989')
    L('pointers (directory fill + window lookup per entry)', ent, ptr_ns_per_entry, 'DERIVED (R3 M4 directory model)')
    L('directory cells n/16 x 2 B', X['n'] / 16 * 2, P['chunk_B'], 'i9p:4989')
    L('balancing: image-end pointer per entry (8 uops)', ent, 8 * P['uop'], 'DERIVED')
    L('balancing splits (0.91% of entries, one mispredict each)', ent - seg_per_thin * X['thin'], P['miss'], 'i9p:5146')
    L('chase (Open chase stage per visit)', X['m'], P['chase'], 'chase pf s3')
    L('chase extra L2 misses vs Open links (LRU 256 KiB 4-way model; CONDITIONAL)', (L2b - L2_open) * X['m'], P['mlp_l3'] - P['mlp_l2'], 'i9p:4968 - i9p:4961')
    L(f'window compare/select per visit ({extra_uop_visit} uops)', X['m'], extra_uop_visit * P['uop'], 'DERIVED')
    return show(f'(B2) Q-free chase, {rs} B records', list(lines))
b12_hi = B2(12, L2_b12, P['merge'] * 2, P['isect'])
b12_lo = B2(12, L2_b12, 18 * P['uop'], P['merge'] + 0.2)
b8 = B2(8, L2_b8, 18 * P['uop'], P['merge'] + 0.2)
b32 = B2(32, L2_b32, 18 * P['uop'], P['merge'] + 0.2, extra_uop_visit=3)
print(f'\n(B) Open replaced (Pass 1 thin + Q + wiring + chase) {OPEN_B:.2f}; B2@12 {b12_lo:.2f}..{b12_hi:.2f} -> {OPEN_B - b12_hi:+.2f}..{OPEN_B - b12_lo:+.2f}; B2@8 {b8:.2f} -> {OPEN_B - b8:+.2f}; B2@32 inlined {b32:.2f} -> {OPEN_B - b32:+.2f} (L3 overflow at 10T not charged)')
ceil_B = OPEN_A - ms(X['thin'], P['thin_run']) - ms(ent, 5 * P['uop'])
print(f'(B) CEILING (chase no worse than Open, entries/compaction/balancing free, pointers at a 5-uop floor): {ceil_B:.2f} ms ({ceil_B / 8.05:.2f} bar); with the best-layout (8 B) chase L2 penalty {ms((L2_b8 - L2_open) * X["m"], P["mlp_l3"] - P["mlp_l2"]):.2f} ms: {ceil_B - ms((L2_b8 - L2_open) * X["m"], P["mlp_l3"] - P["mlp_l2"]):.2f} ms')
