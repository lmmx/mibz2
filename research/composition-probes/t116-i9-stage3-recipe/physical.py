"""Registered 4/8 training, durable forecast, fresh 8/16 holdout, one target core."""

import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

from build import HERE, ROOT, SCREEN, build, output, source_files
from capture import EVENTS, GROUPS, QUAL, check_event_list, record, stat
from score import WIDTHS, reduce_phase, seal, write

sys.path.insert(0, str(QUAL))
from scope_audit import audit_jumps

# Distinct reproducible randomisations. Jobs are paired by (phase, round, type/event).
SEEDS = {'train': 116048, 'test': 116816}
OBSERVATIONS = ('wall', 'A', 'B', *EVENTS)


def driver_wall(log):
    match = re.search(r'^blocks 431 bytes 838800784 fold f352bf7c8f541e6b ms (\d+\.\d+)$',
                      log, re.M)
    if not match or float(match[1]) <= 0:
        raise ValueError('wrong driver output/CRC fold or wall')
    return float(match[1])


def schedule(phase):
    rng = random.Random(SEEDS[phase])
    for pair in range(12):
        kinds = list(OBSERVATIONS)
        rng.shuffle(kinds)
        jobs = []
        for kind in kinds:
            widths = list(WIDTHS[phase])
            rng.shuffle(widths)
            jobs.extend((kind, width) for width in widths)
        yield pair, jobs


def read(path):
    return Path(path).read_text().strip()


def facts(cpu):
    cpufreq = Path(f'/sys/devices/system/cpu/cpu{cpu}/cpufreq')
    return {'frequency_khz': read(cpufreq / 'scaling_cur_freq'), 'governor': read(cpufreq / 'scaling_governor'),
            'no_turbo': read('/sys/devices/system/cpu/intel_pstate/no_turbo'),
            'siblings': read(f'/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list')}


def target(out):
    info = read('/proc/cpuinfo').split('\n\n')[0]
    cpu_field = dict(line.split(':', 1) for line in info.splitlines() if ':' in line)
    cpu_field = {k.strip(): v.strip() for k, v in cpu_field.items()}
    if (cpu_field['vendor_id'] != 'GenuineIntel' or cpu_field['cpu family'] != '6'
            or cpu_field['model'] != '165' or 'i9-10900K' not in cpu_field['model name']):
        raise ValueError('requires the registered 06-A5 i9-10900K')
    cpu = 2
    if cpu not in os.sched_getaffinity(0):
        raise ValueError('registered logical CPU 2 unavailable')
    os.sched_setaffinity(0, {cpu})
    write(out / 'host.json', {'cpuinfo': cpu_field, 'cpu': cpu, 'regime': facts(cpu),
                              'kernel': os.uname().release, 'passes': 4, 'seeds': SEEDS,
                              'boot_id': read('/proc/sys/kernel/random/boot_id')})
    return cpu


def prepare(width, scratch, files, out):
    binary = build(width, scratch, files, out)
    asm = output('objdump', '-Cd', binary, text=True)
    # The usual Rust demangler is needed to match the root specialisations.
    bad = audit_jumps(asm, width)
    if bad:
        raise ValueError(f'width {width} has unexpected external jumps in a walk root: {bad}')
    return [binary, '4', *files]


