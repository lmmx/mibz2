"""Reduce the two preregistered phases and seal training before the first 16-lane run."""

import contextlib
import csv
import io
import json
import os
from statistics import median
import subprocess
import sys

from build import HERE, LANES, sha

sys.path.insert(0, str(LANES))
sys.path.insert(0, str(LANES.parent))
sys.path.insert(0, str(HERE.parent / 't116-i9-counter-qualification'))
import predict
import predict16
import f0_bounds

WIDTHS = {'train': (4, 8), 'test': (8, 16)}
IR = {4: 843205123, 8: 878636552, 16: 875811812}


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2, sort_keys=True, allow_nan=False) + '\n')


def interval(values):
    lo, hi = predict.interval(values)
    return {'median': median(values), 'interval': [lo, hi]}


def wall(rows, key='wall'):
    ratios = [r[1][key] / r[0][key] for r in rows]
    results = interval(ratios)
    lo, hi = results['interval']
    results['verdict'] = 'FASTER' if hi < 1 else 'SLOWER' if lo > 1 else 'UNRESOLVED'
    first, second = ratios[:6], ratios[6:]
    if max(first) < min(second) or max(second) < min(first):
        results['verdict'] = 'WITHHELD: all first-half ratios separated from second-half ratios'
    return results


def collect(out, phase):
    widths = WIDTHS[phase]
    records = json.loads((out / (phase + '.json')).read_text())
    if len(records) != 12:
        raise ValueError('incomplete pair grid')
    groups = []
    for index, pair in enumerate(records):
        if pair['pair'] != index or set(pair['arms']) != set(map(str, widths)):
            raise ValueError('duplicate or missing paired row')
        row = [pair['arms'][str(k)] for k in widths]
        if any(a['wall'] <= 0 for a in row):
            raise ValueError('invalid paired wall')
        groups.append(row)
    return widths, groups


def counts(arm, scope):
    if scope == 'total':
        return arm['total']
    field = {'inclusive': 'walk', 'flat': 'flat'}[scope]
    return {k: value['period_sums'].get(field, 0) for k, value in arm['sampled'].items()}


def qualify(rows, widths):
    """Qualify flat and inclusive instruction ratios independently; keep all raw bounds."""
    sums = [0] * 4
    flat = [0, 0]
    flat_supported = True
    all_instruction_pairs = True
    overhead = {}
    issues = {str(k): {} for k in widths}
    for pair in rows:
        for j, arm in enumerate(pair):
            k = str(widths[j])
            for key, sample in arm['sampled'].items():
                w = sample['period_sums'].get('walk', 0)
                u = sample['period_sums'].get('unresolved', 0)
                if not w or u > .005 * w or not sample['enough_walk_samples']:
                    issues[k][key] = 'ancestry/sample bound'
                overhead.setdefault((k, key), []).append(sample['profiled_wall'] / arm['wall'])
            insn = arm['sampled'].get('instructions')
            if insn is None:
                all_instruction_pairs = flat_supported = False
                issues[k]['instructions'] = 'missing instruction recording'
                continue
            flat_supported &= insn['samples'].get('flat', 0) >= 100_000
            weights = insn['period_sums']
            walk = weights.get('walk', 0)
            sums[2*j] += walk
            sums[2*j+1] += walk + weights.get('unresolved', 0)
            flat[j] += weights.get('flat', 0)
    target = IR[widths[1]] / IR[widths[0]]
    if all_instruction_pairs and sums[0] > 0 and sums[2] > 0:
        bound = f0_bounds.bounds(*sums, target)
    else:
        bound = {'scope_only': 'unavailable', 'reason': 'incomplete matched walk instructions'}
    flat_ratio = flat[1] / flat[0] if all_instruction_pairs and flat[0] else None
    interference = {}
    for (k, key), values in overhead.items():
        value = median(values)
        interference[f'k{k}-{key}'] = value
        if not .95 <= value <= 1.05:
            issues[k][key] = 'median profiled/unprofiled wall outside 5%'
    flat_f0 = 'unavailable'
    if flat_supported and flat_ratio is not None:
        flat_f0 = 'inside' if abs(flat_ratio/target - 1) <= .005 else 'outside'
    return {'inclusive': bound['scope_only'], 'attribution': bound,
            'profiled_wall_ratios': interference, 'event_issues': issues,
            'flat_ratio': flat_ratio, 'flat': flat_f0}


