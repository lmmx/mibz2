"""Run on a fresh scratch path using COST.md's compiler and Valgrind setup."""
import argparse
import csv
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from subprocess import run

HERE = Path(__file__).resolve().parent
BASE = HERE.parents[2] / 'docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry'
sys.path.insert(0, str(BASE))
from price import generate, profile, reduce_one, reference, save


def decoded(data):
    out = bytearray()
    last, repeats = None, 0
    for value in data:
        if repeats == 4:
            out.extend(bytes([last]) * value)
            last, repeats = None, 0
        else:
            repeats = repeats + 1 if value == last else 1
            last = value
            out.append(value)
    assert repeats != 4
    return out


def block_crc(data):
    table = []
    for value in range(256):
        word = value << 24
        for _ in range(8):
            word = ((word << 1) ^ (0x04c11db7 if word >> 31 else 0)) & 0xffffffff
        table.append(word)
    crc = 0xffffffff
    for value in data:
        crc = ((crc << 8) & 0xffffffff) ^ table[(crc >> 24) ^ value]
    return crc ^ 0xffffffff


def build(path, arm):
    (path / 'profiles').mkdir(parents=True)
    source = path / 'one.cpp'
    generate(source)
    if arm != 'original':
        text = source.read_text()
        marker = 'END_PHASE("select");'
        assert text.count(marker) == 1
        layout = (HERE / 'layout.inc').read_text()
        identity = 'true' if arm == 'identity' else 'false'
        source.write_text(text.replace(marker,
            '{ const bool identity_layout = ' + identity + ';\n' + layout + '}\n' + marker))
    for binary, flags in [('count', []), ('measure', ['-g', '-DPROFILE'])]:
        run(['g++', '-std=c++17', '-O3', *flags, 'one.cpp', '-o', binary], cwd=path, check=True)


def read_csv(name):
    with (BASE / name).open() as f:
        return list(csv.DictReader(f))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('data', type=Path)
    parser.add_argument('work', type=Path)
    parser.add_argument('--workers', type=int, default=3)
    args = parser.parse_args()
    data, work = args.data.resolve(), args.work.resolve()
    assert (data / 'manifest.json').read_bytes() == (BASE / 'manifest.json').read_bytes()
    infos = json.loads((data / 'manifest.json').read_text())['blocks']
    old = {r['file']: {k: int(v) for k, v in r.items() if k != 'file'}
           for r in read_csv('pair_transport/followup/blocks.csv') if r['depth'] == '3'}
    crcs = {int(r['block']): int(r['crc']) for r in read_csv('horizon/blocks.csv')}
    opened = {int(r['block']): r for r in read_csv('open/open.csv')}
    arms = ['original', 'identity', 'first']
    tasks, rows = [], []
    for arm in arms:
        build(work / arm, arm)
    for info in infos:
        n = info['provenance']['large_block_index']
        column = (data / info['file']).read_bytes()
        assert sha256(column).hexdigest() == info['sha256']
        oracle = reference(column, info['primary_index'])
        digest = sha256(oracle).hexdigest()
        assert digest == opened[n]['output_sha256']
        expanded = decoded(oracle)
        crc = block_crc(expanded)
        assert crc == crcs[n]
        row = dict(block=n, encoded=len(oracle), decoded=len(expanded), crc=f'{crc:08x}',
                   encoded_sha256=digest, decoded_sha256=sha256(expanded).hexdigest(),
                   open_dependent=opened[n]['logical_dependent'], open_DLmr=opened[n]['walk_DLmr'])
        rows.append(row)
        for arm in arms:
            path = work / arm
            (path / f'block-{n}.raw').write_bytes(oracle)
            tasks.append(((info, 3, 'bounded'), path, data))
    with ThreadPoolExecutor(args.workers) as pool:
        list(pool.map(profile, tasks))
    for row, info in zip(rows, infos):
        for arm in arms:
            stats, _ = reduce_one(work / arm, (info, 3, 'bounded'), old[info['file']])
            row[arm + '_dependent'] = stats['logical_dependent']
            row[arm + '_DLmr'] = stats['walk_DLmr']
            row[arm + '_build_Ir'] = stats['build_Ir']
            row[arm + '_walk_Ir'] = stats['walk_Ir']
        assert row['original_dependent'] == row['identity_dependent'] == row['first_dependent']
    save(work / 'replay.csv', sorted(rows, key=lambda r: r['block']))


if __name__ == '__main__':
    assert __debug__
    main()