def sample_periods(cmd, out):
    """One K4 calibration, before training. No outcome-driven changes or second try."""
    perf_list = output('perf', 'list', '--details', text=True)
    (out / 'perf-list-details.txt').write_text(perf_list)
    (out / 'perf-list-v.txt').write_text(output('perf', 'list', '-v', text=True))
    (out / 'perf-version.txt').write_text(output('perf', 'version', '--build-options', text=True))
    check_event_list(perf_list)
    totals = {}
    deadline = time.monotonic() + 180
    for i, group in enumerate(GROUPS):
        vals, log = stat(cmd, group, out / f'calibration-{i}.csv', deadline)
        driver_wall(log)
        for key, value in vals.items():
            totals.setdefault(key, value)
    # Historically the walk accounts for roughly a quarter of all Ir. Aim for
    # ~600,000 process samples; the measured walk count is the eligibility test.
    return {key: max(1, val // 600_000) for key, val in totals.items()}


def measure(phase, commands, periods, cpu, scratch, out, disabled):
    results = []
    pmu_seconds = 28 * 60
    for pair, jobs in schedule(phase):
        arms = {str(k): {'total': {}, 'sampled': {}, 'groups': {}, 'errors': {}}
                for k in WIDTHS[phase]}
        row = {'pair': pair, 'jobs': jobs, 'arms': arms, 'regime_before': facts(cpu)}
        for kind, width in jobs:
            arm = arms[str(width)]
            cmd = commands[width]
            label = f'{phase}-{pair:02d}-k{width}-{kind}'
            if kind == 'wall':
                start = time.monotonic_ns()
                arm['wall'] = driver_wall(output(*cmd, stderr=subprocess.STDOUT, text=True))
                arm['process_wall'] = (time.monotonic_ns() - start) / 1e6
                continue
            if periods is None or kind in disabled:
                continue
            if pmu_seconds <= 0:
                disabled[kind] = f'{phase}: PMU time limit'
                continue
            start = time.monotonic()
            deadline = start + pmu_seconds
            try:
                if kind in ('A', 'B'):
                    group = GROUPS[0 if kind == 'A' else 1]
                    vals, log = stat(cmd, group, out / (label + '.csv'), deadline)
                    arm['groups'][kind] = {'counts': vals, 'profiled_wall': driver_wall(log)}
                    for key, value in vals.items():
                        if key not in ('cycles', 'instructions') or kind == 'A':
                            arm['total'][key] = value
                else:
                    report = record(cmd, kind, periods[kind], cpu, scratch, out, label, deadline)
                    report['profiled_wall'] = driver_wall(read(out / (label + '.log')))
                    arm['sampled'][kind] = report
                    if not report['enough_walk_samples']:
                        disabled[kind] = f'{label}: fewer than 100,000 inclusive walk samples'
            except (OSError, ValueError, subprocess.SubprocessError) as exc:
                # Preserve the original failure and any partial receipts. No
                # period tuning or substitution from another scope or event.
                arm['errors'][kind] = str(exc)
                disabled[kind] = str(exc)
            finally:
                pmu_seconds -= time.monotonic() - start
        row['regime_after'] = facts(cpu)
        registered = json.loads((out / 'host.json').read_text())['regime']
        for key in ('no_turbo', 'governor', 'siblings'):
            if not (registered[key] == row['regime_before'][key] == row['regime_after'][key]):
                raise ValueError(f'regime changed during pair: {key}')
        results.append(row)
        write(out / (phase + '.json'), results)
    return results


def main(out):
    cpu = target(out)
    scratch_parent = ROOT / 'target/t116-i9-stage3'
    with tempfile.TemporaryDirectory(dir=scratch_parent) as tmp:
        scratch = Path(tmp)
        # One raw recording at a time. The classified period/sample counts
        # and perf record health for every recording belong to the bundle.
        if shutil.disk_usage(scratch).free < 12 * 1024**3:
            raise ValueError('less than 12 GiB free for builds and one scratch recording')
        if not (ROOT / 'windows/wikidata-20261019/w00.bin').exists():
            if subprocess.run(['git', 'cat-file', '-e', SCREEN['input_branch']],
                              capture_output=True).returncode:
                subprocess.run(['git', 'fetch', 'origin', 'refs/heads/bench-data'], check=True)
        files = source_files(scratch)
        commands = {k: prepare(k, scratch, files, out) for k in WIDTHS['train']}
        disabled = {}
        try:
            periods = sample_periods(commands[4], out)
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            periods = None
            write(out / 'pmu-qualification-error.json', {'error': str(exc)})
        write(out / 'periods.json', periods)
        measure('train', commands, periods, cpu, scratch, out, disabled)
        train = reduce_phase(out, 'train')
        write(out / 'forecast.json', train)
        lock = seal(out, scratch)
        # The holdout cannot even pass the parity verifier until the forecast
        # is committed, bundled, checked, flushed, and read back.
        commands[16] = prepare(16, scratch, files, out)
        measure('test', commands, periods, cpu, scratch, out, disabled)
        test = reduce_phase(out, 'test', lock)
        train_pairs = json.loads((out / 'train.json').read_text())
        test_pairs = json.loads((out / 'test.json').read_text())
        from statistics import median
        test['fresh_eight_over_training_eight_wall'] = (
            median(r['arms']['8']['wall'] for r in test_pairs) /
            median(r['arms']['8']['wall'] for r in train_pairs))
        write(out / 'test-score.json', test)
        write(out / 'disabled-events.json', disabled)
        result = f"4/8 training wall 8/4 {train['wall']}; fresh 8/16 wall 16/8 {test['wall']}"
        (out / 'outcome.txt').write_text(result + '\n')


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve())