def issues_for(qualification, widths, keys):
    return [f'k{k}-{key}: {issue}' for k in widths
            for key, issue in qualification['event_issues'][str(k)].items() if key in keys]


def k4_miss_price(rows):
    prices = []
    for pair in rows:
        a = counts(pair[0], 'inclusive')
        if a['l2_miss'] <= 0 or a['cycles'] <= a['stalls_l2']:
            raise ValueError('invalid K4 exposed-price denominator')
        prices.append((a['stalls_l2']/a['l2_miss']) *
                      (a['instructions']/(a['cycles']-a['stalls_l2'])))
    return interval(prices)


def forecast_inputs(out, phase, scope, widths, rows):
    csv_path = out / f'{phase}-{scope}.csv'
    with csv_path.open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=['scope', 'pair', 'k', *predict.fields])
        writer.writeheader()
        for n, pair in enumerate(rows):
            for k, arm in zip(widths, pair):
                fields = counts(arm, scope)
                writer.writerow(dict(scope='total' if scope == 'total' else 'walk',
                                     pair=f'{phase}-{n}', k=k, **{v: fields[v] for v in predict.fields}))
    return csv_path


def conditional_input(rows, widths):
    data = {}
    for j, k in enumerate(widths):
        fields = {name: [] for name in (*predict16.COUNTERS, 'uops_issued')}
        for row in rows:
            source = counts(row[j], 'inclusive')
            for name in fields:
                raw = source['stalls_l2' if name == 'stalls_l2_miss' else name]
                fields[name].append(raw / 4)
        data[str(k)] = fields
    return data


def conditional(data, label):
    cfg = {'builds': data, 'i16_over_i8_callgrind': IR[16]/IR[8]}
    capture = io.StringIO()
    with contextlib.redirect_stdout(capture):
        predict16.run(*predict16.load(), data, cfg['i16_over_i8_callgrind'], label)
    return {'input': cfg, 'output': capture.getvalue()}


