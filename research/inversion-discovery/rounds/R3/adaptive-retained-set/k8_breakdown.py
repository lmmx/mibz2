"""K=8 post-seal contraction: charged components in x1 ms for each 8-block set and the 16-block union,
plus break-even link prices."""
import json, sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
def load(fns):
    t = {}; m = 0
    for fn in fns:
        for l in open(fn):
            if l.startswith('#'):
                if 'TOTAL' in l: m += int(l.split('m=')[1].split()[0])
                continue
            d = json.loads(l)
            if 'block' not in d or d['K'] != int(sys.argv[1]): continue
            for k, v in d.items():
                if k not in ('block', 'K'): t[k] = t.get(k, 0) + v
    return t, m
for name, fns in (('working 8 (13,75,136,202,240,297,351,413)', ['contract4_8.jsonl']),
                  ('fresh 8 (29,54,137,148,311,337,375,379)', ['contract4_fresh8.jsonl']),
                  ('union 16', ['contract4_8.jsonl', 'contract4_fresh8.jsonl'])):
    t, m = load(fns); sc = 26567581 / m; f = lambda x: x * sc / 1e6
    comp = dict(visits=f(S.VISIT * t['d_m']), long_spells=f(S.SP_L * t['d_long']), wiring_bands=f(S.WI_B * t['d_bands']),
                probe=f(1.33 * t['bands0']), links=f(7.4 * t['links']), trim=f(0.282 * t['S_runs']), records=f(5.92 * t['created']),
                words=f(S.WCOPY * t['new_words'] + S.WBYTE * t['new_word_bytes']), rule=f(0.282 * t['thin_runs']))
    net = sum(comp.values())
    L = f(t['links']); 
    be = lambda target, net_: 7.4 + (-target - net_) / L      # link price at which net == target
    fused = net - comp['rule']
    fused_rec = fused - comp['records'] + f(4.17 * t['created'])
    print(json.dumps(dict(set=name, m=m, x1_scale=round(sc, 3), removed_visits_x1_M=round(-t['d_m'] * sc / 1e6, 3), d_m_pct=round(100 * t['d_m'] / m, 2),
                          d_long=t['d_long'], d_bands=t['d_bands'], created=t['created'], n_links=t['links'], new_words=t['new_words'],
                          **{k: round(v, 2) for k, v in comp.items()}, net=round(net, 2), net_fused=round(fused, 2), net_fused_rec417=round(fused_rec, 2),
                          link_breakeven_base=round(be(8.05, net), 2), link_breakeven_fused=round(be(8.05, fused), 2),
                          link_breakeven_fused_rec417=round(be(8.05, fused_rec), 2),
                          open_span_ms=107.7, body_ms=round(107.7 + net, 2), budget_ms=99.60)))
