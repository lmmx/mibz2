#pragma once
#include "levels.hpp"
#include "own.hpp"
namespace own{
using Triple=std::array<u,3>;
template<u Arm>void audit(const levels::Meter&q,Writer<Arm>&v){
    assert(v.issued==q.refs.size()&&v.size==q.pos);
    if constexpr(v.graded)assert(v.rows==q.longest);
    if constexpr(!v.immediate){
        std::array<V<Triple>,v.groups> plan;
        for(auto r:q.refs){
            auto t=q.state[r.id];
            u row=v.graded?r.layer-1:0;
            u c=v.types*row+(v.types==1?0:group(t.length));
            plan[c].push_back({r.start+t.length,t.back,t.length});
        }
        for(u k=0;k<v.groups;k++){
            auto&a=v.bank[k];auto&d=plan[k];
            if constexpr(v.linked){
                std::array<u,v.lanes> tail{};
                for(u i=0;i<d.size();i++){
                    auto&prev=tail[i%v.lanes];
                    auto [pos,h,n]=d[i];
                    wide code=0;
                    std::memcpy(&code,v.line()-pos,8);
                    assert(code==(h|(wide(n)<<20)|(wide(prev)<<40)));
                    prev=pos;
                }
                assert(tail==a.link&&d.size()==a.tail);
            }else{
                assert(a.size()==d.size());
                for(u i=0;i<d.size();i++){
                    auto [pos,h,n]=d[i];
                    assert(a[i]==(h|(wide(n)<<20)|(wide(pos)<<40)));
                }
            }
        }
    }
}
struct Synthetic{
    template<u arm>void run(){
        Writer<arm> v;
        // A zero leading literal followed immediately by a reuse:
        // 16 nested equal-size copies, each with a higher level.
        for(u n:{9,15,16,17,31,32,33,63,64,95,96,127,128,159,160,255,256,900}){
            v.reset(n*17,1);
            v.enter();
            for(u j=0;j<n;j++)v.add(j^79,1);
            v.seal(n);u x=v.address(0,n);
            for(u t=1;t<=16;t++){
                v.enter();v.add(6,0);v.request(wide(x)<<32,n);v.seal(n);
                if(t<16)x=v.address(t*n,n);
            }
            if constexpr(v.graded){
                bool bad=false;
                try{v.address(16*n,n);}catch(const std::overflow_error&){bad=true;}
                assert(bad);
            }
            v.done();v.deliver();
            for(u j=0;j<n*17;j++)assert(v.at()[j]==b((n-j%n-1)^79));
        }
        // Several simultaneous chains in each class with small
        // literal overpaint between the already issued commands.
        for(u t=1;t<=12;t++){
            u n=384+8;
            for(u i=0;i<t;i++)n+=384+i%8;
            v.reset(n,1);v.enter();v.add(71,255);v.add(71,129);v.seal(384);
            u x=v.address(0,384);
            v.add(71,8);auto r=v.recent(8);
            for(u i=0;i<t;i++){v.request(wide(x)<<32,384);v.request(r,i%8);}
            v.done();v.deliver();
            assert(std::all_of(v.at(),v.at()+n,[](b x){return x==71;}));
        }
    }
    void all(){
        run<0>();run<1>();run<2>();run<3>();run<4>();run<5>();run<6>();
        std::cerr<<"16 levels, overflow, zero and maximum weights, all groups and short writes passed\n";
    }
};
}
