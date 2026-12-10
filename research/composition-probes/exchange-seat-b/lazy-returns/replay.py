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
supplied = '--supplied-parents' in sys.argv[2:]
with_route = supplied or '--count-route' in sys.argv[2:]
counted = with_route or '--count-resolver' in sys.argv[2:]
if counted:
    source = source.replace('#include "lazy.hpp"', '''
extern "C" { unsigned long long resolve_ir=0; }
#include "lazy.hpp"''')
    source = source.replace('auto z=lazy_returns', 'resolve_ir=0; auto z=lazy_returns')
    source = source.replace('<<sizeof(Jump)*n', '<<resolve_ir')
    source = source.replace(' && z.segments==steps', '')
    if with_route:
        source = source.replace('resolve_ir=0; }', 'resolve_ir=0, route_ir=0, direct_ir=0; }')
        source = source.replace('#include "lazy.hpp"', '#include "lazy.hpp"\n#include "direct.hpp"')
        source = source.replace('assert(z.pieces==n);', '''
            assert(z.pieces==n);
            lazy.pool.resize(lazy.pool.size()+32);
            string bytes(final.size()+32,' ');
            direct_ir=0;
            auto used=emit_direct(lazy,links,row_bits,bytes.data());
            assert(used==final.size() && !memcmp(bytes.data(),final.data(),used));''')
        source = source.replace('resolve_ir=0; auto z=', 'resolve_ir=route_ir=0; auto z=')
        source = source.replace('<<resolve_ir', "<<resolve_ir<<','<<route_ir<<','<<direct_ir")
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
        if with_route:
            header = header.replace('int bytes)->void {',
                'int bytes) __attribute__((noinline)) -> void {\n asm volatile("# count_lazy_route");')
            # Force terminal compilation outside the counted routing function.
            after = (forest / 'after.hpp').read_text().replace('void make(', '__attribute__((noinline)) void make(')
            (temp / 'after.hpp').write_text(after)
        if supplied:
            header = header.replace('vector<Jump> memo(pieces);',
                (here / 'supplied.inc').read_text() + '\n    vector<Jump> memo(pieces);')
            begin = header.index('int original=id-')
            end = header.index('j={end,delta', begin)
            header = header[:begin] + """const auto& r=supplied[id];
                const int x=r.source, end=r.end, delta=r.delta, y=x+delta;
                """ + header[end:]
            header = header.replace('int parent=rank(y);','int parent=r.parent;')
            header = header.replace('if (end==x+1 || rank(end-1+delta)==parent)', 'if (parent>=0)')
            header = header.replace('int id=rank(x);','int id=owner[x];')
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
            if with_route:
                instrument(asm,'# count_lazy_route','route_ir')
                instrument(asm,'# count_lazy_direct','direct_ir')
            subprocess.run([flags[0], asm, '-o', exe], check=True)
        else:
            subprocess.run([*flags, temp / (name+'.cpp'), '-o', exe], check=True)
        run = subprocess.run([exe,*args], capture_output=True)
        if run.returncode or run.stdout != (forest / expected).read_bytes():
            raise RuntimeError(run.stderr.decode()[-1200:])
    rows = list(csv.reader(run.stderr.decode().splitlines()))
    if with_route:
        print('marker,blocks,resolver_instructions,route_instructions,direct_instructions')
    elif counted:
        print('marker,blocks,resolver_instructions')
    else:
        print('marker,blocks,pieces,built,requests,ranks,segments,roots,copied_prefix,pool_bytes,peak_memo')
    for marker in ('58','44'):
        group = [list(map(int,r[1:])) for r in rows if r[0]==marker]
        assert len(group)==233
        if with_route:
            print(marker,len(group),*map(sum,zip(*(r[-3:] for r in group))),sep=',')
        elif counted:
            print(marker,len(group),sum(r[-1] for r in group),sep=',')
        else:
            print(marker,len(group),*map(sum,zip(*(r[:-1] for r in group))),max(r[-1] for r in group),sep=',')