def reduce_phase(out, phase, lock=None):
    widths, rows = collect(out, phase)
    q = qualify(rows, widths)
    summary = {'pairs': len(rows), 'widths': widths, 'wall': wall(rows), 'F0': q,
               'process_wall': wall(rows, 'process_wall'),
               'phase_sha256': sha(out / (phase + '.json')), 'secant': {}}
    if q['inclusive'] == 'outside' and not issues_for(q, widths, ['instructions']):
        raise ValueError(f'F0 build mismatch, stop before reading outcomes: {q}')
    for scope in ('total', 'flat', 'inclusive'):
        if scope == 'inclusive' and (q['inclusive'] != 'inside' or issues_for(q, widths, predict.fields)):
            summary['secant'][scope] = {'unavailable': 'inclusive attribution or overhead unqualified'}
            continue
        try:
            path = forecast_inputs(out, phase, scope, widths, rows)
            if phase == 'train':
                result = predict.freeze(path)
            else:
                if 'forecast' not in lock['secant'][scope]:
                    raise ValueError('training forecast unavailable')
                frozen = out / f'locked-{scope}.json'
                write(frozen, lock['secant'][scope])
                result = predict.score(frozen, path)
            summary['secant'][scope] = result
        except (KeyError, ValueError) as exc:
            summary['secant'][scope] = {'unavailable': str(exc)}
    conditional_fields = ['cycles', 'instructions', 'stalls_l2', 'pending', 'pending_cycles', 'uops_issued']
    if q['inclusive'] == 'inside' and not issues_for(q, widths, conditional_fields):
        try:
            data = conditional_input(rows, widths)
            if phase == 'test':
                # Fresh eights control drift; calibration stays exactly as locked.
                data = {**lock['conditional']['input']['builds'], '16': data['16']}
            if any(any(s >= c for s,c in zip(v['stalls_l2_miss'],v['cycles']))
                   or min(v['pending_cycles']) <= 0 for v in data.values()):
                raise ValueError('invalid cycle partition or pending denominator')
            summary['conditional'] = conditional(data, phase)
        except (KeyError, ValueError, ZeroDivisionError) as exc:
            summary['conditional'] = {'unavailable': str(exc)}
    else:
        summary['conditional'] = {'unavailable': 'inclusive conditional inputs unqualified'}
    if phase == 'train':
        price_keys = ['cycles', 'instructions', 'stalls_l2', 'l2_miss']
        try:
            if q['inclusive'] != 'inside' or issues_for(q, (4,), price_keys):
                raise ValueError('K4 price inputs unqualified')
            summary['K4_exposed_Ir_per_L2_miss'] = k4_miss_price(rows)
        except (KeyError, ValueError, ZeroDivisionError) as exc:
            summary['K4_exposed_Ir_per_L2_miss'] = {'unavailable': str(exc)}
    diagnostics = {}
    for scope in ('total', 'flat', 'inclusive'):
        for j, width in enumerate(widths):
            counters = [counts(arm[j], scope) for arm in rows]
            if all(c.get('cycles', 0) > c.get('stalls_l2', 0) > 0 for c in counters):
                diagnostics[f'{scope}-k{width}-nonstall_cycles'] = interval(
                    [c['cycles'] - c['stalls_l2'] for c in counters])
            if all(c.get('pending_cycles', 0) > 0 and 'fb_full' in c for c in counters):
                diagnostics[f'{scope}-k{width}-blocked_requests_per_nonempty_cycle'] = interval(
                    [c['fb_full'] / c['pending_cycles'] for c in counters])
    summary['diagnostics'] = diagnostics
    return summary


def seal(out, scratch):
    """Make a self-contained, fsynced Git bundle of both forecasts and their actual inputs."""
    import shutil
    store = scratch / 'forecast'
    store.mkdir()
    for f in [out / 'commit.txt', out / 'train.json', out / 'forecast.json', *out.glob('train-*.csv')]:
        shutil.copyfile(f, store / f.name)
    def git(*args):
        return subprocess.check_output(['git', '-C', store, *args], text=True).strip()
    git('init', '-q', '-b', 'forecast')
    git('add', '.')
    git('-c', 'user.name=Louis Maddox', '-c', 'user.email=louismmx@gmail.com',
        '-c', 'commit.gpgSign=false', 'commit', '-qm', 'Freeze matched four/eight forecasts')
    commit = git('rev-parse', 'HEAD')
    bundle = out / 'forecast.bundle'
    git('bundle', 'create', str(bundle), 'refs/heads/forecast')
    git('bundle', 'verify', str(bundle))
    if git('bundle', 'list-heads', str(bundle)).split()[0] != commit:
        raise ValueError('forecast commit missing from bundle')
    with bundle.open('rb') as file:
        os.fsync(file.fileno())
    with (out / 'forecast-commit.txt').open('x') as file:
        file.write(commit + '\n' + sha(bundle) + '\n')
        file.flush()
        os.fsync(file.fileno())
    fd = os.open(out, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)
    restored = scratch / 'forecast-readback.git'
    subprocess.run(['git', 'clone', '--quiet', '--bare', '--branch', 'forecast', str(bundle), str(restored)], check=True)
    raw = subprocess.check_output(['git', '-C', restored, 'show', commit + ':forecast.json'])
    locked = json.loads(raw)
    if locked['phase_sha256'] != sha(out / 'train.json'):
        raise ValueError('sealed forecast does not identify training input')
    return locked
