"""Keep the previous writer byte-for-byte apart from the slot representation."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
wide = here.parent / 'wired-rulers'
repo = here.parents[3]
base = repo / 'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0,str(here.parent/'lazy-returns'))
from count_resolver import instrument


def replace_once(source, before, after):
    assert source.count(before) == 1, before
    return source.replace(before, after)


with tempfile.TemporaryDirectory() as folder:
    scratch = Path(folder)
    subprocess.run([sys.executable,base/'allsup_symmetry/reread/prepare.py',scratch],check=True)
    writer = (wide/'scatter.hpp').read_text().split('template<unsigned N>',1)[1]
    writer = 'template<unsigned N>'+writer
    writer = writer.replace('W* H','Cell* H').replace('place(H,','compact_position(H,')
    writer = writer.replace('small_span','compact_span').replace('reverse_place','compact_reverse')
    writer = replace_once(writer,'H[mark]=n','H[mark]=~Cell(n)')
    writer = replace_once(writer,'# count_place_reverse','# count_compact_reverse')
    (scratch/'compact_rev.hpp').write_text(writer)
    five = writer.replace('Cell* H','Byte* H').replace('compact_position','five_position')
    five = five.replace('compact_span','five_span').replace('compact_reverse','five_reverse')
    five = replace_once(five,'H[mark]=~Cell(n)','write_five(H,mark,n)')
    (scratch/'five_rev.hpp').write_text(five)

    src = (wide/'wire.cpp').read_text()
    src = replace_once(src,'#include "traffic.hpp"', '''#include "traffic.hpp"
#include "table.hpp"
#include "compact_rev.hpp"
#include "five.hpp"
#include "five_rev.hpp"
#include "compact_traffic.hpp"
SmallTraffic observed,five_obs;
struct Receipt { W forward=0,reverse=0,slots=0,peak=0,five_f=0,five_r=0; } compact;
''')
    src = replace_once(src,'trace(g,single,queue,t.traffic);','compact_trace(g,single,queue,observed); five_trace(g,single,queue,five_obs);')
    start = src.index('    // This table persists')
    end = src.index('    ++t.blocks;',start)
    src = src[:start]+'''    static vector<Cell> cells(coord_limit);
    vector<Byte> output(g.text.size(),0xa5);
    assert(U(g.m)<coord_limit);
    small_forward_ir=small_reverse_ir=0;
    U used=compact_forward(single.data(),single.size(),queue.data(),cells.data(),g.m);
    assert(used>=U(g.m) && used<=coord_limit);
    compact.slots+=used-g.m;
    compact.peak=std::max(compact.peak,W(used-g.m));
    compact_reverse(single.data(),single.size(),words.data(),bits,g.mark,g.text.size(),cells.data(),output.data());
    compact.forward+=small_forward_ir;
    compact.reverse+=small_reverse_ir;
    // Auxiliaries can become ordinary slots on the next block.
    std::fill(cells.begin()+g.m,cells.begin()+used,0);
    assert(output==g.text);
    for (int x=0;x<g.m;++x) assert(cells[x]==~Cell(x==g.mark ? g.text.size() : size_t(g.pos[x])));
    static vector<Byte> five_cells;
    if (five_cells.size()<size_t(g.m)*5+3) five_cells.resize(size_t(g.m)*5+3);
    std::fill(output.begin(),output.end(),0xa5);
    five_forward_ir=five_reverse_ir=0;
    five_forward(single.data(),single.size(),queue.data(),five_cells.data());
    five_reverse(single.data(),single.size(),words.data(),bits,g.mark,g.text.size(),five_cells.data(),output.data());
    compact.five_f+=five_forward_ir; compact.five_r+=five_reverse_ir;
    assert(output==g.text);
    for (int x=0;x<g.m;++x) assert(read_five(five_cells.data(),x)==(x==g.mark ? g.text.size() : size_t(g.pos[x])));
'''+src[end:]
    start = src.index('    std::cout<<"blocks,rows')
    end = src.index('    return t.blocks',start)
    src = src[:start]+'''    std::cout<<"blocks,rows,bits,extra_slots,max_extra,forward_ir,reverse_ir,forward_fills,queue_fills,reverse_fills,output_fills,cleanup_fills,forward_extra_reads,reverse_extra_reads,five_forward_ir,five_reverse_ir,five_forward_fills,five_queue_fills,five_reverse_fills,five_output_fills\\n"
             <<t.blocks<<','<<t.m<<','<<cbits<<','<<compact.slots<<','<<compact.peak
             <<','<<compact.forward<<','<<compact.reverse<<','<<observed.f<<','<<observed.q
             <<','<<observed.r<<','<<observed.out<<','<<observed.clears<<','<<observed.extra_f_reads
             <<','<<observed.extra_r_reads<<','<<compact.five_f<<','<<compact.five_r<<','<<five_obs.f<<','<<five_obs.q
             <<','<<five_obs.r<<','<<five_obs.out<<'\\n';
'''+src[end:]
    (scratch/'test.cpp').write_text(src)
    cxx = os.getenv('CXX','g++')
    asm,exe = scratch/'test.s',scratch/'test'
    subprocess.run([cxx,'-O3','-march=x86-64-v3','-std=c++17','-mno-red-zone',
                    '-I',scratch,'-I',here,'-I',wide,'-I',base/'bwt_surface_and_output_cuts/grammar',
                    '-S',scratch/'test.cpp','-o',asm],check=True)
    instrument(asm,'# count_compact_forward','small_forward_ir')
    instrument(asm,'# count_compact_reverse','small_reverse_ir')
    instrument(asm,'# count_five_forward','five_forward_ir')
    instrument(asm,'# count_five_reverse','five_reverse_ir')
    subprocess.run([cxx,asm,'-o',exe],check=True)
    subprocess.run([exe,*sys.argv[1:]],check=True)
