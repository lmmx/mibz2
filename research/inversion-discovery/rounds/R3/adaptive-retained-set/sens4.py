"""Price sensitivity of the post-seal width-rule contraction (contract4_8.jsonl totals; no recomputation)."""
import json, sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
import sys as _s
FILES = _s.argv[1:] or ['contract4_8.jsonl']
tot = {}
msum = 0
for l in (x for fn in FILES for x in open(fn)):
    if l.startswith('#'):
        if 'TOTAL' in l: msum += int(l.split('m=')[1].split()[0])
        continue
    d = json.loads(l)
    if 'block' not in d: continue
    t = tot.setdefault(d['K'], {})
    for k, v in d.items():
        if k in ('block', 'K'): continue
        t[k] = t.get(k, 0) + v
sc = 26567581 / msum
print('files', FILES, 'm', msum)
VIS_NOSPELL = S.CH + S.WI_M
def net(t, link=7.4, rec=5.92, rule=0.282, wordp='copy', wire_b=S.WI_B, compact=0.0, visit=S.VISIT, probe=1.33):
    sav = visit * t['d_m'] + S.SP_L * t['d_long'] + wire_b * t['d_bands']
    words = (S.WCOPY * t['new_words'] if wordp == 'copy' else 5.55 * t['nw_short'] + 13.8 * t['nw_long']) + S.WBYTE * t['new_word_bytes']
    cost = probe * t['bands0'] + link * t['links'] + 0.282 * t['S_runs'] + rec * t['created'] + words + rule * t['thin_runs'] \
        + compact * (t['bands0'] + t['created'])
    return (sav + cost) * sc / 1e6
V = {
 'base (link 7.4, rec 5.92, rule 0.282/thin run, copy words, wire 3.76/band)': {},
 'rule fused (F: 0 ns)': dict(rule=0.0),
 'rule fused + rec 4.17 (le16 write + 1 mispredict)': dict(rule=0.0, rec=4.17),
 'rule fused + rec 4.17 + link 5.0': dict(rule=0.0, rec=4.17, link=5.0),
 'link 10.0 (P9 ~8-10 ns per interval-walk event)': dict(link=10.0),
 'put prices for new words': dict(wordp='put'),
 '+ compaction 0.52/record': dict(compact=0.52),
 'wire_band 8.65 (microbench) for d_bands': dict(wire_b=8.65),
 'no spell m-share credit (visit = chase + wiring m-share)': dict(visit=VIS_NOSPELL),
 'all conservative (put, compact, wire 8.65, link 10)': dict(wordp='put', compact=0.52, wire_b=8.65, link=10.0),
 'all favourable (rule 0, rec 4.17, link 5.0, copy)': dict(rule=0.0, rec=4.17, link=5.0),
}
Ks = [5, 6, 7, 8, 9, 10, 12, 14]
print('x1 ms net (negative = saving); bar = -8.05')
print(f"{'variant':72s}" + ''.join(f'{"K="+str(k):>8s}' for k in Ks))
for name, kw in V.items():
    print(f'{name:72s}' + ''.join(f'{net(tot[k], **kw):8.2f}' for k in Ks))
# decisive per-removed-visit distribution at the base prices
print()
print('per removed visit (ns), base prices:  K | removed visits x1 | saving/visit | link | records | rule | probe | words+trim | margin')
for k in Ks:
    t = tot[k]; rv = -t['d_m']
    sav = -(S.VISIT * t['d_m'] + S.SP_L * t['d_long'] + S.WI_B * t['d_bands']) / rv
    print(f"  K={k:2d} {rv*sc/1e6:6.2f}M  {sav:5.2f}  {7.4*t['links']/rv:5.2f}  {5.92*t['created']/rv:5.2f}  {0.282*t['thin_runs']/rv:5.2f}  "
          f"{1.33*t['bands0']/rv:5.2f}  {(S.WCOPY*t['new_words']+S.WBYTE*t['new_word_bytes']+0.282*t['S_runs'])/rv:5.2f}  "
          f"{-net(t)/ (rv*sc/1e6):5.2f}")
