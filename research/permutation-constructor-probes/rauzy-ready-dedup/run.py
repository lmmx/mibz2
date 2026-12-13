"""Run the frozen comparison once; preserve every row and child resource observation."""
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import subprocess
import time

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
BINARY = ROOT / 'target/release/rauzy-ready-dedup'
INPUTS = {
    'text': 'research/composition-probes/forward-slot4-parity-rescue-i9/corpora/text.bz2',
    'runs': 'research/composition-probes/forward-slot4-parity-rescue-i9/corpora/runs.bz2',
    'pattern': 'research/composition-probes/forward-slot4-parity-rescue-i9/corpora/pattern.bz2',
    'random': 'research/pooled-division/corpora/random.bz2',
    'records': 'research/pooled-division/corpora/records.bz2',
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def child(name, path, repeats, arm='all'):
    tsv, log = ROOT / 'data' / f'{name}.tsv', ROOT / 'data' / f'{name}.log'
    # Exclusive creates make accidental re-execution fail rather than overwrite evidence.
    with tsv.open('x') as out, log.open('x') as err:
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        start = time.monotonic()
        command = ['taskset', '-c', '1', str(BINARY), str(REPO / path), str(repeats), arm]
        proc = subprocess.run(command, stdout=out, stderr=err, check=False, timeout=600)
        wall = time.monotonic() - start
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
    row = dict(name=name, command=command, wall_seconds=wall, cpu_seconds=cpu,
               cpu_wall=cpu / wall, returncode=proc.returncode)
    with (ROOT / 'data/processes.jsonl').open('a') as out:
        out.write(json.dumps(row) + '\n')
    print(name, proc.returncode, round(wall, 3), round(cpu / wall, 4), flush=True)
    if proc.returncode:
        raise SystemExit(proc.returncode)


def main():
    environment = {
        'source_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip(),
        'reference_pin': '0ca2ebf958c25d2d22cdefc32ad289240b5e8157',
        'rustc': subprocess.check_output(['/home/agent/.cargo/bin/rustc', '--version'], cwd=ROOT, text=True).strip(),
        'platform': platform.platform(),
        'cpu_model': next(l.split(':', 1)[1].strip() for l in Path('/proc/cpuinfo').read_text().splitlines() if l.startswith('model name')),
        'cpu_affinity': sorted(os.sched_getaffinity(0)),
        'child_cpu': 1,
        'other_peers': 'independent peers active on shared VM; no exclusive host claim',
        'build': 'cargo build --release --locked; Rust 1.99.1; thin LTO; codegen-units=1; default target',
        'rustflags': os.environ.get('RUSTFLAGS'),
        'source_sha256': {str(p.relative_to(ROOT)): digest(p) for p in sorted((ROOT / 'src').glob('*.rs'))},
        'input_sha256': {p: digest(REPO / p) for p in INPUTS.values()},
        'binary_sha256': digest(BINARY),
    }
    with (ROOT / 'data/environment.json').open('x') as out:
        json.dump(environment, out, indent=2)
        out.write('\n')
    for name, path in INPUTS.items():
        child(name, path, 5)
    for arm in ['reference', 'eval', 'dedup']:
        child(f'rss-text-{arm}', INPUTS['text'], 1, arm)


if __name__ == '__main__':
    main()
