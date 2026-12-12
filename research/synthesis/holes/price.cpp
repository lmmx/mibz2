#include "direct.hpp"
#include "lazy.hpp"
#include <chrono>
#include <random>
using namespace holes;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point p){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-p).count();}
struct Trial{
    Input in;
    Segments g;
    Weigh w;
    Hidden h;
    Direct<0,false> now;
    Direct<1,false> slots;
    Direct<2,false> chain;
    Direct<3,false> free;
    lazy::Sweep<2,false> book;
    Bytes prov;
    wide fold[5]{};
    Trial(){
        for(auto s:{&now.late.storage,&slots.late.storage,&chain.late.storage,&free.late.storage})
            s->resize((1<<20)+16);
        prov.reserve(1<<20);
    }
    template<class T>
    void run(u round,u id,u pos,u arm,T&d,const Block&z,const Lap&l,const Bytes&side){
        constexpr bool recorded=std::is_same_v<T,lazy::Sweep<2,false>>;
        if constexpr(recorded)prov.resize(w.exact);
        auto start=Clock::now();
        d.init(in,g,w,h.pairs);
        d.build(false);
        assert(d.verify(side,z.crc));
        wide a=ns(start);
        if constexpr(recorded)d.late.render(prov);
        wide total=recorded?ns(start):a;
        Program q;q.seg=d.late.seg;
        if constexpr(recorded)fold[arm]+=observe(q,prov,side,l.decoded);
        else{
            for(auto&r:q.seg)r.at+=8;
            fold[arm]+=observe(q,d.late.storage,side,l.decoded);
        }
        std::cout<<round<<","<<id<<","<<pos<<","<<arm<<","<<a<<","<<total<<"\n";
    }
    void block(u round,u id,const Block&z,const Lap&l,u sign,u base){
        auto side=h.project(z,z.symbol,96,false);
        emit_runs(z.used,h.known,z.p,in);g.build(in);w.build(in,g);
        u pos=0;
        for(u index:{0,1,4,2,3}){
            u a=(base+id+sign*index)%5;
            switch(a){
                case 0:run(round,id,pos,a,now,z,l,side);break;
                case 1:run(round,id,pos,a,slots,z,l,side);break;
                case 2:run(round,id,pos,a,chain,z,l,side);break;
                case 3:run(round,id,pos,a,free,z,l,side);break;
                case 4:run(round,id,pos,a,book,z,l,side);break;
            }
            pos++;
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);Trial t;
    std::mt19937 g(515720);
    std::array<u,10> codes{0,1,2,3,4,5,6,7,8,9};
    std::shuffle(codes.begin(),codes.end(),g);
    std::cout<<"round,id,position,arm,early,total\n";
    for(u i=0;i<=10;i++){
        u c=i?codes[i-1]:0;
        for(auto&x:t.fold)x=0;
        each(argv[1],[&](u j,const Block&z,const Lap&l,const Bytes&){t.block(i,j,z,l,c<5?1:4,c%5);});
        for(auto x:t.fold)assert(x*4==2207528678264994632ULL);
        std::cerr<<"ok "<<i<<"\n";
    }
}
