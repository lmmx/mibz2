import csv
import statistics
import sys

rows = list(csv.DictReader(sys.stdin))
for name in sorted(set(x['case'] for x in rows)):
    group = [r for r in rows if r['case'] == name]
    controls = []
    for mode in ('false', 'true'):
        samples = [r for r in group if r['guarded'] == mode]
        if not samples:
            continue
        assert len(samples) == 9
        print(name, mode, 'map B', samples[0]['map_bytes'], 'out B', samples[0]['out_len'],
              'capacity', samples[0]['out_capacity'], 'median build / consumer / total µs',
              *(statistics.median(int(s[key]) for s in samples)/1000
                for key in ('build_ns', 'consume_ns', 'total_ns')))
        controls.append({s['round']: int(s['total_ns']) for s in samples})
    a, b = controls
    print('wins', sum(b[i] < a[i] for i in a), 'paired median ratio',
          round(statistics.median(b[i]/a[i] for i in a), 4))
