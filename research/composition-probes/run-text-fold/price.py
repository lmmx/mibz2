"""Machine-price screens, never target timings. Invoke in this directory."""
import csv
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path('../../cost-map').resolve()))
from plan import CostPlanner, IdeaSpec

planner = CostPlanner(release='0.5.35')
ft = planner.rp['first_touch']
fresh = planner.c1['out_bytes_all'] / ft['page_bytes'] * (
    ft['kernel_cycles_per_page'] + ft['user_cycles_per_page']) / planner.ghz_10t / 1e6


def price(name):
    return planner.atlas_primitives[name]['ns_10t']


def forecast(construct, emit=0):
    return planner.predict(IdeaSpec(constructor_override_x1_ms=construct,
                                    consumer_override_x1_ms=fresh+emit), '10t_direct')


def screen(a, name, construct, emit=0):
    t = forecast(construct, emit)
    delta = t['baseline']['wall_ms'] - t['predicted']['wall_ms']
    print(f'{name:28s} C={construct:8.2f} E={emit:8.2f} wall={t["predicted"]["wall_ms"]:8.2f} '
          f'save={delta:8.2f} shifted138={138-delta:8.2f}')


def main():
    base = list(csv.DictReader(open('../../cost-map/results/block-costs.tsv'), delimiter='\t'))
    seen = set()
    total = Counter()
    for group in ('train', 'test', 'c00', 'c07'):
        counts = Counter()
        rows = list(csv.DictReader(open(group+'.csv')))
        for row in rows:
            a = {k: int(v) for k, v in row.items()}
            if group in ('train', 'test'):
                i = a['id']
                assert i not in seen
                seen.add(i)
                for k, l in [('open','is_open'),('n','n'),('out','out_bytes')]:
                    assert int(base[i][l]) == a[k], (i,k,base[i][l],a[k])
                if a['open']:
                    assert int(base[i]['m']) == a['m']
            if a['open']:
                assert a['period'] == a['n']
                counts.update(a)
        print(group, len(rows), dict(counts))
        if group in ('train','test'):
            total.update(counts)
    assert len(seen)==431 and total['open']==233
    print('combined Open',dict(total))
    print('fresh x1',fresh,'baseline',forecast(0)['baseline']['wall_ms'])
    for target in (20,138-83.88,forecast(0)['baseline']['wall_ms']-83.88):
        lo,hi=0.,300.
        for _ in range(35):
            mid=(lo+hi)/2
            t=forecast(mid)
            if t['baseline']['wall_ms']-t['predicted']['wall_ms'] >= target:
                lo=mid
            else:
                hi=mid
        print(f'save {target:.3f} ms -> C+E x1 <= {lo:.4f} ms, '
              f'{lo*1e6/total["r"]:.4f} ns/run, {lo*1e6/(total["j"]-233):.4f} ns/junction')
    b=total['b']/1e6
    j=(total['j']-233)/1e6
    p=(total['p']-233)/1e6
    r=total['r']/1e6
    n=total['n']/1e6
    print('cores x1 ms, C and E exclude retained front, settlement, fresh and fallback')
    screen(total,'free C+E',0)
    screen(total,'one L2 hop per message',b*price('rand_hop_mlp_open_l2'))
    print('explicit messages 16B read + write GB x1',32*b/1000)
    screen(total,'ordered seam only',p*price('interval_isect'))
    screen(total,'scalar junction only',j*price('elim_step_l2_v6'))
    screen(total,'scalar junction + inline put',j*(price('elim_step_l2_v6')+price('put_inline_le16')))
    screen(total,'scalar junction + strip init',j*price('elim_step_l2_v6')+r*price('elim_construct_strip'))
    screen(total,'compact binary DAG one hop',0,(n-233/1e6)*price('rand_hop_mlp_open_l2'))
    screen(total,'erased but hash all pairs',p*price('hash_intern_word'))


if __name__=='__main__':
    main()
