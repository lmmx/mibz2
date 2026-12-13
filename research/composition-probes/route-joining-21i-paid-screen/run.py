from pathlib import Path
import os
import sys, subprocess as sp, json, hashlib
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
BASE=ROOT/'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0,str(BASE/'open_walk_skip/instruction'))
import scale,count
# Extend only attribution; preserve the audited counter and flags.
exec(compile(Path(count.__file__).read_text().replace('"consume"]','"consume", "seal21", "coords21"]').replace('str(len(g))+g+"E"','str(len(g))+g'),count.__file__,"exec"),count.__dict__)
from scale import edit

def generate(tmp,columns):
 tmp.mkdir(parents=True,exist_ok=True)
 k,d=scale.lanes(tmp,False)
 h=(tmp/'kernel.hpp').read_text().replace('    U* e;','    U* e; const B* terminal; std::uint64_t* packets;')
 h=h.replace('ir_extra[14]','ir_extra[18]')
 h+='\n'+(HERE/'form.hpp').read_text()
 (tmp/'kernel.hpp').write_text(h)
 k=k.replace('enum Mode { Plain,','enum Mode { Route, Plain,')
 k=k.replace('if constexpr (mode!=Plain)','if constexpr (mode!=Plain && mode!=Route)')
 k=k.replace('U* issued','std::uint64_t* issued').replace('U w[16]','std::uint64_t w[16]').replace('U w[k], combined=0','std::uint64_t w[k]; U combined=0')
 k=k.replace('w[i]=b.e[s.x];','w[i]=mode==Route?b.packets[s.x]:b.e[s.x];')
 k=k.replace('w[i]=b.e[lanes[i].x]; combined|=w[i];','w[i]=mode==Route?b.packets[lanes[i].x]:b.e[lanes[i].x]; combined|=mode==Route?(lanes[i].x<16?tag:0):U(w[i]);')
 k=k.replace('b.e[s.x]&tag','(mode==Route?(s.x<16?tag:0):b.e[s.x]&tag)')
 k=k.replace('b.e[lanes[i].x]&tag','(mode==Route?(lanes[i].x<16?tag:0):b.e[lanes[i].x]&tag)')
 k=k.replace('for (auto x:b.anchors) b.e[x]|=tag;','if constexpr(mode!=Route)for (auto x:b.anchors) b.e[x]|=tag;').replace('for (auto x:b.anchors) b.e[x]&=~tag;','if constexpr(mode!=Route)for (auto x:b.anchors) b.e[x]&=~tag;')
 k=k.replace('    emit_word(b,s,word);','''    if constexpr(mode==Route){
      auto v=issued[i];U end=v&262143,n=(v>>18)&3;if(!n)n=4;
      for(U j=0;j<n;++j){U code=(v>>(20+11*j))&2047;emit_word(b,s,(code<<b.bits)|end);}
    } else emit_word(b,s,word);''')
 if os.environ.get('SPLIT_PHASES'):k='#define SPLIT_PHASES\n'+k
 k+='\nextern "C" void route_ir(BlockIR* b){walk<Route>(*b,4);}\n'+(HERE/'form.inc').read_text()
 # Common audited M2 driver, only its per-arm body replaced.
 for name in ('lane_reuse.cpp','lane_dictionary.hpp'):
  s=(BASE/'open_walk_skip'/name).read_text()
  if name=='lane_dictionary.hpp':
   s=edit(s,'struct Dictionary {','struct Dictionary {\n vector<array<int,3>> spans; vector<int> live_width,node_order;')
   s=edit(s,'int m=int(f.size()), bottom=0;', 'vector<int> live_id(nodes.size(),-1);for(int id:sides[0]){live_id[id]=live_width.size();live_width.push_back(nodes[id].w);}for(int id:sides[1])node_order.push_back(live_id[id]);int m=int(f.size()), bottom=0;')
   s=edit(s,'++bands;','++bands;spans.push_back({v.dst+off,width,h});')
  (tmp/name).write_text(s)
 d=d.replace('ir_extra[14]','ir_extra[18]')
 d=edit(d,'#include "../lane_reuse.cpp"','#include "lane_reuse.cpp"')
 start=d.index('    void run(U width,');end=d.index('\n};\n\nint main',start)
 d=d[:start]+(HERE/'driver.inc').read_text()+d[end:]
 manifest=json.loads((columns/'manifest.json').read_text());calls=[]
 for b in manifest['blocks']:
  assert hashlib.sha256((columns/b['file']).read_bytes()).hexdigest()==b['sha256']
  num=int(b['file'].split('-')[1].split('.')[0]);calls.append(f'run_column(argv[1],"{b["file"]}",{b["primary_index"]},{num});')
 d=d[:d.index('int main(int argc, char** argv) {')]+(HERE/'loader.inc').read_text()+'\nint main(int argc,char** argv){assert(argc==2);\n'+''.join(calls)+'}\n'
 (tmp/'kernel.cpp').write_text(k);(tmp/'driver.cpp').write_text(d)

def run(tmp,columns):
 generate(tmp,columns)
 inc=['-I',str(tmp),'-I',str(count.inc),'-I',str(scale.here),'-I',str(scale.root)]
 sp.run(['g++',*count.flags,'-Wno-misleading-indentation',*inc,'-S',str(tmp/'kernel.cpp'),'-o',str(tmp/'kernel.s')],check=True)
 sp.run(['g++','-O3','-std=c++17',*inc,'-c',str(tmp/'driver.cpp'),'-o',str(tmp/'driver.o')],check=True)
 source=(tmp/'kernel.s').read_text();outputs=[]
 for name,single,instrument in [('plain',False,False),('block',False,True),('single',True,True)]:
  exe=count.build(tmp,name,source,single=single,instrument=instrument)
  outputs.append(sp.check_output([exe,str(columns)]))
 assert outputs[1]==outputs[2]
 (HERE/('instructions-split.csv' if os.environ.get('SPLIT_PHASES') else 'instructions.csv')).write_bytes(outputs[1]);print(outputs[1].decode())
if __name__=='__main__':run(Path(sys.argv[2]).resolve(),Path(sys.argv[1]).resolve())
