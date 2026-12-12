#include "borrow.hpp"
#include <chrono>
using namespace borrow;
using Clock=std::chrono::steady_clock;
wide elapsed(Clock::time_point t){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();}
wide simple(const Bytes&t){
    wide f=0,w;u i=0;
    while(i+8<=t.size()){std::memcpy(&w,t.data()+i,8);f+=w;i+=8;}
    while(i<t.size())f+=t[i++];
    return f;
}
struct Trial{
    Input s;Segments g;Weigh w;Encode e;Hidden h;
    wide baseline=0,altered=0;
    void run(u i,const Block&z,const Lap&l,const Bytes&other){
        Cursor loc{other,z.start};assert(loc.marker());Block a;a.parse(loc);Lap alt;alt.trace(a);
        assert(a.end==z.end&&a.crc==z.crc);
        baseline+=simple(l.decoded);altered+=simple(alt.decoded);
        for(u mode=0;mode<3;mode++){
            auto t=Clock::now();Bytes side,side2;
            if(mode){
                Hidden h2;
                side=h.project(z,z.symbol,96,false);
                wide base=elapsed(t);
                side2=h2.project(a,a.symbol,96,false);
                assert(h2.known==h.known&&h2.pairs==h.pairs);
                t=Clock::now()-std::chrono::nanoseconds(base);
            }else{h.pairs.clear();h.known=z.symbol;}
            auto projection=elapsed(t);t=Clock::now();
            emit_runs(z.used,h.known,z.p,s);
            wide runs=elapsed(t);t=Clock::now();
            g.build(s);
            assert(w.certify(s,g)&&w.valid);
            wide weights=elapsed(t);t=Clock::now();
            e.arrange(s,g,w,h.pairs);wide prep=elapsed(t);t=Clock::now();
            assert(e.render(mode==2));wide ink=elapsed(t);t=Clock::now();
            e.seal();wide crc=elapsed(t);t=Clock::now();
            wide check=0;assert(e.stream(side,z.crc,check,nullptr));
            wide consume=elapsed(t);assert(check==simple(l.decoded));
            wide f=0;assert(e.stream(side,z.crc,f,&l.decoded)&&f==check);
            if(mode){
                f=0;assert(e.stream(side2,z.crc,f,&alt.decoded)&&f==simple(alt.decoded));
            }
            auto&c=e.c;
            std::cout<<i;
            for(u v:{mode,z.n,u(e.output.size()),u(s.r.size()),u(e.slots.size()),c.cycles,w.active,
               c.split,c.peel,c.fresh,c.lit,c.cloned,c.bytes,c.zero,c.frames,c.depth,c.finds,c.steps,c.paid})
               std::cout<<'\t'<<v;
            for(auto v:{e.bytes(),projection,runs,weights,prep,ink,crc,consume})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Trial study;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes other((std::istreambuf_iterator<char>(f)),{});
    std::cout<<"block\tmode\tn\tdecoded\truns\tslots\tcycles\tedits\tsplits\tpeel\tfresh\tliteral_bytes\tcopies\tcopied_bytes\tempty\tframes\tdepth\tfind\textra\tpaid\tcapacity\tprojection_ns\trun_ns\tweight_ns\tsetup_ns\trender_ns\tcrc_ns\tfold_ns\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){study.run(i,z,l,other);});
    std::cerr<<"x4 fold standard "<<study.baseline*4<<" changed "<<study.altered*4<<'\n';
}
