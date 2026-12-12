#include "address.hpp"
using namespace address;
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\tn\tstripes\tbitmap\tS_S\tS_W\tW_S\tW_W\twide_slots\tlarge_offset\tweight\tadvance\tframes\tfresh\tequal\tcopy\tlive\tfind";
    for(auto name:Prices::labels)for(u j:Prices::cut)std::cout<<'\t'<<name<<j;
    std::cout<<'\n';
    Segments g;Weigh w;Walk a;Hidden h;Input s;Encode e;
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){
        h.project(z,z.symbol,96,false);
        emit_runs(z.used,h.known,z.p,s);g.build(s);
        assert(w.certify(s,g)&&w.valid);
        e.arrange(s,g,w,h.pairs);
        a.start(e.p,z.n);a.fixed(e.p,g);
        a.run(e.p,e.leaves);
        auto t=a.c;
        std::cout<<i<<'\t'<<z.n<<'\t'<<e.p.size()<<'\t'<<a.r.v.size()*sizeof(Rank::Cell);
        for(auto v:t.fixed)std::cout<<'\t'<<v;
        for(auto v:{t.slots,t.more,t.rare,t.search,t.frames,t.fresh,t.joins,t.copy,t.live,t.find})std::cout<<'\t'<<v;
        for(auto&a:t.hist)for(u v:a)std::cout<<'\t'<<v;
        std::cout<<'\n';
    });
}
