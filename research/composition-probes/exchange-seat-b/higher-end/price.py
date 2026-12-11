"""Count the streaming induction loop; admission, initialization and validation are separate."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
base=here.parents[3]/'docs/journal/2026-12-08-routing-and-spelling'
h=base/'allsup_symmetry/horizon'
sys.path.insert(0,str(here.parent/'lazy-returns'))
from count_resolver import instrument

with tempfile.TemporaryDirectory() as t:
    root=Path(t)
    script=(h/'run.py').read_text()
    script=script.replace('here=Path(__file__).resolve().parent', 'here=Path('+repr(str(h))+')')
    # Recompile the original scalar loop without the structural oracle transcript.
    orig=(base/'open_walk_skip/closed_open.cpp').read_text()
    scalar=orig[orig.index('__attribute__((noinline)) int eliminate'):orig.index('__attribute__((noinline)) void emit')]
    scalar=scalar.replace('int eliminate(', 'int price_scalar(').replace('g_steps += steps;', '')
    scalar=scalar.replace('int tail[2] =', 'asm volatile("# count_plain_scalar"); int tail[2] =')
    (root/'scalar.hpp').write_text(scalar)
    anchor='Info h=sweep(initial,tail,c.n,m,ns,c.runs.size(),nd,ft,r,cap,example);'
    assert script.count(anchor)==1
    script=script.replace(anchor,anchor+'''
        auto copy=initial;
        vector<Rule> sr(257,{0,0,1});
        sr.reserve(r.size());
        seed_ir=scalar_ir=0;
        int scalar_tail=price_scalar(copy,tail[0],tail[1],c.n,sr);
        assert(scalar_tail==ft[0] && sr.size()==r.size());
        for(size_t i=257;i<sr.size();++i)
            assert(sr[i].x==r[i].x && sr[i].y==r[i].y && sr[i].len==r[i].len);
        auto ir=verify_stream(initial,tail,c.n+m,m,nd,ft,r);
        if(report) cerr<<"STREAM,"<<LIMIT<<","<<ir<<","<<seed_ir<<","<<scalar_ir<<endl;
''')
    script=script.replace('#include "suffix.hpp"', '#include "suffix.hpp"\\n#include "stream.hpp"\\n#include "scalar.hpp"')
    start=script.index('    subprocess.run([os.getenv')
    end=script.index('    files=[]',start)
    script=script[:start]+"""
    source=Path(t)/'main.cpp'
    asm=Path(t)/'main.s'
    source.write_text(s)
    flags=[os.getenv('CXX','g++'),'-std=c++17','-O2','-march=x86-64-v2','-mno-red-zone',
           '-I',here,'-I',base/'bwt_surface_and_output_cuts/grammar','-I',PROBE,'-I',SCALAR]
    subprocess.run([*flags,'-S',source,'-o',asm],check=True)
    instrument(asm,'# count_stream_cuts','cut_ir')
    instrument(asm,'# count_stream_seed','seed_ir')
    instrument(asm,'# count_plain_scalar','scalar_ir')
    subprocess.run([flags[0],asm,'-o',exe],check=True)
"""+script[end:]
    script=script.replace("subprocess.run([exe,*files],check=True)", """
    run=subprocess.run([exe,*files],capture_output=True)
    if run.returncode: raise RuntimeError(run.stderr.decode()[-2000:])
    if files:
        assert run.stdout==(here/'blocks.csv').read_bytes()
        for line in run.stderr.decode().splitlines():
            tag,limit,ir,seed,scalar=line.split(',')
            assert tag=='STREAM'
            counts.setdefault(int(limit),[]).append((int(ir),int(seed),int(scalar)))
    else:
        assert run.stderr==(here/'tiny.txt').read_bytes()
""")
    arg=Path(sys.argv[1]).resolve()
    counts={}
    for mode in ['tiny',str(arg)]:
        sys.argv=['run.py',mode]
        exec(compile(script,str(h/'run.py'),'exec'),{'PROBE':here,'SCALAR':root,'instrument':instrument,'counts':counts})
    print('limit,blocks,stream_loop_Ir,seed_Ir,scalar_loop_Ir')
    for limit,r in sorted(counts.items()):
        assert len(r)==233
        print(limit,len(r),*map(sum,zip(*r)),sep=',')
