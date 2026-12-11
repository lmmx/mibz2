"""Capture the primary's successor while wiring and measure closing its marked cycle."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
wide = here.parent/'wired-rulers'
repo = here.parents[3]
base = repo/'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0,str(here.parent/'lazy-returns'))
from count_resolver import instrument


def sub(s,a,b):
    assert s.count(a)==1,a
    return s.replace(a,b)


with tempfile.TemporaryDirectory() as folder:
    scratch=Path(folder)
    subprocess.run([sys.executable,base/'allsup_symmetry/reread/prepare.py',scratch],check=True)
    h=(wide/'scatter.hpp').read_text()
    h=sub(h,'void forward(', 'U forward(')
    h=sub(h,'asm volatile("# count_place_forward");','asm volatile("# count_place_forward"); U primary_next=0;')
    h=sub(h,'        queue+=s.count;\n    }\n}', '''        else primary_next=*queue;
        queue+=s.count;
    }
    return primary_next;
}''')
    (scratch/'scatter.hpp').write_text(h)
    src=(wide/'wire.cpp').read_text()
    src=sub(src,'struct Totals {','''extern "C" { W period_ir=0; }
__attribute__((noinline)) W period_cursor(const W* H,U first,U head_len) {
    asm volatile("# count_marked_period");
    W cursor=(W(head_len)<<32)+first;
    for (W z=H[first];z>(1U<<20);z=H[U(cursor)]) cursor+=z;
    return cursor;
}
struct PeriodStats { W hops=0,zero=0,max=0,forward=0,closure=0; } period_stats;
struct Totals {''')
    src=sub(src,'    forward(single.data()', '    U primary_next=forward(single.data()')
    anchor='    reverse_place(single.data()'
    src=sub(src,anchor,'''    period_ir=0;
    U head_len=g.dict.entries[g.dict.code[g.mark]].bytes.size();
    W cursor=period_cursor(positions.data(),primary_next,head_len);
    auto& ps=period_stats;
    ps.forward+=forward_ir; ps.closure+=period_ir;
    assert(U(cursor)==U(g.mark) && (cursor>>32)==g.text.size());
    W hops=0,ref=(W(head_len)<<32)+primary_next;
    while (U(ref)!=U(g.mark)) {
        ref+=positions[U(ref)];
        assert(++hops<=U(g.m));
    }
    assert(ref==cursor);
    ps.hops+=hops; ps.max=std::max(ps.max,hops); ps.zero+=hops==0;
'''+anchor)
    start=src.index('    std::cout<<"blocks,rows')
    end=src.index('    return t.blocks',start)
    src=src[:start]+'''    std::cout<<"blocks,rows,period_hops,longest,zero_hops,capture_forward_ir,period_ir\\n"
             <<t.blocks<<','<<t.m<<','<<period_stats.hops<<','<<period_stats.max<<','
             <<period_stats.zero<<','<<period_stats.forward<<','<<period_stats.closure<<'\\n';
'''+src[end:]
    (scratch/'test.cpp').write_text(src)
    cxx=os.getenv('CXX','g++')
    asm,exe=scratch/'cycle.s',scratch/'cycle'
    subprocess.run([cxx,'-O3','-march=x86-64-v3','-std=c++17','-mno-red-zone',
                    '-I',scratch,'-I',wide,'-I',base/'bwt_surface_and_output_cuts/grammar',
                    '-S',scratch/'test.cpp','-o',asm],check=True)
    instrument(asm,'# count_place_forward','forward_ir')
    instrument(asm,'# count_marked_period','period_ir')
    subprocess.run([cxx,asm,'-o',exe],check=True)
    subprocess.run([exe,*sys.argv[1:]],check=True)
