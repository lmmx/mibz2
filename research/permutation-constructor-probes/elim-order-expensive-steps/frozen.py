"""Attempt 7's frozen rule over the frozen run's TSVs."""
import csv, collections, sys
D = sys.argv[1]
def rows(p): return list(csv.DictReader(open(p), delimiter='\t'))
verdicts = {}
for corpus in ('wiki', 'held'):
    o = rows(f'{D}/frozen-{corpus}-orders.tsv'); p = rows(f'{D}/frozen-{corpus}-prepass.tsv'); fr = rows(f'{D}/frozen-{corpus}-fronts.tsv')
    S = collections.defaultdict(float)
    for x in o:
        S[(x['arm'], 'bm8')] += float(x['bm8_ns']); S[(x['arm'], 'v6b')] += float(x['v6b_ns']); S[(x['arm'], 'steps')] += float(x['steps']); S[(x['arm'], 'puts')] += float(x['puts'])
    for x in p:
        for k in ('bm8_ns', 'detect_ns', 'contract_ns', 'main_ns', 'total_ns'): S[('pp', k)] += float(x[k])
    for x in fr:
        for k in ('bm8_ns', 'two_ns', 'seq_ns'): S[('fr', k)] += float(x[k])
    base = S[('orig', 'bm8')]
    det = S[('pp', 'detect_ns')]
    out = {
        'sig': ((S[('sig', 'bm8')] + det) / base, S[('sig', 'bm8')] / base),
        'dfdesc': ((S[('dfdesc', 'bm8')] + det) / base, S[('dfdesc', 'bm8')] / base),
        'prepass': (S[('pp', 'total_ns')] / S[('pp', 'bm8_ns')], S[('pp', 'main_ns')] / S[('pp', 'bm8_ns')]),
        'two-fronts': (S[('fr', 'two_ns')] / S[('fr', 'bm8_ns')], S[('fr', 'two_ns')] / S[('fr', 'bm8_ns')]),
    }
    print(f'{corpus}: blocks {len(o) // 3}, shipped BM8 {base / 1e6:.2f} ms, detection {det / 1e6:.2f} ms ({det / base:.3f})')
    for a in ('sig', 'dfdesc'):
        print(f'  {a:10s} steps {S[(a, "steps")] / S[("orig", "steps")] - 1:+.3f} puts {S[(a, "puts")] / S[("orig", "puts")] - 1:+.3f} '
              f'V6b kernel {S[(a, "v6b")] / S[("orig", "v6b")]:.3f}')
    for a, (charged, kern) in out.items():
        print(f'  {a:10s} charged {charged:.3f}  kernel-only {kern:.3f}')
        verdicts.setdefault(a, []).append(charged <= 0.97)
print('ADVANCE:', [a for a, v in verdicts.items() if all(v)] or 'none -> STOP')
