#define SCALE_LIBRARY
#include "lane_scale.cpp"
int main(int argc,char** argv) {
    int blocks=0;
    cout<<"block,arm,base,crc,m,bands,controls,payload,escapes,side_reads,groups,peak,fragments,aliases,capacity_bytes,max_aliases,straddles,stock_fallback,matches,map_reads,solo,edge,word,storage,total\n";
    for(int i=1;i<argc;++i) {
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL) continue;
            Column c;
            try {c=unpack(in);} catch(Incomplete&) {break;}
            win=0;if(c.n<65536)continue;
            int expected=checked_bytes(c);Graph g(c);++blocks;
            for(int arm=0;arm<7;++arm) {
                Layout q(g,arm,0);
                for(int shift:{0,341,683}) {
                    q.base=shift;q.lines2=0;if(arm==2)q.extra=0;
                    Bank a,b;
                    Scale t(g,q,4,a,b);t.walk();t.assemble(c,expected);
                    for(int x:g.anchor)assert(!q.tagged[x]);
                    int s=t.wm+t.am+t.map_m;
                    cout<<blocks<<','<<arm<<','<<shift<<','<<c.crc<<','<<g.m<<','<<g.dict.bands
                        <<','<<t.controls<<','<<q.working<<','<<q.esc<<','<<(arm==2?q.extra:0)
                        <<','<<q.groups<<','<<q.peak<<','<<q.frags<<','<<q.aliases
                        <<','<<(arm==3?q.extra:0)<<','<<q.largest<<','<<q.lines2<<','<<q.unavailable<<','<<q.matches
                        <<','<<q.probes<<','<<t.edges.edge<<','<<t.c.edge<<','<<t.c.word<<','<<s
                        <<','<<t.c.edge+t.c.word+s<<'\n';
                }
            }
        }
    }
    return !blocks;
}
