"""Read every frozen comparison row; no selection or timing reruns."""
import csv
import json
from pathlib import Path
import statistics

ROOT = Path(__file__).resolve().parent
FAMILIES = {'text': 15, 'runs': 1, 'pattern': 22, 'random': 3, 'records': 3}
ARMS = ['reference', 'eval', 'dedup']
processes = {row['name']: row for row in map(json.loads, (ROOT / 'data/processes.jsonl').read_text().splitlines())}
rows_out = []
for family, blocks in FAMILIES.items():
    rows = list(csv.DictReader((ROOT / f'data/{family}.tsv').open(), delimiter='\t'))
    assert len(rows) == blocks * 5 * 3, (family, len(rows))
    assert all(row['exact'] == 'true' for row in rows)
    keys = {(int(row['round']), int(row['block']), row['arm']) for row in rows}
    assert keys == {(round_, block, arm) for round_ in range(5) for block in range(blocks) for arm in ARMS}
    totals = {arm: [sum(int(row['total_ns']) for row in rows if row['arm'] == arm and int(row['round']) == round_) for round_ in range(5)] for arm in ARMS}
    spread = max(totals['reference']) / min(totals['reference'])
    stable = spread <= 1.15 and processes[family]['cpu_wall'] >= .90
    for arm in ARMS:
        ratios = [value / ref for value, ref in zip(totals[arm], totals['reference'])]
        rows_out.append(dict(family=family, arm=arm, blocks=blocks,
            median_total_ms=statistics.median(totals[arm]) / 1e6,
            median_paired_ratio=statistics.median(ratios), min_ratio=min(ratios), max_ratio=max(ratios),
            reference_max_min=spread, cpu_wall=processes[family]['cpu_wall'], stable=stable,
            round_total_ns=totals[arm], round_ratio=ratios))
summary = {'rows': rows_out, 'verdict': {}}
for arm in ['eval', 'dedup']:
    rows = [row for row in rows_out if row['arm'] == arm]
    if not all(row['stable'] for row in rows):
        verdict = 'UNRESOLVED_SHARED_VM_STABILITY'
    elif all(row['median_paired_ratio'] < .95 and row['max_ratio'] < 1 for row in rows):
        verdict = 'EXPLORATORY_VM_REDUCTION'
    else:
        verdict = 'NO_GENERAL_SPEEDUP'
    summary['verdict'][arm] = verdict
with (ROOT / 'data/summary.json').open('w') as out:
    json.dump(summary, out, indent=2)
    out.write('\n')
print('family arm median_ms median_ratio min_ratio max_ratio reference_spread cpu/wall stable')
for row in rows_out:
    print(row['family'], row['arm'], *(f'{row[key]:.4f}' for key in ['median_total_ms', 'median_paired_ratio', 'min_ratio', 'max_ratio', 'reference_max_min', 'cpu_wall']), row['stable'])
print(summary['verdict'])
