#include "sail.hpp"
using namespace sail;
struct Pack{
    std::ofstream f;
    Draft d;
    Joint m;
    Collector c;
    Hidden h,j;
    u peak=0,used=0,whole=0,sum=0,bytes=0,over=0,wideWords=0;
    explicit Pack(const char*name):f(name,std::ios::binary){assert(f);}
    template<class X>void put(X x){f.write((const char*)&x,sizeof(x));assert(f);}
    template<class V>void vec(const V&v){
        put(u(v.size()));
        for(auto x:v)put(x);
    }
    void run(u i,const Block&z){
        h.project(z,z.symbol,96,false);
        j.project(z,h.known,96,false);
        assert(j.pairs==h.pairs&&j.known==h.known);
        // Use only canonical ranks, headers and the payload start bit.
        // Every boundary follows from the canonical code lengths in
        // these books, including those of the unresolved windows.
        d.build(z.used,z.p,j.known,j.pairs);
        d.compile(m,c);
        auto&t=m.t;
        put(i);put(t.n);vec(t.pool);vec(t.ops);vec(t.marks);put(m.pivot);vec(m.e);
        V<u> bounds{z.beg};
        for(u k=0;k<j.known.size();k++)bounds.push_back(bounds.back()+z.book(k).len[j.known[k]]);
        assert(bounds==z.bits);
        u first=bounds[0]/8,past=(bounds.back()+7)/8;
        bytes+=past-first+7;
        put(first);put(past);put(u(j.pairs.size()));whole+=bounds.back()-bounds[0];
        Tape v=j.known;
        for(auto p:j.pairs){
            auto word=[&](){
                wide x=0;
                for(u k=p.j;k<p.j+4;k++){
                    auto&b=z.book(k);u a=v[k];
                    assert(b.len[a]==bounds[k+1]-bounds[k]);
                    x=(x<<b.len[a])|b.code[a];
                }
                return x;
            };
            wide low=word();p.flip(v);wide high=word();p.flip(v);
            u start=bounds[p.j],n=bounds[p.j+4]-start;
            peak=std::max(peak,n);used++;sum+=n;
            if(n>32)wideWords++;
            assert(n&&low!=high&&n<=57);
            u a=start/8-first;
            assert(a<(1<<20)&&a<past-first);
            u shift=64-n-(start&7);
            put(a|(shift<<20)|(n<<26));put(low);put(high);
            u k=std::bit_width(low^high)-1;
            u index=start+n-1-k;
            assert(index<bounds[p.j+1]&&index>=bounds[p.j]);
            u bit=index-8*first;
            put((bit<<1)|u((low>>k)&1));
            over+=n+(start&7)>32;
        }
    }
    void finish(){
        std::cerr<<"windows "<<used<<" max "<<peak<<" bits "<<sum<<" of "<<whole
            <<" payload bytes incl guard "<<bytes<<" width>32 "<<wideWords
            <<" cross 4 bytes "<<over<<"\n";
    }
};
int main(int argc,char**argv){
    assert(argc==3);Pack p(argv[2]);
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){p.run(i,z);});
    p.finish();
}
