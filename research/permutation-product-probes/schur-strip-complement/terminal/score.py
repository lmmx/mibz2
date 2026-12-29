"""Check invariants and compare the three complete rotating sweeps."""
from statistics import median
from pathlib import Path
import sys

if not __debug__:
    raise RuntimeError("Assertions must be enabled")
path = Path(sys.argv[1])
source = path.read_text().splitlines()
fields = ('id puts bytes final_puts final_bytes pairs saved stores avoided stop '
          'cuts cut_bytes tags bands spell arena').split()
rows = []
times = {}
for line in source:
    kind, *args = line.split()
    if kind == 'block':
        row = dict(zip(fields, map(int, args), strict=True))
        assert row['id'] == len(rows) + 1
        assert row['pairs'] <= row['final_puts'] <= row['puts']
        assert row['cuts'] >= row['pairs'] and row['cut_bytes'] >= row['saved']
        assert row['stop'] == 256 + row['bytes'] - row['saved'] + row['pairs']*8
        rows.append(row)
    elif kind == 'time':
        r, mode, *ns = map(int, args)
        assert len(ns) == 3 and min(ns) > 0 and (r, mode) not in times
        times[r, mode] = ns
assert len(rows) == 233
assert sum(x['puts'] for x in rows) == 1647746
assert sum(x['bytes'] for x in rows) == 32908218
assert sum(x['bands'] for x in rows) == 827858
assert any(s.startswith('verified ') for s in source)
audit = path.with_name('audit.txt').read_text().splitlines()
stops = {4: [], 5: [], 6: []}
headers = [0] * len(rows)
for line in audit:
    kind, *args = line.split()
    if kind == 'stop':
        mode, stop, limit, nodes = map(int, args)
        assert 256 <= stop <= limit <= 1 << 19
        stops[mode].append((stop, limit, nodes))
    elif kind == 'escape':
        idx, n, pair = args
        assert pair == 'true' and int(n) >= 8191
        headers[int(idx)-1] += 4
assert stops[4] == stops[5]
for row, flat, pair, head in zip(rows, stops[4], stops[6], headers, strict=True):
    assert flat[1:] == pair[1:]
    assert flat[0] == 256 + row['bytes'] + head
    assert pair[0] == row['stop']
    row['stock'] = flat[0]
    row['header'] = head
    row['nodes'] = flat[2]
fields.extend(['header', 'nodes'])
for name, panel in [('all', rows), ('held', rows[117:])]:
    sums = {k: sum(row[k] for row in panel) for k in fields[1:]}
    print(name, sums)
    print('peak stock / pair / arena', max(x['stock'] for x in panel),
          max(x['stop'] for x in panel), max(x['arena'] for x in panel))
    print('net payload and source-level store savings',
          sums['saved']+sums['header']-8*sums['pairs'],
          sums['avoided']+sums['header']-8*sums['pairs'])
assert len(times) == 30
for i, key in enumerate(('decode', 'construct', 'held')):
    print(key, 'median ms', [round(median(times[r, m][i] for r in range(1,10))/1e6, 3)
                             for m in range(3)])
    for m, ref in [(1,0),(2,0),(2,1)]:
        ratios = [times[r,m][i]/times[r,ref][i] for r in range(1,10)]
        print(key, m, '/', ref, 'median', round(median(ratios), 5),
              'wins', sum(x < 1 for x in ratios), '/ 9')
