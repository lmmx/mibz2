// Can matching pay when it is done during wiring? Grant the two substreams
// of the band writer in their original relative order and at no extra cost.
#define SCALE_LIBRARY
#include "lane_scale.cpp"
struct Wiring {
    Scale& t;
    Layout& q;
    const Graph& g;
    int k,begin,bytes,mode,stores=0,aux=0;
    V map,holes;
    vector<U> out;
    Wiring(Scale& sim,Layout& layout,int which):t(sim),q(layout),g(t.g),
        k(g.m/2),begin(g.m-k),bytes(k<=65535?2:4),mode(which),
        map(k),holes(k),out(g.m,~0u){}
    void touch(int line) {
        if(mode==2)aux+=t.c.miss(line);
    }
    void put(int x,int y,int code) {
        stores+=t.c.miss(q.base+x/16);
        assert(out.at(x)==~0u);
        out[x]=U(code)<<q.bits|U(y);
    }
    void run() {
        constexpr int M=8*65536,F=9*65536;
        if(!mode) {
            for(auto [lo,n,h]:g.dict.spans)
                for(int x=lo;x<lo+n;++x)put(x,g.f[x],h);
        } else {
            // M stores slot/2 + 1. Zero denotes unassigned. F stores one
            // bit per fixed rank, set iff its odd slot is available.
            for(int j=0;j<k*bytes;j+=64)touch(M+j/64);
            for(int j=0;j<k;j+=512)touch(F+j/512);
            for(auto [lo,n,h]:g.dict.spans)
                for(int x=lo;x<min(lo+n,k);++x) {
                    int y=g.f[x],target;
                    if(y>=begin) {
                        touch(M+(y-begin)*bytes/64);
                        assert(!map[y-begin]);map[y-begin]=x+1;
                        target=2*x+1;
                    } else {
                        touch(F+x/512);holes[x]=1;target=2*y;
                    }
                    put(2*x,target,h);
                }
            int free=0;
            for(int j=0;j<k;++j) {
                touch(M+j*bytes/64);
                if(map[j])continue;
                while(free<k) {
                    touch(F+free/512);
                    if(holes[free])break;
                    ++free;
                }
                assert(free<k);map[j]=++free;
                touch(M+j*bytes/64);
            }
            auto translate=[&](int x) {
                if(x<begin)return 2*x;
                touch(M+(x-begin)*bytes/64);
                return 2*map[x-begin]-1;
            };
            for(auto [lo,n,h]:g.dict.spans)
                for(int x=max(lo,k);x<lo+n;++x) {
                    int a=translate(x),b=translate(g.f[x]);
                    put(a,b,h);
                }
            for(int x:g.anchor)assert(translate(x)==q.address[x]);
        }
        assert(out==q.direct);
        q.direct.swap(out);
    }
};
int main(int argc,char** argv) {
    int block=0;
    cout<<"block,crc,m,mode,base,slot_bytes,stores,scratch,edge,word,storage,total\n";
    for(int i=1;i<argc;++i) {
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try {c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n<65536)continue;
            int expected=checked_bytes(c);Graph g(c);++block;
            for(int mode:{0,1,2}) {
                Layout q(g,mode?5:0,0);
                for(int base:{0,341,683}) {
                    q.base=base;
                    Bank a,b;
                    Scale t(g,q,4,a,b);
                    Wiring stream(t,q,mode);stream.run();
                    t.walk();t.assemble(c,expected);
                    int storage=t.wm+t.am+t.map_m;
                    int total=storage+t.c.edge+t.c.word+stream.stores+stream.aux;
                    assert(q.direct==stream.out);
                    cout<<block<<','<<c.crc<<','<<g.m<<','<<mode<<','<<base<<','<<(mode?stream.bytes:0)
                        <<','<<stream.stores<<','<<stream.aux<<','<<t.c.edge<<','<<t.c.word
                        <<','<<storage<<','<<total<<'\n';
                }
            }
        }
    }
    return !block;
}
