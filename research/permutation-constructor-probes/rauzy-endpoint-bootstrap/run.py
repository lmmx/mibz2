#!/usr/bin/env python3
"""Reproduce the frozen five-family screen; existing output is never overwritten."""
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CORPORA = {
    name: REPO / 'research/composition-probes/forward-slot4-parity-rescue-i9/corpora' / f'{name}.bz2'
    for name in ['text', 'runs', 'pattern']
}
CORPORA.update({name: REPO / 'research/pooled-division/corpora' / f'{name}.bz2' for name in ['random', 'records']})
BINARY = ROOT / 'target/release/rauzy-endpoint-bootstrap'

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'data'
    out.mkdir(exist_ok=False)
    env = {
        'head': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip(),
        'platform': platform.platform(),
        'cpu': Path('/proc/cpuinfo').read_text().split('model name', 1)[1].splitlines()[0],
        'affinity': sorted(os.sched_getaffinity(0)),
        'binary_sha256': digest(BINARY),
        'source_sha256': {str(p.relative_to(ROOT)): digest(p) for p in [ROOT/'src/lib.rs', ROOT/'src/main.rs', ROOT/'PROTOCOL.md']},
        'inputs': {name: {'path': str(p.relative_to(REPO)), 'sha256': digest(p)} for name,p in CORPORA.items()},
        'rustc': subprocess.check_output(['/home/agent/.cargo/bin/rustc', '--version'], cwd=REPO, text=True, env={**os.environ, 'RUSTUP_AUTO_INSTALL': '0'}).strip(),
    }
    (out/'environment.json').write_text(json.dumps(env, indent=2)+'\n')
    for name,path in CORPORA.items():
        with (out/f'{name}.tsv').open('w') as stdout, (out/f'{name}.log').open('w') as stderr:
            subprocess.run([str(BINARY), str(path), '5'], stdout=stdout, stderr=stderr, check=True)
    # Separate children: capacity traversal is deliberately not in the timed pairs.
    for arm in ['scan0','bulk0','scan1','bulk1']:
        with (out/f'memory-{arm}.tsv').open('w') as stdout, (out/f'memory-{arm}.log').open('w') as stderr:
            subprocess.run([str(BINARY), str(CORPORA['text']), '1', arm, 'memory'], stdout=stdout, stderr=stderr, check=True)

if __name__ == '__main__':
    main()
