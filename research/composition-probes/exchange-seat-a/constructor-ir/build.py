"""Upper bound on the delimiter constructor's instructions (Callgrind), colon marker only.

Builds transient copies of the unchanged leap/forest prototype: 'full' (original records) and
'compact' (horizon/forest/units.inc, exactly as horizon/forest/lanes.py substitutes it, without
the two-ended sink). Instrumentation runs only inside test() for the colon marker, from after
`if(!m)return;` to the end of the routing DFS, and dumps counters at three boundaries:
  build    stable scatter, containment merge, entry bitmap and prefix counts
  forest   the forest DFS (jump chart, prefix pool)
  routing  byte accounting, frees, then the routing DFS with terminal compile (After::make,
           RLE1 folded), forward edge wiring and the prototype's comparison-only spellings
Assertions stay on (the prototype refuses NDEBUG), so every figure is an upper bound on an
engineered constructor of the same design. Usage: python3 -B build.py WINDOWS OUTDIR
"""
import hashlib, os, subprocess, sys
from pathlib import Path
here = Path(__file__).resolve().parent
a = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry'
src = a / 'leap/forest'
hz = a / 'horizon/forest'
out = Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)

def variant(compact, giveaway=False):
    s = (src / 'forest.cpp').read_text()
    def add(needle, delta):
        nonlocal s
        assert s.count(needle) == 1, needle
        s = s.replace(needle, needle + delta)
    def change(needle, replacement):
        nonlocal s
        assert s.count(needle) == 1, needle
        s = s.replace(needle, replacement)
    if compact:  # lanes.py's substitution, minus its Ends sink
        s = s[:s.index('    vector<Piece> a;')] + '#include "units.inc"\n' + s[s.index('    int k=0;'):]
        change('int i,int shift,bool terminal', 'uint32_t i,int shift,bool terminal')
        change('auto& v=a[i];', 'auto v=piece(i);')
        change('const auto& b=a[order[j]];', 'auto b=piece(order[j]);')
        change('for(int i=0;i<n;i++)if(!a[i].child)', 'for(size_t i=0;i<a.size();i++)if(!a[i].child)')
        change('vector<int>().swap(order);', 'vector<uint32_t>().swap(order);vector<uint64_t>().swap(units);')
        change('size_t treeBytes=a.size()*sizeof(Piece)+order.size()*sizeof(int);', 'size_t treeBytes=size_t(n)*32;')
    if giveaway:  # the terminal compiler, the comparison spellings and the zeroed stack cost nothing
        change("string store=std::move(pool),stack(c.n,'\\0');",
               "string store=std::move(pool);unique_ptr<char[]> stackbuf(new char[c.n]);uint32_t ids=0;")
        change('char* ptr=stack.data()+c.n-len;', 'char* ptr=stackbuf.get()+c.n-len;')
        change('uint32_t id=spells.size();', 'uint32_t id=ids++;')
        change('after.make(bytes?ptr:store.data()+j.start,len,dest-first,root,width,mark,back);', '')
        change('''                if(!bytes) {
                    ++direct;directBytes+=len;directVisits+=width;
                    spells.push_back({j.start,len});
                }else {
                    spells.push_back({int(store.size()),len});
                    store.append(ptr,len);
                }''', '')
    add('#include "bzip_column.hpp"', '\n#include <valgrind/callgrind.h>\n#include <memory>')
    add('    if(!m)return;', '\n    const bool ir=sep==58;\n    if(ir)CALLGRIND_START_INSTRUMENTATION;')
    change('    vector<Jump> jump(entries);', '    if(ir)CALLGRIND_DUMP_STATS_AT("build");\n    vector<Jump> jump(entries);')
    add('    assert(visited==n && word.empty());', '\n    if(ir)CALLGRIND_DUMP_STATS_AT("forest");')
    add('    dfs(dfs,first,last,0,0,1);', '\n    if(ir){CALLGRIND_DUMP_STATS_AT("routing");CALLGRIND_STOP_INSTRUMENTATION;}'
        + ('\n    return;' if giveaway else ''))
    return s

files = []
for row in (a / 'leap/windows.sha256').read_text().splitlines():
    sha, n = row.split()
    p = Path(sys.argv[1]) / n
    assert hashlib.sha256(p.read_bytes()).hexdigest() == sha
    files.append(p)
procs = []
for name, compact, give in (('full', False, False), ('compact', True, False), ('compact-giveaway', True, True)):
    d = out / name; d.mkdir(exist_ok=True)
    (d / 'forest.cpp').write_text(variant(compact, give))
    subprocess.run([os.getenv('CXX', 'g++'), '-std=c++17', '-O3', '-g', '-I', hz, '-I', src,
                    '-I', a.parent / 'bwt_surface_and_output_cuts/grammar', d / 'forest.cpp', '-o', d / 'forest'], check=True)
    plain = subprocess.run([d / 'forest', *files], capture_output=True)
    # The give-away copy stops after routing (no reader, no oracle), so it is checked only to run;
    # its constructor up to the routing boundary is the compact copy minus the removed work.
    assert plain.returncode == 0 and (give or plain.stdout == (src / 'forest.csv').read_bytes()), name
    procs.append(subprocess.Popen(['valgrind', '--tool=callgrind', '--instr-atstart=no',
                                   f'--callgrind-out-file={d}/cg.out', d / 'forest', *files],
                                  stdout=subprocess.DEVNULL, stderr=open(d / 'cg.log', 'w')))
for p in procs:
    assert p.wait() == 0
print('ok', file=sys.stderr)
