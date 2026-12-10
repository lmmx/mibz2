"""Trace the identical formation implementation into the existing mixed replay."""
import sys, subprocess as sp
from pathlib import Path
from run import HERE,BASE,generate
columns=Path(sys.argv[1]).resolve();tmp=Path(sys.argv[2]).resolve()
generate(tmp,columns)
sp.run([sys.executable,str(BASE/'allsup_symmetry/reread/prepare.py'),str(tmp/'model')],check=True)
m=tmp/'model'
d=(tmp/'driver.cpp').read_text();loader=d[d.index('void run_column'):]
loader=loader.replace('Input data(g,c,size); data.run(4,block,c);','run(g,c,size,block);')
loader=loader.replace('block,crc,k,m,wire,peak,fragments,used,ordinary,direct,walk,assembly,ordinary_assembly,fallback_stage,fallback_escape,fallback_width','block,mode,offset,formation,walk,total,peak,fragments,escapes,payload,reserved_peak')
s='''
#define SCALE_LIBRARY
#include "lane_scale.cpp"
struct BlockIR { U m,bits,mask,anchors[16];U* e;std::uint16_t* half;U* exceptions; };
FourWay* cache;
int regions[8];int formation_fills;
void touch(int region,U off){formation_fills+=cache->miss(regions[region]+off/64);}
#define TOUCH(r,o) touch(r,o)
'''+(HERE/'direct.inc').read_text()+'''
void run(const Graph& g,const Column& c,size_t size,int block) {
 for(int mode:{0,1,2,3,4})for(int offset:{0,341,683}) {
    Layout q(g,mode==1?2:0,offset);Bank a,z;Scale t(g,q,4,a,z);
    cache=&t.c;formation_fills=0;
    regions[0]=offset;regions[1]=offset+(8*((g.m+6)/7)*2+63)/64;
    regions[2]=8*65536;regions[3]=9*65536;regions[4]=10*65536;
    regions[5]=11*65536;regions[6]=12*65536;regions[7]=13*65536;
    vector<Band> bands;for(auto s:g.dict.spans)bands.push_back({U(s[0]),U(s[1]),U(s[2])});
    vector<U> targets(g.f.begin(),g.f.end()),free_ids(2048),edge(g.m),extra(32768);
    vector<Half> cells(8*((g.m+6)/7)),index((g.m+6)/7);
    vector<Pending> pending(2048);
    Formation f{bands.data(),targets.data(),U(bands.size()),U(g.dict.entries.size()),index.data(),pending.data(),free_ids.data(),2048,32768,0,0,0,0,0,0};
    BlockIR b{};b.m=g.m;b.bits=1;while((1u<<b.bits)<b.m)++b.bits;b.mask=(1u<<b.bits)-1;
    b.e=edge.data();b.half=cells.data();b.exceptions=extra.data();
    std::copy(g.anchor.begin(),g.anchor.end(),b.anchors);
    if(mode==1){assert(direct_form(&b,&f));
        assert(f.used==q.spill.size());
        assert(std::equal(extra.begin(),extra.begin()+f.used,q.spill.begin()));
        for(int x=0;x<g.m;++x)assert(fetch(b,physical(x))==((U(g.dict.code[x])<<b.bits)|physical(g.f[x])));
    }else{
        if(mode>=2){f.cap=mode==2?0:2048;f.escape_cap=mode==3?0:32768;f.codes=mode==4?~0u:U(g.dict.entries.size());
            assert(!direct_form(&b,&f));q.base=14*65536+offset;regions[0]=q.base;}
        ordinary_form(&b,&f);assert(edge==q.direct);
    }
    int built=formation_fills;t.walk();t.assemble(c,size);
    int walked=t.wm+t.am+t.map_m+t.c.edge+t.c.word;
    size_t payload=mode==1?64*((g.m+27)/28)+4*f.used:4*g.m;
    size_t reserved=mode?64*((g.m+27)/28)+131072+2*((g.m+6)/7)+2048*36:4*g.m;
    if(mode>=2)reserved+=4*g.m;
    cout<<block<<','<<mode<<','<<offset<<','<<built<<','<<walked<<','<<built+walked<<','<<f.peak<<','<<f.fragments<<','<<f.used<<','<<payload<<','<<reserved<<'\\n';
 }
}
'''+loader
(m/'model.cpp').write_text(s)
inc=['-I',str(m),'-I',str(BASE/'allsup_symmetry/reread'),'-I',str(BASE/'open_walk_skip'),'-I',str(BASE/'bwt_surface_and_output_cuts/grammar')]
sp.run(['g++','-O3','-std=c++17',*inc,str(m/'model.cpp'),'-o',str(m/'model')],check=True)
output=sp.check_output([str(m/'model'),str(columns)])
(HERE/'fills.csv').write_bytes(output);print(output.decode(),end='')
