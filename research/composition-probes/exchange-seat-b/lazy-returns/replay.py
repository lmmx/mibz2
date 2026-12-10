"""Verify the lazy builder against the forest, dense byte/CRC oracle and seam suite."""
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
routing = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling'
leap = routing / 'allsup_symmetry/leap'
forest = leap / 'forest'
paths = []
for line in (leap / 'windows.sha256').read_text().splitlines():
    sha, name = line.split()
    path = Path(sys.argv[1]).resolve() / name
    if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
        raise ValueError(name)
    paths.append(path)

source = (forest / 'forest.cpp').read_text().replace('#include "after.hpp"',
    '#include "after.hpp"\n#include "lazy.hpp"')
anchor = 'auto final=after.consume(edges,bits,c.crc);'
assert source.count(anchor) == 1
source = source.replace(anchor, anchor + '''
    After lazy(sep);
    vector<uint32_t> links;
    int row_bits;
    auto z=lazy_returns(c,sep,lazy,links,row_bits);
    assert(row_bits==bits && links==edges && lazy.pool==after.pool);
    assert(lazy.start==after.start && lazy.closed==after.closed);
    assert(lazy.table.size()==after.table.size());
    for(size_t i=0;i<lazy.table.size();++i) {
        assert(lazy.table[i].offset==after.table[i].offset);
        assert(lazy.table[i].length==after.table[i].length);
    }
    assert(lazy.consume(links,bits,c.crc)==final);
    assert(z.pieces==n && z.segments==steps);
    if(c.n>=65536) cerr<<sep<<','<<z.pieces<<','<<z.built<<','<<z.requests<<','
        <<z.ranks<<','<<z.segments<<','<<z.roots<<','<<z.copied_prefix<<','
        <<z.pool_bytes<<','<<sizeof(Jump)*n<<'\\n';
''')
counted = '--count-resolver' in sys.argv[2:]
if counted:
    source = source.replace('#include "lazy.hpp"', '''
extern "C" { unsigned long long resolve_ir=0; }
#include "lazy.hpp"''')
    source = source.replace('auto z=lazy_returns', 'resolve_ir=0; auto z=lazy_returns')
    source = source.replace('<<sizeof(Jump)*n', '<<resolve_ir')
    source = source.replace(' && z.segments==steps', '')
with tempfile.TemporaryDirectory() as tmp:
    temp = Path(tmp)
    (temp / 'forest.cpp').write_text(source)
    (temp / 'check.cpp').write_bytes((forest / 'check.cpp').read_bytes())
    if counted:
        header = (here / 'lazy.hpp').read_text()
        for statement in ['++stats.requests;', '++stats.built;', '++stats.ranks;',
                          '++stats.segments;', '++stats.roots;', 'stats.copied_prefix+=p.bytes;']:
            header = header.replace(statement, '(void)0;')
        header = header.replace('int id) -> const Jump& {',
            'int id) __attribute__((noinline)) -> const Jump& {\n asm volatile("# count_lazy_resolver");')
        (temp / 'lazy.hpp').write_text(header)
    for name, args, expected in [('check', [], 'check.txt'), ('forest', paths, 'forest.csv')]:
        exe = temp / name
        flags = [os.getenv('CXX','g++'), '-O2', '-march=x86-64-v2', '-std=c++17',
                 '-I', here, '-I', forest, '-I', routing / 'bwt_surface_and_output_cuts/grammar']
        if counted:
            from count_resolver import instrument
            asm = temp / (name+'.s')
            subprocess.run([*flags, '-mno-red-zone', '-S', temp / (name+'.cpp'), '-o', asm], check=True)
            instrument(asm)
            subprocess.run([flags[0], asm, '-o', exe], check=True)
        else:
            subprocess.run([*flags, temp / (name+'.cpp'), '-o', exe], check=True)
        run = subprocess.run([exe,*args], capture_output=True)
        if run.returncode or run.stdout != (forest / expected).read_bytes():
            raise RuntimeError(run.stderr.decode()[-1200:])
    rows = list(csv.reader(run.stderr.decode().splitlines()))
    if counted:
        print('marker,blocks,resolver_instructions')
    else:
        print('marker,blocks,pieces,built,requests,ranks,segments,roots,copied_prefix,pool_bytes,peak_memo')
    for marker in ('58','44'):
        group = [list(map(int,r[1:])) for r in rows if r[0]==marker]
        assert len(group)==233
        if counted:
            print(marker,len(group),sum(r[-1] for r in group),sep=',')
        else:
            print(marker,len(group),*map(sum,zip(*(r[:-1] for r in group))),max(r[-1] for r in group),sep=',')
