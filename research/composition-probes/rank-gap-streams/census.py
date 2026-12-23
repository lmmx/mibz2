"""Reproduce the Lean gate and the 233-block full-coordinate census."""
import csv
import hashlib
import itertools
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LEAN = ROOT / 'research/lean-bwt'
RESULTS = HERE / 'results'
SHA256 = '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'


def cases():
    for alphabet, max_n in [(2, 7), (3, 5)]:
        for size in range(1, max_n + 1):
            for word in itertools.product(range(alphabet), repeat=size):
                for p in range(size):
                    for limit in (1, 2, 3, 16):
                        yield (limit, p, *word)
    rng = random.Random(0xA661)
    for w in (15, 16, 17, 18, 126, 127, 128, 254, 255):
        for p in (0, 2, w // 2, w + 1, w + 3):
            yield (16, p, 255, 0, *([255] * w), 1, 255)
    for _ in range(256):
        word = [c for _ in range(rng.randint(1, 10))
                for c in [rng.choice([0, 1, 2, 254, 255])] * rng.randint(1, 38)]
        yield (16, rng.randrange(len(word)), *word)


def main(work):
    exe = work / 'census'
    subprocess.run(['rustc', '--edition=2021', '-O', str(HERE / 'census.rs'),
                    '--extern', f'mibz2={work}/target/release/libmibz2.rlib',
                    '-o', str(exe)], check=True)
    inputs = work / 'columns.txt'
    lines = [' '.join(map(str, case)) for case in cases()]
    inputs.write_text('\n'.join(lines) + '\n')
    lean = subprocess.check_output(['lake', 'env', 'lean', '--run', str(HERE / 'Verify.lean'),
                                    str(inputs)], cwd=LEAN, text=True).splitlines()
    rust = subprocess.check_output([str(exe), 'small'], input=inputs.read_text(),
                                   text=True).splitlines()
    assert len(lean) == len(rust) == len(lines), (len(lean), len(rust), len(lines))
    for case, left, right in zip(lines, lean, rust):
        assert left == right, (case, left, right)
    print(f'{len(lines)} Lean/Rust small columns match in all 12 fields.', flush=True)
    assert hashlib.sha256((ROOT / 'corpora/wikidata.bz2').read_bytes()).hexdigest() == SHA256
    out = subprocess.check_output([str(exe), 'corpus'], cwd=ROOT, text=True)
    rows = list(csv.DictReader(out.splitlines(), delimiter='\t'))
    assert len(rows) == 233
    (RESULTS / 'counts.tsv').write_text(out)
    for k in ['n', 'runs', 'cap127', 'raw_strips', 'thin_runs', 'm', 'strips',
              'domain_gaps', 'image_gaps', 'nodes']:
        print(k, sum(int(r[k]) for r in rows))
    print('primary splits', sum(int(r['thin_runs']) + int(r['raw_strips']) - int(r['runs'])
                                for r in rows))
    print('wide', sum(3 * int(r['strips']) + 3 > 65536 for r in rows))
    print('spirals', sum(int(r['widest']) > 32768 for r in rows))


if __name__ == '__main__':
    if len(sys.argv) > 2:
        RESULTS = Path(sys.argv[2]).resolve()
    main(Path(sys.argv[1]).resolve())
