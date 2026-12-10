"""Six verified columns; matched sealed instruction kernels, no post-wire packer."""
from pathlib import Path
import sys, subprocess as sp, json, hashlib
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
BASE=ROOT/'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0,str(BASE/'allsup_symmetry/reread/cover'))
import price
from scale import edit
import count

def generate(tmp, columns):
    tmp.mkdir(parents=True,exist_ok=True)
    k,d=price.generate(tmp)
    old=(BASE/'allsup_symmetry/reread/cover/pack.inc').read_text()
    direct=(HERE/'direct.inc').read_text()
    k=edit(k,old,direct)
    h=tmp/'kernel.hpp'
    hs=h.read_text().replace('extern "C" U pack(BlockIR*);','')
    declarations=direct[direct.index('struct Band'):direct.index('#ifndef TOUCH')]
    hs+='\n'+declarations+'\nextern "C" void ordinary_form(BlockIR*,Formation*);\nextern "C" bool direct_form(BlockIR*,Formation*);\n'
    h.write_text(hs)
    k=k.replace(declarations,'')
    # Scratch copy avoids modifying the audited generator.
    for name in ('lane_reuse.cpp','lane_dictionary.hpp'):
        s=(BASE/'open_walk_skip'/name).read_text()
        if name=='lane_dictionary.hpp':
            s=edit(s,'struct Dictionary {','struct Dictionary {\n vector<array<int,3>> spans;')
            s=edit(s,'++bands;','++bands;spans.push_back({v.dst+off,width,h});')
        (tmp/name).write_text(s)
    d=edit(d,'#include "../lane_reuse.cpp"','#include "lane_reuse.cpp"')
    d=edit(d,'        plain_ir(&b,width);','''        vector<Band> bands;
        for(auto a:g.dict.spans)bands.push_back({U(a[0]),U(a[1]),U(a[2])});
        vector<U> targets(g.f.begin(),g.f.end()), free_ids(2048);
        vector<Half> index((b.m+6)/7);
        vector<Pending> pending(2048);
        Formation f{bands.data(),targets.data(),U(bands.size()),U(dict.size()),
            index.data(),pending.data(),free_ids.data(),2048,32768,0,0,0,0,0,0};
        ir_count=0; ordinary_form(&b,&f); auto wire=ir_count;
        assert(edge==original);
        ir_count=0; plain_ir(&b,width);'''.replace('vector<Half>','vector<std::uint16_t>'))
    d=edit(d,'U used=pack(&b);','bool ok=direct_form(&b,&f); U used=f.used; assert(ok); assert(f.complete==(b.m+6)/7);')
    d=edit(d,'        covered(&b);','''        for(U j=0;j<b.m;++j) {
            U y=j+j/7,v=cells[y];
            U got=v>=32768?extra.at(v&32767):(U(cells[y|7])<<15)|v;
            assert(got==((U(g.dict.code[j])<<b.bits)|(U(g.f[j])+U(g.f[j])/7)));
        }
        for(U j=0;j<16;++j)assert(b.anchors[j]==U(g.anchor[j])+U(g.anchor[j])/7);
        covered(&b);''')
    d=edit(d,'<<g.m<<\',\'<<used',"<<g.m<<','<<wire<<','<<f.peak<<','<<f.fragments<<','<<used")
    d=d.replace('k,m,used,ordinary,pack,walk,assembly','k,m,wire,peak,fragments,used,ordinary,direct,walk,assembly')
    d=edit(d,'        auto ordinary=ir_count;','''        auto ordinary=ir_count;
        ir_count=0;assemble_ir(&b);auto ordinary_assembly=ir_count;
        assert(b.out==decoded.size() && !std::memcmp(output.data(),decoded.data(),b.out));''')
    d=d.replace('vector<std::uint16_t> index((b.m+6)/7);','std::unique_ptr<std::uint16_t[]> index(new std::uint16_t[(b.m+6)/7]);')
    d=d.replace('vector<Pending> pending(2048);','std::unique_ptr<Pending[]> pending(new Pending[2048]);')
    d=d.replace('vector<U> targets(g.f.begin(),g.f.end()), free_ids(2048);','vector<U> targets(g.f.begin(),g.f.end()); std::unique_ptr<U[]> free_ids(new U[2048]);')
    d=d.replace('std::vector<std::uint16_t> cells(8*((b.m+6)/7));','std::unique_ptr<std::uint16_t[]> cells(new std::uint16_t[8*((b.m+6)/7)]);')
    d=d.replace('vector<U> extra(32768);','std::unique_ptr<U[]> extra(new U[32768]);')
    for name in ('index','pending','free_ids','cells','extra'):d=d.replace(name+'.data()',name+'.get()')
    d=d.replace('extra.at(v&32767)','extra[v&32767]')
    d=d.replace("<<assembly<<'\\n'", "<<assembly<<','<<ordinary_assembly<<','<<fallback0<<','<<fallback1<<','<<fallback2<<'\\n'")
    d=d.replace('walk,assembly\\n','walk,assembly,ordinary_assembly,fallback_stage,fallback_escape,fallback_width\\n')
    # After verified success, exercise fallback replay from two forced failures.
    needle='        std::cout<<block'
    at=d.index(needle)
    d=d[:at]+'''        auto counted_walk=walk;
        for(U limit: {0u,1u,2u}) {
            b.bits=bits;b.mask=(1u<<bits)-1;
            for(U j=0;j<16;++j)b.anchors[j]=g.anchor[j];
            f.cap=limit?2048:0; f.escape_cap=limit==1?0:32768;f.codes=limit==2?~0u:U(dict.size()); ir_count=0;
            bool accepted=direct_form(&b,&f);assert(!accepted);
            ordinary_form(&b,&f);assert(edge==original);
            b.used=0;for(auto& seg:b.seg)seg.length=seg.end=0;
            plain_ir(&b,4);assemble_ir(&b);
            auto total=ir_count;
            if(limit==0)fallback0=total;else if(limit==1)fallback1=total;else fallback2=total;
            assert(b.out==decoded.size() && !std::memcmp(output.data(),decoded.data(),b.out));
        }
        walk=counted_walk;
''' + d[at:]
    # Save successful stats before failure probes.
    d=d.replace('auto counted_walk=walk;','auto counted_walk=walk;auto peak=f.peak,fragments=f.fragments; unsigned long long fallback0=0,fallback1=0,fallback2=0;')
    d=d.replace("<<f.peak<<','<<f.fragments", "<<peak<<','<<fragments")
    start=d.index('    int blocks=0;')
    manifest=json.loads((columns/'manifest.json').read_text())
    calls=[]
    for b in manifest['blocks']:
        raw=(columns/b['file']).read_bytes()
        assert hashlib.sha256(raw).hexdigest()==b['sha256']
        num=int(b['file'].split('-')[1].split('.')[0])
        calls.append(f'run_column(argv[1],"{b["file"]}",{b["primary_index"]},{num});')
    d=d[:start]+'\n'.join(calls)+'\nreturn 0;\n}\n'
    loader='''
void run_column(const char* dir,const char* file,int primary,int block) {
    std::ifstream src(std::string(dir)+"/"+file,std::ios::binary);assert(src);
    vector<Byte> l((std::istreambuf_iterator<char>(src)),{});
    Column c;c.n=l.size();c.primary=primary;
    array<int,256> count{},offset{};
    for(auto ch:l)++count[ch];
    for(int i=1;i<256;++i)offset[i]=offset[i-1]+count[i-1];
    for(int x=0;x<c.n;){int y=x+1;while(y<c.n && l[y]==l[x])++y;
        int ch=l[x];c.runs.push_back({x,offset[ch],y-x,ch});offset[ch]+=y-x;x=y;}
    Graph g(c);U crc=~0u;int previous=-1,streak=0;size_t size=0;
    for(auto ch:g.text){int copies=1,literal=ch;if(streak==4){copies=ch;literal=previous;previous=-1;streak=0;}
        else{streak=ch==previous?streak+1:1;previous=ch;}size+=copies;
        while(copies-->0){crc^=U(literal)<<24;for(int k=0;k<8;++k)crc=(crc<<1)^(crc>>31?0x04c11db7u:0);}}
    c.crc=~crc;assert(checked_bytes(c)==size);
    Input data(g,c,size); data.run(4,block,c);
}
'''
    d=edit(d,'int main(int argc, char** argv) {',loader+'\nint main(int argc, char** argv) {')
    (tmp/'kernel.cpp').write_text(k);(tmp/'driver.cpp').write_text(d)

def run(tmp,columns):
    generate(tmp,columns)
    inc=['-I',str(tmp),'-I',str(count.inc),'-I',str(price.scale.here),'-I',str(price.scale.root)]
    sp.run(['g++',*count.flags,*inc,'-S',str(tmp/'kernel.cpp'),'-o',str(tmp/'kernel.s')],check=True)
    sp.run(['g++','-O3','-std=c++17','-Wall','-Wextra','-Werror',*inc,'-c',str(tmp/'driver.cpp'),'-o',str(tmp/'driver.o')],check=True)
    source=(tmp/'kernel.s').read_text()
    outputs=[]
    for name,single,instrument in [('plain',False,False),('block',False,True),('single',True,True)]:
        exe=count.build(tmp,name,source,single=single,instrument=instrument)
        outputs.append(sp.check_output([exe,str(columns)]))
    assert outputs[1]==outputs[2]
    (HERE/'instructions.csv').write_bytes(outputs[1])
    print(outputs[1].decode(),end='')
if __name__=='__main__':run(Path(sys.argv[2]).resolve(),Path(sys.argv[1]).resolve())
