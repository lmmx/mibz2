#include "local.hpp"
#include <chrono>
#include <random>
using namespace local;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point p){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-p).count();}
struct Trial{
    Input in;
    Segments g;
    Weigh w;
    Hidden h;
    Early<1> four;
    Early<2> eight;
    Early<4> sixteen;
    Reverse<8,false> short8;
    Reverse<16,false> short16;
    std::array<Bytes,5> loans;
    wide fold[5]{};
    template<class T>
    void run(u round,u id,u pos,u arm,T&d,const Block&z,const Lap&l,const Bytes&side){
        auto start=Clock::now();
        d.init(in,g,w,h.pairs);
        d.construct(false);
        assert(d.verify(side,z.crc));
        wide early=ns(start);
        auto&b=[&]()->Program&{if constexpr(requires{d.book;})return d.book;else return d.books[0];}();
        auto t=Clock::now();b.render(loans[arm]);wide late=ns(t);
        fold[arm]+=observe(b,loans[arm],side,l.decoded);
        std::cout<<round<<","<<id<<","<<pos<<","<<arm<<","<<early<<","<<late<<"\n";
    }
    void block(u round,u id,const Block&z,const Lap&l,u sign,u base){
        auto side=h.project(z,z.symbol,96,false);
        emit_runs(z.used,h.known,z.p,in);g.build(in);w.build(in,g);
        u pos=0;
        for(u index:{0,1,4,2,3}){
            u a=(base+id+sign*index)%5;
            switch(a){
                case 0:run(round,id,pos,a,four,z,l,side);break;
                case 1:run(round,id,pos,a,eight,z,l,side);break;
                case 2:run(round,id,pos,a,short8,z,l,side);break;
                case 3:run(round,id,pos,a,sixteen,z,l,side);break;
                case 4:run(round,id,pos,a,short16,z,l,side);break;
            }
            pos++;
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);Trial t;
    std::mt19937 g(178432);
    std::array<u,10> codes{0,1,2,3,4,5,6,7,8,9};
    std::shuffle(codes.begin(),codes.end(),g);
    std::cout<<"round,id,position,arm,early,late\n";
    for(u i=0;i<=10;i++){
        u c=i?codes[i-1]:0;
        for(auto&x:t.fold)x=0;
        each(argv[1],[&](u j,const Block&z,const Lap&l,const Bytes&){t.block(i,j,z,l,c<5?1:4,c%5);});
        for(auto x:t.fold)assert(x*4==2207528678264994632ULL);
        std::cerr<<"ok "<<i<<"\n";
    }
}
