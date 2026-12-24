#!/usr/bin/env python3
"""Per-block working-set estimate for all 233 blocks from the candidate's own per-block jsonl (arithmetic only).
tables = 16 B x components + 4 B x non-nested image overlaps + chain bytes + 8 x (max depth + 1) + 8 KiB LONG hash;
stream = 16 B x bands + 16 B x inline16 words + LONG bytes before dedup (upper bound of tape writes)."""
import glob, json
rows = [json.loads(l) for f in sorted(glob.glob('/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233.*.jsonl')) for l in open(f)]
L2 = 256 * 1024
out = []
for r in rows:
    cut = r['strip_span_sum'] - r['strips_nested']
    chain = r['chain_len_sum_nested'] + r['strips_nested']  # strings incl. own byte
    tab = 16 * r['n_comp'] + 4 * cut + chain + 8 * (r['max_depth'] + 1) + 8192
    stream = 16 * r['bands'] + 16 * r['bands_short'] + r['band_word_bytes_long']
    E = r['searches'] + r['jumps']
    out.append((r['id'], tab, stream, E))
E_tot = sum(o[3] for o in out)
for name, f in (('tables > 200 KiB', lambda o: o[1] > 200 * 1024), ('tables > 256 KiB', lambda o: o[1] > L2),
                ('tables + stream > 256 KiB', lambda o: o[1] + o[2] > L2), ('tables + stream > 384 KiB', lambda o: o[1] + o[2] > 384 * 1024)):
    sel = [o for o in out if f(o)]
    print(f'{name}: {len(sel)} blocks, {sum(o[3] for o in sel) / E_tot:.3f} of events')
tabs = sorted(o[1] for o in out)
print('tables KiB min/med/p90/max', round(tabs[0] / 1024, 1), round(tabs[len(tabs) // 2] / 1024, 1), round(tabs[int(0.9 * len(tabs))] / 1024, 1), round(tabs[-1] / 1024, 1))
st = sorted(o[1] + o[2] for o in out)
print('tables+stream KiB min/med/p90/max', round(st[0] / 1024, 1), round(st[len(st) // 2] / 1024, 1), round(st[int(0.9 * len(st))] / 1024, 1), round(st[-1] / 1024, 1))
