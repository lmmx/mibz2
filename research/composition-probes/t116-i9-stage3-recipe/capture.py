"""Read the kernel record headers and the two independent attribution summaries."""

import json
import mmap
import os
from pathlib import Path
import re
import resource
import struct
import subprocess
import time

HERE = Path(__file__).resolve().parent
QUAL = HERE.parent / 't116-i9-counter-qualification'

# 06-A5 (SKL): config = event | umask << 8 | cmask << 24.
EVENTS = {
    'cycles': (0, 0, 'cycles'),
    'instructions': (0, 1, 'instructions'),
    'pending': (4, 0x0148, 'l1d_pend_miss.pending'),
    'pending_cycles': (4, 0x1000148, 'l1d_pend_miss.pending_cycles'),
    'stalls_l2': (4, 0x50005a3, 'cycle_activity.stalls_l2_miss'),
    'uops_issued': (4, 0x010e, 'uops_issued.any'),
    'fb_full': (4, 0x0248, 'l1d_pend_miss.fb_full'),
    'stalls_l3': (4, 0x60006a3, 'cycle_activity.stalls_l3_miss'),
    'l2_miss': (4, 0x10d1, 'mem_load_retired.l2_miss'),
    'l3_hit': (4, 0x04d1, 'mem_load_retired.l3_hit'),
}
GROUPS = [('cycles', 'instructions', 'pending', 'pending_cycles', 'stalls_l2', 'uops_issued'),
          ('cycles', 'instructions', 'fb_full', 'stalls_l3', 'l2_miss', 'l3_hit')]


def event_arg(key):
    kind, cfg, _ = EVENTS[key]
    return key if kind == 0 else f'r{cfg:x}'


def inspect_record(path, key, period):
    """Check actual encoding/filter/pin, data records, losses and throttling on x86-64."""
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if data[:8] != b'PERFILE2':
            raise ValueError('unsupported perf.data format')
        entry_size, attrs, attr_bytes, offset, size = struct.unpack_from('<5Q', data, 16)
        if entry_size < 80 or attr_bytes % entry_size or attrs + attr_bytes > len(data):
            raise ValueError('invalid perf attribute section')
        match = []
        for pos in range(attrs, attrs + attr_bytes, entry_size):
            kind, _, config, sample_period, sample_type, _, flags = struct.unpack_from('<II5Q', data, pos)
            if (kind, config) == EVENTS[key][:2]:
                match.append((sample_period, sample_type, flags))
        if len(match) != 1:
            raise ValueError(f'wrong encoding for {key}: {match}')
        actual, sample_type, flags = match[0]
        if actual != period or flags & (1 << 10) or not flags & 4 or not flags & 32 or flags & 16:
            raise ValueError(f'wrong period, pin or user filter for {key}: {match}')
        counts = {}
        end = offset + size
        if end > len(data):
            raise ValueError('truncated perf data section')
        while offset < end:
            record, _, length = struct.unpack_from('<IHH', data, offset)
            if length < 8 or offset + length > end:
                raise ValueError('invalid perf record length')
            counts[record] = counts.get(record, 0) + 1
            offset += length
    if not counts.get(9) or any(counts.get(i) for i in (2, 5, 6, 13)):
        raise ValueError(f'absent samples, loss or throttling: {counts}')
    return {'encoding': EVENTS[key][:2], 'sample_type': sample_type, 'flags': flags,
            'record_counts': counts}


def parse_stats(path, keys):
    vals = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        cols = line.split(';')
        if len(cols) < 5 or not cols[0].strip().isdigit():
            raise ValueError(f'unsupported or unscheduled group: {line}')
        alias = cols[2].strip().split(':')[0]
        matches = [key for key in keys if alias == event_arg(key)]
        if len(matches) != 1 or matches[0] in vals:
            raise ValueError(f'unexpected group event: {line}')
        if int(cols[3]) <= 0 or float(cols[4]) != 100:
            raise ValueError(f'group did not run together: {line}')
        vals[matches[0]] = int(cols[0])
    if set(vals) != set(keys):
        raise ValueError(f'incomplete group: {vals}')
    return vals


