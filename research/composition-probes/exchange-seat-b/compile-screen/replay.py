"""Replay the scalar and quartet-screen compilers. Argument: pinned windows directory."""
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
journal = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling'
leap = journal / 'allsup_symmetry/leap'
forest = leap / 'forest'
grammar = journal / 'bwt_surface_and_output_cuts/grammar'
windows = []
for line in (leap / 'windows.sha256').read_text().splitlines():
    expected, name = line.split()
    path = Path(sys.argv[1]).resolve() / name
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f'hash mismatch: {name}')
    windows.append(path)

needle = '        int begin=pool.size(),prev=-1,run=0;'
screen = '''
        if (!has_quartet(p, n)) {
            int offset = pool.size();
            pool.append(p, n);
            if (delimiter) pool.push_back(char(sep));
            rawBytes += n + int(delimiter);
            return {offset, n + int(delimiter)};
        }
'''
header = (forest / 'after.hpp').read_text()
assert header.count(needle) == 1
screened = '#include "quartet.hpp"\n' + header.replace(needle, screen + needle)
# Replay the same call order in a separate release binary, outside routing and I/O.
observer = '''
        int32_t length_code = n * 2 + delimiter;
        if (fwrite(&length_code, sizeof(length_code), 1, tape) != 1 ||
            fwrite(p, 1, n, tape) != size_t(n)) abort();
'''
source = (forest / 'forest.cpp').read_text()
source = source.replace('After after(sep);', 'After after(sep); fwrite(&sep, sizeof(sep), 1, tape);')
needle = 'auto final=after.consume(edges,bits,c.crc);'
assert source.count(needle) == 1
source = source.replace(needle, needle + '''
    int32_t end_code = -1; fwrite(&end_code, sizeof(end_code), 1, tape);
    cerr << sep << "," << after.calls << "," << after.plain << ","
         << after.plain_input << "," << after.rawBytes << "\\n";
''')
with tempfile.TemporaryDirectory() as t:
    temp = Path(t)
    (temp / 'forest.cpp').write_text(source)
    observed = screened.replace('struct After {', 'struct After {\n    int calls=0, plain=0, plain_input=0;')
    observed = observed.replace('if (!has_quartet(p, n)) {', observer + """
        ++calls;
        if (!has_quartet(p, n)) {
            ++plain;
            plain_input += n + int(delimiter);
    """)
    (temp / 'after.hpp').write_text('static FILE* tape = fopen("calls.bin", "wb");\n' + observed)
    (temp / 'screened.hpp').write_text(screened)
    exe = temp / 'audit'
    subprocess.run([os.getenv('CXX', 'g++'), '-std=c++17', '-O3', '-I', here,
                    '-I', grammar, temp / 'forest.cpp', '-o', exe], check=True)
    result = subprocess.run([exe, *windows], capture_output=True, check=True, cwd=temp)
    if result.stdout != (forest / 'forest.csv').read_bytes():
        raise ValueError('dense oracle ledger differs')
    binary = temp / 'bench'
    subprocess.run([os.getenv('CXX', 'g++'), '-std=c++17', '-O2', '-DNDEBUG',
                    '-march=x86-64-v2', '-I', here, '-I', forest, '-I', temp, here / 'bench.cpp',
                    '-o', binary], check=True)
    with (temp / 'calls.bin').open('rb') as tape:
        subprocess.run([binary], stdin=tape, stdout=sys.stderr, check=True)
    rows = list(csv.reader(result.stderr.decode().splitlines()))
    print('marker,blocks,calls,plain_calls,plain_input,all_input')
    for marker in ('58', '44'):
        selected = [list(map(int, r[1:])) for r in rows if r[0] == marker]
        assert len(selected) == 233
        print(marker, len(selected), *map(sum, zip(*selected)), sep=',')
