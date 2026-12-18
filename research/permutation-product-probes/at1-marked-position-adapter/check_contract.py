"""Small contract falsifiers supplementary to check.py's frozen exhaustive suite."""
import importlib.util
import json
from pathlib import Path

spec = importlib.util.spec_from_file_location('adapter', Path(__file__).with_name('check.py'))
adapter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(adapter)

invalid = [([], 0, None), ([(0, 0)], 0, None), ([(0, 2)], 0, None),
           ([(0, 1), (0, 1)], 0, None), ([(0, 1), (1, 1)], 2, None),
           ([(1, 1), (0, 1)], 0, [0])]
for runs, primary, selected in invalid:
    try:
        adapter.solve(runs, primary, selected)
    except ValueError:
        pass
    else:
        raise AssertionError((runs, primary, selected))

fixture = adapter.records_from_text(tuple(map(ord, 'abcd')))
result = adapter.solve(*fixture[:2])
row, naive_length = 1, 0
while True:
    naive_length += 1
    nxt = result['psi'][row]
    if nxt == 0 or result['psi'][row - 1] + 1 != nxt:
        break
    row = nxt
assert naive_length == 3
assert result['tuples'][1][0] == 1 and result['true_circular_lce'][1] == 0

selected_checks = 0
for text in ('abcabcxabcabcy', 'banana', 'mississippi', '101', 'acca', 'babc'):
    records, primary, _ = adapter.records_from_text(tuple(map(ord, text)))
    heads, _, _ = adapter.prepare(records)
    for selected in ([], *([h] for h in heads[1:]), heads[1::2], heads[1:]):
        adapter.solve(records, primary, selected)
        selected_checks += 1
print(json.dumps({'invalid_inputs_rejected': len(invalid),
                  'minimal_mark_selected_checks': selected_checks,
                  'abcd_adjacency_only_span': naive_length,
                  'abcd_labelled_chain_length': result['tuples'][1][0],
                  'abcd_true_lce': result['true_circular_lce'][1]}, indent=2))