def remaining(deadline):
    seconds = deadline - time.monotonic()
    if seconds <= 0:
        raise TimeoutError('phase PMU budget spent')
    return min(seconds, 180)


def stat(cmd, group, path, deadline):
    # Pin the group leader; the other events run only as members of the strong group.
    spec = '{' + ','.join(event_arg(k) for k in group) + '}:uD'
    result = subprocess.run(['perf', 'stat', '--no-scale', '--no-big-num', '-x', ';',
                             '-o', path, '-e', spec, '--', *cmd],
                            check=True, capture_output=True, text=True, timeout=remaining(deadline))
    return parse_stats(path, group), result.stderr


def limit_record_size():
    # A mis-specified PMU event cannot fill the workstation filesystem.
    resource.setrlimit(resource.RLIMIT_FSIZE, (3 * 1024**3, 3 * 1024**3))


def record(cmd, key, period, cpu, temp, out, label, deadline):
    path = temp / 'sample.data'
    # A previous perf.data is not input to this recording.
    path.unlink(missing_ok=True)
    event = event_arg(key) + ':uD'
    with (out / (label + '.log')).open('w') as log:
        subprocess.run(['perf', 'record', '--no-buildid-cache', '-o', path, '--sample-cpu', '-P',
                        '--call-graph', 'dwarf,2048', '-e', event, '-c', str(period),
                        '--', *cmd], check=True, stdout=log, stderr=log, preexec_fn=limit_record_size, timeout=remaining(deadline))
    meta = inspect_record(path, key, period)
    elf = subprocess.check_output(['readelf', '-n', cmd[0]], text=True)
    build_id = re.search(r'Build ID: ([0-9a-f]+)', elf)
    ids = subprocess.check_output(['perf', 'buildid-list', '-i', path, '--with-hits'], text=True)
    if not build_id or not any(line.split(maxsplit=1) == [build_id[1], str(cmd[0])]
                               for line in ids.splitlines()):
        raise ValueError(f'{label}: driver build-id mismatch')
    meta['build_id'] = build_id[1]
    if key == 'instructions' and label.startswith('train-00-k4-'):
        from build import sha
        retained = out.parent / (out.name + '-instructions4.data')
        os.link(path, retained)
        meta['retained_recording'] = {'path': retained.name, 'sha256': sha(retained)}
    env = dict(os.environ, T116_CPU=str(cpu), T116_EVENT=event)
    result = subprocess.run(['perf', 'script', '--demangle', '-i', path, '-s', HERE / 'reader.py'],
                            env=env, check=True, capture_output=True, text=True, timeout=remaining(deadline))
    obj = json.loads(result.stdout)
    if (obj['period'] != period or obj['samples']['all'] != meta['record_counts'][9]
            or obj['event'] != event):
        raise ValueError(f'{label}: incomplete sample/readback: {obj}')
    obj.update(meta)
    return obj


def check_event_list(perf_list):
    """Check published on-box PMU names and terms before using the raw encodings."""
    for key, (event_type, cfg, name) in EVENTS.items():
        if event_type == 0:
            continue
        # perf list --details prints each alias and its cpu/event=...,umask=.../ terms.
        hit = re.search(r'(?mi)^\s*' + re.escape(name) + r'\s*(?:\[|$)', perf_list)
        if not hit:
            raise ValueError(f'perf did not list {name}')
        terms = re.search(r'cpu/([^/\n]+)/', perf_list[hit.start():hit.end()+1600], re.I)
        if not terms:
            raise ValueError(f'no encoding for {name}')
        vals = dict(re.findall(r'(event|umask|cmask)=(0x[0-9a-f]+|\d+)', terms[1], re.I))
        actual = sum(int(vals.get(k, '0'), 0) << n for k, n in [('event', 0), ('umask', 8), ('cmask', 24)])
        if actual != cfg:
            raise ValueError(f'{key}: on-box {actual:#x}, registered {cfg:#x}')
