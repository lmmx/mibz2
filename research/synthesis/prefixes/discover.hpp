#pragma once
#include "levels.hpp"
namespace physical {
using namespace levels;
template<class Work>
Bytes discover(const V<Stripe>&p,u start,u length,Work&run){
    // Adapt the strict-width first occurrence method of line_dates.
    struct Location {u exit=inf,s=0,n=0,index=0;};
    struct Open{u id,off;int before;};
    V<u> owner;V<Open> stack;
    V<Location> loc(p.size());
    V<typename Work::Name> owed;
    Bytes loan(length,0xf1);
    u left=length;
    for(u i=0;i<p.size();i++){
        assert(p[i].from==owner.size());owner.insert(owner.end(),p[i].width,i);
    }
    auto write=[&](u i){
        const auto&t=p[i];assert(t.times<=left);left-=t.times;
        std::fill_n(loan.begin()+left,t.times,t.a);
    };
    assert(p[start].width==1);
    write(start);
    u x=p[start].to;
    for(;;){
        u i=owner[x],off=x-p[i].from,w=stack.empty()?1:p[stack.back().id].width;
        const auto&a=p[i];
        if(w>a.width-off){
            auto f=stack.back();stack.pop_back();
            auto&z=loc[f.id];z.exit=x;z.n=z.s-left;
            if(z.n>8){
                z.index=owed.size();
                owed.push_back(run.close(z.s,f.before));
            }else if constexpr (requires {run.small(f.before);})run.small(f.before);
            z.s=left;
            x+=f.off;continue;
        }
        if(i==start){assert(stack.empty());break;}
        auto&z=loc[i];
        if(w==a.width){assert(!off);write(i);x=a.to;continue;}
        if(z.exit==inf){
            z.s=left;
            stack.push_back({i,off,run.start()});
            write(i);x=a.to;
        }else{
            assert(z.s>=left&&z.n<=left);
            left-=z.n;
            if(z.n>8)run.issue(owed[z.index],left,z.s,z.n);
            else if(z.n)std::memcpy(loan.data()+left,loan.data()+z.s,z.n);
            x=z.exit+off;
        }
    }
    assert(!left);
    run.finish();return loan;
}
template<class F>void input(const char* path,F fn){
    Encode env;Segments g;
    Weigh weights;Input in;
    const V<Pair> empty;
    each(path,[&](u i,const Block&z,const Lap&l,const Bytes&){
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);weights.build(in,g);assert(weights.valid);
        env.arrange(in,g,weights,empty,false);
        fn(i,env.p,env.leaves[0],l.decoded,z.crc,weights.exact);
    });
}
inline void verify(const Bytes&output,const Bytes&gold,u crc){
    assert(output==gold);u r=~0u;for(auto c:output)r=feed(r,c);assert(~r==crc);
}
}
