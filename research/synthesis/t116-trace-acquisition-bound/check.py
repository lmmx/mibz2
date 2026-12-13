#!/usr/bin/env python3
"""Check the warm-start lemma and reduce pinned receipts; no schedule search."""
import csv
import hashlib
import itertools
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / 'docs/journal/2026-12-08-routing-and-spelling/open_walk_skip'


def misses(trace, capacity, initial=()):
    cache = list(initial)  # oldest first
    count = 0
    for line in trace:
        if line in cache:
            cache.remove(line)
        else:
            count += 1
            if len(cache) == capacity:
                cache.pop(0)
        cache.append(line)
    return count


def finite_check():
    cases = 0
    sharp = []
    for capacity in range(1, 4):
        states = [state for size in range(capacity + 1)
                  for state in itertools.permutations(range(4), size)]
        maximum = 0
        for length in range(7):
            for trace in itertools.product(range(4), repeat=length):
                cold = misses(trace, capacity)
                for state in states:
                    gain = cold - misses(trace, capacity, state)
                    assert 0 <= gain <= min(capacity, len(set(trace)))
                    maximum = max(maximum, gain)
                    cases += 1
        assert maximum == capacity
        sharp.append(maximum)
    return {'cases': cases, 'capacities': [1, 2, 3],
            'alphabet': 4, 'max_length': 6, 'maximum_warm_credit': sharp}


def read(name):
    path = SOURCE / name
    with path.open(newline='') as stream:
        rows = [{key: int(value) for key, value in row.items()}
                for row in csv.DictReader(stream)]
    return rows, hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    orders, order_hash = read('anchor_order.csv')
    layouts, layout_hash = read('fold_layout.csv')
    order_columns = [key for key in orders[0] if key == 'spread' or key.startswith('h')]
    assert len(order_columns) == 129
    assert len(orders) == 233
    assert len(layouts) == 9 * len(orders)
    rows = []
    for row in orders:
        compulsory = row['cold']
        assert compulsory == (row['m'] + 15) // 16
        # Contiguous edge lines map modulo 1024. Each set's arbitrary initial
        # contents can save at most its first min(ways, distinct) cold fills.
        warmth = sum(min(4, (compulsory + 1023 - s) // 1024)
                     for s in range(1024))
        oracle = min(row[key] for key in order_columns)
        lower = compulsory + max(0, oracle - warmth)
        rows.append({'block': row['block'], 'crc': row['crc'],
                     'prepass_compulsory': compulsory,
                     'stock_edge_fills': row['h0s1'],
                     'oracle_cold_edge_fills': oracle,
                     'warm_credit_cap': warmth,
                     'paid_edge_lower_bound': lower,
                     'paid_edge_refill_lower_bound': lower - compulsory,
                     'excess_over_stock_edge': lower - row['h0s1']})
    totals = {key: sum(row[key] for row in rows)
              for key in rows[0] if key not in ('block', 'crc')}
    fixed = [row for row in layouts if row['dict_shift'] == row['storage_shift'] == 0]
    assert {(r['block'], r['crc']) for r in fixed} == {(r['block'], r['crc']) for r in orders}
    for row in layouts:
        assert row['total'] == row['edge'] + row['dict'] + row['storage']
    mixed = {key: sum(row[key] for row in fixed) for key in ('edge', 'dict', 'storage', 'total')}
    sensitivity = []
    for d, s in itertools.product((0, 341, 683), repeat=2):
        group = [r for r in layouts if (r['dict_shift'], r['storage_shift']) == (d, s)]
        sensitivity.append({'dict_shift': d, 'storage_shift': s,
                            **{key: sum(r[key] for r in group)
                               for key in ('edge', 'dict', 'storage', 'total')}})
    assert totals['excess_over_stock_edge'] > 0
    receipt = {
        'verdict_edge_only_full_trace_family': 'STOP',
        'verdict_mixed_traffic_and_dependent_time': 'UNSEPARATED',
        'finite_check': finite_check(),
        'input_sha256': {'anchor_order.csv': order_hash, 'fold_layout.csv': layout_hash},
        'blocks': len(rows), 'schedule_family': len(order_columns),
        'edge_totals': totals,
        'blocks_with_strict_positive_lower_excess': sum(r['excess_over_stock_edge'] > 0 for r in rows),
        'fixed_layout_mixed_stock': mixed,
        'mixed_nonedge_budget_after_edge_lower_bound': mixed['total'] - totals['paid_edge_lower_bound'],
        'layout_sensitivity_stock_only': sensitivity,
    }
    out = Path(__file__).resolve().parent
    with (out / 'per-block.csv').open('w', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
