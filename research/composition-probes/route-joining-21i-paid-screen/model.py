"""Matched named-stream LRU model, including ordinary epoch and 21i metadata."""
from pathlib import Path
import sys, subprocess as sp, json
HERE=Path(__file__).resolve().parent;ROOT=HERE.parents[2]
BASE=ROOT/'docs/journal/2026-12-08-routing-and-spelling';LEAP=BASE/'allsup_symmetry/leap'
tmp=Path(sys.argv[2]).resolve();tmp.mkdir(parents=True,exist_ok=True);columns=Path(sys.argv[1]).resolve()
sp.run([sys.executable,str(LEAP/'joint/prepare.py'),str(tmp)],check=True)
sp.run([sys.executable,str(LEAP/'valleys.py'),str(tmp)],check=True)
dh=tmp/'lane_dictionary.hpp';ds=dh.read_text()
ds=ds.replace('struct Dictionary {','struct Dictionary { vector<int> live_width,node_order;')
ds=ds.replace('int m=int(f.size()), bottom=0;', 'vector<int> live_id(nodes.size(),-1);for(int id:sides[0]){live_id[id]=live_width.size();live_width.push_back(nodes[id].w);}for(int id:sides[1])node_order.push_back(live_id[id]);int m=int(f.size()), bottom=0;')
dh.write_text(ds)
s=(LEAP/'valleys.cpp').read_text();s=s[:s.index('int main(')]
# Descriptor layout actually used by instruction screen: 12-byte bands + 4-byte p.
s=s.replace('top+i/8','top+(12*i)/64').replace('top+id++/8','top+(12*id++)/64').replace('top+g.dict.by_bottom[j]/8','top+(12*g.dict.by_bottom[j])/64').replace('top+b/8','top+(12*b)/64').replace('top+q/8','top+(12*q)/64')
s=s.replace('const int nb=g.dict.spans.size();','''const int nb=g.dict.spans.size();
    constexpr int meta=786432, positions=851968, source=917504, order=983040, terminals=1048576, runs=1114112;
    // Shared label creation, histogram and prefix setup; retained-run input is supplied.
    int rx=0,lx=0;
    for(auto r:c.runs){int n=r.len<=16?r.len:(c.primary>=r.source && c.primary<r.source+r.len);if(!n)continue;
      input+=wire.miss(runs+rx++/8);input+=wire.miss(meta+r.symbol/16);
      for(int z=0;z<n;++z)input+=wire.miss(labels+(lx+z)/64);
      lx+=n;
    }
    for(int a=0;a<257;++a)input+=wire.miss(meta+a/16);
''')
s=s.replace('for(int i=0;i<nb;i++)bands+=wire.miss(top+(12*i)/64);','''for(int i=0;i<nb;i++){
       bands+=wire.miss(source+i/16);
       {bands+=wire.miss(top+(12*i)/64);bands+=wire.miss(positions+i/16);bands+=wire.miss(terminals+g.dict.spans[i][2]/64);}
    }''')
s=s.replace('for(int a:l) input+=wire.miss(aux+next[a]++/32);','''int x=0;
        for(int a=0;a<1024;++a)input+=wire.miss(meta+32+a/16);
        for(int a:l){input+=wire.miss(labels+x/64);input+=wire.miss(meta+a/16);input+=wire.miss(meta+32+(a*4+(x>>16))/16);input+=wire.miss(aux+next[a]++/32);++x;}
        for(int a=0;a<1024;++a)input+=wire.miss(meta+32+a/16);''')
s=s.replace('input+=wire.miss(aux+k++/32);','''input+=wire.miss(meta+32+(g.dict.entries[h].bytes.back()*4)/16);
            input+=wire.miss(terminals+h/64);
            input+=wire.miss(aux+k++/32);''')
s=s.replace('bands+=wire.miss(top+(12*g.dict.by_bottom[j])/64);','bands+=wire.miss(top+(12*g.dict.by_bottom[j])/64);')
s=s.replace('int d=next[l[x]],k=pos[b]+x-lo;','''bands+=wire.miss(positions+b/16);bands+=wire.miss(meta+l[x]/16);
                bands+=wire.miss(meta+16+l[x]/16);bands+=wire.miss(terminals+h/64);
                bands+=wire.miss(meta+g.dict.entries[h].bytes.back()/16);
                int d=next[l[x]],k=pos[b]+x-lo;''')
s=s.replace('produce();\n        int k=0,id=0;', 'produce();int k=0,id=0;')
s=s.replace('top+(12*id++)/64','top+(12*id++)/64')
s=s.replace('for(int x=0;x<m;x+=64)input+=wire.miss(labels+x/64);','')
s=s.replace('int rel=d-pos[q];','bands+=wire.miss(positions+q/16);int rel=d-pos[q];')
s=s.replace('FourWay wire;', 'FourWay wire;auto descriptor=[&](int base,int i){int a=base+12*i/64,z=base+(12*i+11)/64;int r=wire.miss(a);if(a!=z)r+=wire.miss(z);return r;};')
for base, expr in [('top','i'),('source','i'),('top','id++'),('top','g.dict.by_bottom[j]'),('top','b'),('top','q')]:
 s=s.replace(f'wire.miss({base}+(12*{expr})/64)',f'descriptor({base},{expr})')
