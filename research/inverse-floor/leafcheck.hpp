#pragma once
#include "leafloan.hpp"
#include <random>
namespace sharedloan{
struct SmallPool{
    std::mt19937 seed{27483};
    u pick(u m){return seed()%m;}
    template<u P>void test(){
        Pool<P> pool;
        struct Log{u pos;Bytes bytes;};
        for(u r=0;r<400;r++){
            u k=1+pick(20);
            V<End> q(k);V<Bytes> refs(k);V<Log> log;
            V<std::array<u,4>> program;
            u n=0,h=pick(250);
            for(u j=0;j<h;j++){
                u a=pick(k),op=j?pick(4):0;
                u src=op>1?pick(j):0;
                u b=op==0?pick(256):op==1?pick(9):program[src][2];
                if(n+b>100000)break;
                program.push_back({a,op,b,src});n+=b;
            }
            pool.reset(n,k);
            for(auto [a,op,len,src]:program){
                auto&e=q[a];
                Bytes y;
                if(op==0){
                    b letter=pick(256);pool.fill(e,letter,len);y.assign(len,letter);
                }else if(op==1){
                    wide w=(wide(seed())<<32)^seed();pool.write(e,w,len);
                    for(u i=0;i<len;i++)y.push_back(b(w>>(8*(len-i-1))));
                }else{
                    pool.copy(e,log[src].pos,len);
                    y=log[src].bytes;
                }
                log.push_back({e.pos(),y});
                refs[a].insert(refs[a].begin(),y.begin(),y.end());
                if(len<=8){
                    wide v=0;for(b x:y)v=(v<<8)|x;
                    assert(pool.read(e.pos(),len)==v);
                }
            }
            for(u a=0;a<k;a++){
                Bytes y;
                pool.visit(q[a].pos(),refs[a].size(),[&](const b*x,u m){y.insert(y.end(),x,x+m);});
                assert(y==refs[a]);
            }
            assert(pool.used*P<=n+k*(P-1));
        }
    }
    void all(){
        test<8>();test<16>();test<64>();test<256>();test<4096>();
        std::cerr<<"2000 page trials, all letters and mixed cross-lane requests passed\n";
    }
};
}
