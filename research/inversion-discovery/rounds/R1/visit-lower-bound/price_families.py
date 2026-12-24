"""price the measured retained-set families at primitive floors (x1 ms, m-ratio scaling of the 20-block sample).
tour decoder (emits words):  V*(chase .9326 + wire .2151 + spell .830) + P_rl_adj*seal 5.9209
                             + long*(word_copy_long_exit 14.11 - word_copy_le16 .52) + Lam*put_byte .095
navigation tour (copy constructor, no words): V*(.9326+.2151) + P_rl_unl*5.9209 [+ V*.2151 time bookkeeping]
conditional (Open arena law, census: init_nodes >= 2 strips on 233/233): + (k-1)*elim_construct 7.7853"""
import json
R = [json.loads(l) for f in ('counts.jsonl', 'counts_b.jsonl') for l in open(f)]
R2 = {json.loads(l)['id']: json.loads(l) for l in open('counts2.jsonl')}
s = 26567581 / sum(r['m'] for r in R)
fams = ['open8', 'open16', 'open32', 'open64', 'open16+strip_heads', 'runstarts', 'fbucket_34', 'lzA_starts', 'Roff_a0', 'Roff_a1']
rows = []
for f in fams:
    t = {}
    for r in R:
        d = r['tour'][f] if f in r['tour'] else R2[r['id']][f]
        for k, v in d.items():
            t[k] = t.get(k, 0) + v
    x = {k: v * s for k, v in t.items()}
    tour = (x['V'] * (0.9326 + 0.2151 + 0.830) + x['P_rl_adj'] * 5.9209 + x['long'] * (14.11 - 0.52) + x['Lam'] * 0.095) / 1e6
    nav = (x['V'] * (0.9326 + 0.2151) + x['P_rl_unl'] * 5.9209) / 1e6
    arena = (x['k'] - 1) * 7.7853 / 1e6
    rows.append(dict(family=f, V_M=round(x['V'] / 1e6, 2), k_M=round(x['k'] / 1e6, 3), P_rl_adj_M=round(x['P_rl_adj'] / 1e6, 3),
                     D_M=round(x['D'] / 1e6, 3), Lam_M=round(x['Lam'] / 1e6, 2), long_M=round(x['long'] / 1e6, 3),
                     V_minus_D_plus_Lam_M=round((x['V'] - x['D'] + x['Lam']) / 1e6, 2),
                     tour_floor_ms=round(tour, 1), nav_floor_ms=round(nav, 1), nav_bookkeep_ms=round(nav + x['V'] * 0.2151 / 1e6, 1),
                     arena_cond_ms=round(arena, 1)))
for r in rows:
    print(json.dumps(r))
json.dump(rows, open('families_priced.json', 'w'), indent=1)
