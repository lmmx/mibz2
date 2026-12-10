"""Dump each block's delimiter reader inputs from the unchanged leap/forest prototype.

Transient copy only (like horizon/forest/lanes.py): adds a sink that writes the compiled
phrase table, pool, forward edge table, seam words, wiring sends and the prototype's own
decoded output hash. Usage: python3 -B dump.py WINDOWS OUTDIR
"""
import hashlib, os, subprocess, sys
from pathlib import Path
from tempfile import TemporaryDirectory
here = Path(__file__).resolve().parent
a = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry'
src = a / 'leap/forest'
s = (src / 'forest.cpp').read_text()
def add(needle, delta):
    global s
    assert s.count(needle) == 1, needle
    s = s.replace(needle, needle + delta)
add('#include "after.hpp"', '\n#include "dumpsink.hpp"')
add('After after(sep);', '\n    vector<array<uint32_t,4>> sends;')
add('after.make(bytes?ptr:store.data()+j.start,len,dest-first,root,width,mark,back);',
    '\n                sends.push_back({uint32_t(dest-first),uint32_t(root),uint32_t(width),id});')
add('auto final=after.consume(edges,bits,c.crc);',
    '\n    dump_block(block,sep,c.crc,m,bits,after,edges,sends,final);')
with TemporaryDirectory() as t:
    tmp = Path(t)
    (tmp / 'forest.cpp').write_text(s)
    files = []
    for row in (a / 'leap/windows.sha256').read_text().splitlines():
        sha, n = row.split()
        p = Path(sys.argv[1]) / n
        assert hashlib.sha256(p.read_bytes()).hexdigest() == sha
        files.append(p)
    cmd = [os.getenv('CXX', 'g++'), '-std=c++17', '-O3', '-I', here, '-I', src,
           '-I', a.parent / 'bwt_surface_and_output_cuts/grammar', tmp / 'forest.cpp', '-o', tmp / 'forest']
    subprocess.run(cmd, check=True)
    env = dict(os.environ, DUMP_DIR=sys.argv[2])
    p = subprocess.run([tmp / 'forest', *files], capture_output=True, env=env)
    assert p.returncode == 0, p.stderr.decode()[-700:]
    assert p.stdout == (src / 'forest.csv').read_bytes()
    print('dumped; prototype CSV unchanged', file=sys.stderr)