s=s.replace('if(!implicit)for(int z=0;', 'for(int a=0;a<256;++a){bands+=wire.miss(meta+17+a/16);bands+=wire.miss(meta+33+a/16);}if(!implicit)for(int z=0;')
# Preserve node ranges during top formation and traverse the live bottom order.
s=s.replace('auto produce=[&] {', 'auto produce=[&] {\n        constexpr int widths=1245184,node_order=1310720,first=1376256,many=1441792;\n        int nn=g.dict.live_width.size();\n        if(!left)for(int j=0;j<nn;++j){int node=g.dict.node_order[j];bands+=wire.miss(node_order+j/16);bands+=wire.miss(widths+node/16);bands+=wire.miss(first+node/16);}\n        for(int node=0;node<nn;++node){bands+=wire.miss(widths+node/16);bands+=wire.miss(first+node/16);if(left)bands+=wire.miss(many+node/16);}\n')
s=s.replace('for(int j=0;j<nb;j++) {', 'for(unsigned j=0;j<g.dict.node_order.size();++j){int node=g.dict.node_order[j];bands+=wire.miss(1310720+j/16);bands+=wire.miss(1376256+node/16);bands+=wire.miss(1441792+node/16);}\n        for(int j=0;j<nb;j++) {')
a=s.index('    auto produce=[&] {');b=s.index('    if(!left) {',s.index('    };',a))
s=s[:a]+(HERE/'preparation-model.inc').read_text()+s[b:]
s=s.replace('if(!left) {\n        // Idealized', 'if(!left) {\n        produce();\n        // Idealized')
s=s.replace('produce();int k=0,id=0;', 'int k=0,id=0;')
a=s.index('        for(unsigned j=0;j<g.dict.node_order.size();++j)');b=s.index('if(!implicit)for',a)
s=s[:a]+'        int out_index=0;\n        for(int j=0;j<nn;++j){int node=g.dict.node_order[j];bands+=wire.miss(node_order+j/16);bands+=wire.miss(first+node/16);bands+=wire.miss(many+node/16);\n            for(int a=0;a<manyband[node];++a){int i=firstband[node]+a;assert(i==g.dict.by_bottom[out_index]);bands+=wire.miss(index+out_index++/16);bands+=descriptor(top,i);}\n        }\n        '+s[b:]
s=s.replace('if(!j)bands+=descriptor(top,id++);', 'if(!j){bands+=descriptor(top,id++);input+=wire.miss(terminals+h/64);}')
s=s.replace('            input+=wire.miss(terminals+h/64);\n', '')
# Charge final output stores at each RLE emission, retaining cache state.
v=tmp/'valley_scale.cpp'
vs=v.read_text().replace('int prev=-1, streak=0, decoded=0;', 'int prev=-1, streak=0, decoded=0, output_fills=0;')
vs=vs.replace('decoded+=copies;', 'if(copies)for(int line=decoded/64;line<=(decoded+copies-1)/64;++line)output_fills+=c.miss(1179648+line);decoded+=copies;')
v.write_text(vs)
s=s.replace('int storage=run.wm+run.am+run.map_m;', 'int storage=run.wm+run.am+run.map_m+run.output_fills;')
# Driver raw columns, with independent dense reference and CRC as original.
loader=(HERE/'loader.inc').read_text()
loader=loader[:loader.index('    if(std::getenv')] if '    if(std::getenv' in loader else loader[:loader.index('if(std::getenv')]
loader+='replay(block,c,g,size,0,0);replay(block,c,g,size,2,1,true);\n}\n'
loader=loader.replace('U crc','unsigned crc').replace('U(literal)','unsigned(literal)')
s+=loader+'\nint main(int argc,char** argv){assert(argc==2);\n'
for b in json.loads((columns/'manifest.json').read_text())['blocks']:
 s+=f'run_column(argv[1],"{b["file"]}",{b["primary_index"]},{int(b["file"].split("-")[1].split(".")[0])});\n'
s+='}\n';(tmp/'model.cpp').write_text(s)
inc=[tmp,LEAP,BASE/'allsup_symmetry/reread',BASE/'open_walk_skip',BASE/'bwt_surface_and_output_cuts/grammar']
sp.run(['g++','-std=c++17','-O3',*[v for p in inc for v in ['-I',str(p)]],str(tmp/'model.cpp'),'-o',str(tmp/'model')],check=True)
out=sp.check_output([str(tmp/'model'),str(columns)]);(HERE/'fills.csv').write_bytes(out);print(out.decode())
