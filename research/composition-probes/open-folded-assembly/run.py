#!/usr/bin/env python3
"""Reproduce the fixed comparison. Trusted, pinned corpus; no physical timing."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = HERE / 'data'
ORACLE = ROOT / 'docs/journal/2026-12-08-routing-and-spelling/open_walk_skip'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def summarise():
    rows = list(csv.DictReader((DATA / 'blocks.csv').open()))
    out = {}
    for arm in ['m2_baseline', 'folded_aged']:
        selected = [r for r in rows if r['arm'] == arm]
        assert len(selected) == 233
        total = {k: sum(int(r[k]) for r in selected)
                 for k in selected[0] if k not in ('arm', 'block', 'crc')}
        total['blocks'] = len(selected)
        total['max_storage_bytes'] = max(int(r['storage_bytes']) for r in selected)
        total['max_storage_plus_table_flags_bytes'] = max(
            int(r['storage_bytes']) + (65 * int(r['m']) + 256 if arm == 'folded_aged' else 0)
            for r in selected)
        out[arm] = total
    base, fold = out['m2_baseline'], out['folded_aged']
    assert base['n'] == fold['n'] == 209697662
    assert base['m'] == fold['m'] == 26567581
    # Cross-check the original round-68 frozen policy, independent of new addresses.
    assert [fold[k] for k in ('pub', 'probes', 'jumps', 'bytes')] == [1266719, 1773502, 360728, 35385272]
    out['comparison'] = {
        'verdict': 'STOP' if fold['total_fills'] >= base['total_fills'] else 'UNSEPARATED',
        'saved_fills': base['total_fills'] - fold['total_fills'],
        'dense_table_initialisation_fills': fold['m'],
        'baseline_total': base['total_fills'],
        'initialisation_alone_exceeds_baseline': fold['m'] > base['total_fills'],
        'scope': 'Dense per-rank publication arrays, declared cold logical schedule; no hardware claim.',
    }
    (DATA / 'totals.json').write_text(json.dumps(out, indent=2) + '\n')
    print(json.dumps(out['comparison'], indent=2))


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--windows', type=Path)
    p.add_argument('--summarise', action='store_true')
    args = p.parse_args()
    if args.summarise:
        summarise()
        return
    if args.windows is None:
        p.error('--windows is required')
    spec = json.loads((ROOT / 'bench/wikidata.json').read_text())
    windows = [args.windows.resolve() / (w['name'] + '.bin') for w in spec['windows']]
    for path, expected in zip(windows, spec['windows'], strict=True):
        assert digest(path) == expected['sha256'], path
    env = dict(os.environ, RUSTUP_TOOLCHAIN=os.environ.get('RUSTUP_TOOLCHAIN', '1.90.0'),
               RUSTUP_AUTO_INSTALL='0')
    DATA.mkdir(exist_ok=True)
    with (DATA / 'assembler-tests.txt').open('w') as log:
        subprocess.run(['cargo', 'test', '--release', '--manifest-path', str(HERE / 'Cargo.toml')],
                       env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    subprocess.run(['cargo', 'build', '--release', '--manifest-path', str(HERE / 'Cargo.toml')],
                   env=env, check=True)
    verifier = HERE / 'target/release/open-folded-assembly'
    with (DATA / 'synthetic.txt').open('w') as log:
        subprocess.run([str(verifier)], stdout=log, check=True)
    with tempfile.TemporaryDirectory(prefix='folded-assembly-') as tmp:
        exe, pairs = Path(tmp) / 'model', Path(tmp) / 'pairs.bin'
        subprocess.run(['g++', '-std=c++17', '-O2', '-Wall', '-Wextra', '-I',
                        str(ORACLE.parent / 'bwt_surface_and_output_cuts/grammar'), '-I', str(ORACLE),
                        str(HERE / 'model.cpp'), '-o', str(exe)], check=True)
        with (DATA / 'blocks.csv').open('w') as log:
            subprocess.run([str(exe), str(pairs), *map(str, windows)], stdout=log, check=True)
        with pairs.open('rb') as stream, (DATA / 'corpus-parity.txt').open('w') as log:
            subprocess.run([str(verifier), '--corpus'], stdin=stream, stdout=log, check=True)
    summarise()


if __name__ == '__main__':
    main()
