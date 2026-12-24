"""Locked P1 comparison. Only count observed rows. No reconstruction from old reports."""
from collections import Counter
from pathlib import Path
import re

from fringeprice import rows
from liftprice import estimate, sums
from price import forecast, fresh, price, screen

P = 8
NEW = ['e01'] + [f'f{i:02}' for i in range(12)]
PREFIX = [f'c{i:02}' for i in range(8)]
PRIMARY = ['train', 'test']
FULL = 209697662
ISECT = price('interval_isect')
HOP = price('rand_hop_mlp_open_l2')


def budget(delta):
    lo, hi = 0., 300.
    for _ in range(55):
        a = (lo + hi) / 2
        t = forecast(a)
        if t['baseline']['wall_ms'] - t['predicted']['wall_ms'] >= delta:
            lo = a
        else:
            hi = a
    return lo


def load(g):
    census = list(rows('external-' + g + '.csv'))
    wanted = {x['id']: x for x in census if x['open']}
    assert len(wanted) == sum(x['open'] for x in census)
    data = [x for x in rows('lift-' + g + '.csv') if x['penalty'] == P]
    assert [x['id'] for x in data] == list(wanted)
    for x in data:
        y = wanted[x['id']]
        assert (x['n'], x['r']) == (y['n'], y['r'])
        assert x['states'] == x['cores'] + x['forced'] <= min(x['left'], x['right'])
        assert x['score'] + P * (x['cores'] - 1) == x['success']
        assert x['m'] == x['cut0'] + x['cut']
        assert 0 <= x['cut0'] + x['success'] - x['n'] <= 1
        assert x['states'] - 1 <= x['volume'] < x['n']
        assert x['long'] <= x['positive'] <= x['m'] <= x['n'] - x['book']
        assert x['r'] <= x['contacts'] <= x['r'] + x['states'] - 1
        assert x['states'] <= x['goodruns'] + x['gaps'] <= x['contacts'] + 2
        assert x['gapped'] <= x['forced']
    return census, data


def independence(census):
    known = [list(rows(f'blind/{g}-crc.csv')) for g in ['primary', 'previous']]
    assert [len(k) for k in known] == [431, 3532]
    old = {x['crc'] for k in known for x in k}
    report = Path('unseen-windows.txt').read_text()
    all_new = []
    for g in NEW:
        a = census[g]
        b = re.search(rf'^{g}: (\d+) whole blocks .*?, (\d+) bytes decoded, every block CRC checked:', report, re.M)
        assert b and tuple(map(int, b.groups())) == (len(a), sum(x['out'] for x in a))
        all_new.extend(a)
    assert '0 windows failed' in report
    seen = Counter(x['crc'] for x in all_new)
    print('CRC exclusion vs 431 primary + 3532 earlier prefix blocks')
    for flag in [1, 0]:
        a = [x for x in all_new if x['open'] == flag]
        k = sum(x['crc'] in old for x in a)
        d = sum(seen[x['crc']] > 1 for x in a)
        t = sum(x['period'] != x['n'] for x in a)
        print('Open' if flag else 'fallback', len(a), 'n', sum(x['n'] for x in a),
              'out', sum(x['out'] for x in a), 'nonprimitive', t, 'prior CRC matches', k,
              'repeated CRC in new set', d)
        if flag:
            assert k == d == t == 0


def counts(data, groups):
    a = Counter()
    for g in groups:
        for x in data[g]:
            a.update(x)
            a['blocks'] += 1
    return a


def costs(a):
    pre, lift, graph, _, emit, _, _, bent, _, _ = estimate(a)
    core = bent - emit
    full = ISECT * a['contacts'] / 1e6
    pooled = ISECT * (a['goodruns'] + a['gaps']) / 1e6
    # Additional terminal map, one serial lift lookup and one positive descriptor.
    c2 = (price('wire_row') * a['m'] + (price('rand_hop_l2_128k') - HOP) * a['states']) / 1e6
    e2 = (HOP * a['positive'] + (price('word_copy_long_exit') - 9.43) * a['long']) / 1e6
    assert abs(core - (pre + lift + graph + (HOP + price('rank_wavefront_op')) * a['gapped'] / 1e6)) < 1e-8
    return core, emit, full, pooled, c2, e2


def main():
    grid = sums(['train'])
    assert P == min(grid, key=lambda p: estimate(grid[p])[5])
    census, data = {}, {}
    for g in PRIMARY + PREFIX + NEW:
        census[g], data[g] = load(g)
    independence(census)
    main = counts(data, PRIMARY)
    assert main['n'] == FULL
    cap = budget(20)
    print('i9 10t_direct 0.5.35, x1 core ms except wall, ns/row and ns/contact')
    print(f"wall base {forecast(0)['baseline']['wall_ms']:.5f}, fresh {fresh:.5f}, "
          f"20ms cap {cap:.5f} ({cap * 1e6/FULL:.6f} ns/row), 54.12ms cap {budget(54.12):.5f}")
    keys = 'blocks n r selected cores forced states left right gapped m book long contacts'.split()
    print('set', *keys, 'pooled | core E fullCE pooledCE strictCE | full/row pooled/row full@volume pooled@volume')
    for name, gs in [('train', ['train']), ('test', ['test']), ('primary', PRIMARY),
                     ('unseen', NEW), ('prefix', PREFIX)] + [(g, [g]) for g in NEW + PREFIX]:
        a = counts(data, gs)
        c, e, f, h, dc, de = costs(a)
        base = c + e
        t, u = base + f, base + h
        print(name, *(a[k] for k in keys), a['goodruns'] + a['gaps'], '|',
              *(f'{x:.5f}' for x in [c, e, t, u, t + dc + de]), '|',
              *(f'{x / a["n"]:.5f}' for x in [t*1e6, u*1e6, t*FULL, u*FULL]))
    # Logical arena volumes for this 64-bit Rust layout. Exclude audit-only
    # sweeps, spare capacity and the owner's row oracle. Count each array once.
    for name, gs in [('primary', PRIMARY), ('unseen', NEW), ('prefix', PREFIX)]:
        size = []
        for g in gs:
            for x in data[g]:
                lift_bytes = (20*x['r'] + 20*x['selected'] + 48*x['cores']
                              + 16*x['depth'] + 5*x['states'] + 4)
                size.append((lift_bytes, 8*x['m'] + x['book']))
        print(name, 'lift arrays and hypothetical 8-byte terminals + book, bytes',
              'sum', *map(sum, zip(*size)), 'max each', *map(max, zip(*size)),
              'max combined', max(map(sum, size)))
    a = main
    c, e, f, h, dc, de = costs(a)
    pre, lift, graph, *_ = estimate(a)
    print(f'primary pre {pre:.6f} lift {lift:.6f} graph {graph:.6f} bent {c-pre-lift-graph:.6f} '
          f'full queue {f:.6f} pooled queue {h:.6f} strict extra C {dc:.6f} E {de:.6f}')
    for name, q in [('full', f), ('pooled', h)]:
        print(f'{name} break-even at 20ms: {(cap-c-e)*ISECT/q:.6f} ns/contact vs {ISECT:.2f}')
    for label, cc, ee in [('free queue diagnostic', c, e), ('run x cell', c+f, e),
                          ('pooled', c+h, e), ('stricter run x cell', c+f+dc, e+de),
                          ('stricter pooled', c+h+dc, e+de)]:
        screen(a, label, cc, ee)
    assert c + e + f > cap and c + e + h > cap
    print('STOP at the locked price gate. All wall values are forecasts.')


if __name__ == '__main__':
    main()
