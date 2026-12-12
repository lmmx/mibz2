#pragma once
#include "tolls.hpp"
#include <cstdint>
namespace residence{
using i64=std::int64_t;
template<u Width>struct Priced{
    static constexpr u unit=1024,bin=Width,hit1=4*unit,hit2=12*unit,hit3=36*unit;
    struct Price{u x=0,y=0;};
    struct Tick{int x=0,y=0;};
    struct Result{
        i64 certificate=0;
        u erase=0;
        V<Price> at;
        V<b> witness;
        u pass=0;
    };
    static u count(u n){return (n+bin-1)/bin;}
    V<Price> prefix;
    V<u> residual;
    V<b> route;
    V<Tick> diff;
    u ca,cb;
    explicit Priced(u a=512,u b=4096):ca(a),cb(b){}
    // A charged demand may leave the line at any level for free.
    // If preserving the outer or inner copy on an erasure, taking
    // a hit at that level is no dearer when penalty >= hit2.
    i64 price(const Chain&c,const Intervals&h,const V<Price>&at,u penalty,bool tie){
        assert(penalty>=hit2&&at.size()==count(c.n)&&c.n==c.count());
        prefix.resize(at.size()+1);prefix[0]={};
        for(u j=0;j<at.size();j++){
            auto q=prefix[j];prefix[j+1]={q.x+at[j].x,q.y+at[j].y};
        }
        auto p=prefix.back();
        i64 cost=-i64(p.x)*ca-i64(p.y)*cb;
        residual.assign(c.lines,0);route.resize(c.n+1);
        for(u i=1;i<=c.n;i++){
            const auto r=prefix[count(i)],s=prefix[count(h.previous[i])];
            auto&delta=residual[c.line(i)];
            u a=r.x-s.x+hit1,v=delta+std::min(a,hit2)+r.y-s.y;
            u take=std::min(hit3,v);
            cost+=std::min(penalty,take);
            delta=take-std::min(penalty,take);
            // low bits: what answers the kept demand, high bits:
            // skip unless the next same-line demand requires it
            u level=v+tie<=hit3?(a+tie<=hit2?1:2):3;
            route[i]=b(level|((take+tie>penalty)?4:0));
        }
        return cost;
    }
    u witness(const Chain&c,const Intervals&h,u penalty,i64 want){
        u erased=0;
        diff.assign(count(c.n)+1,{});
        i64 audit=0;
        for(u i=c.n;i;i--){
            auto v=route[i];
            if(v>=4){erased++;audit+=penalty;continue;}
            if(v==3){audit+=hit3;continue;}
            auto j=h.previous[i];
            if(j)route[j]&=3;
            auto a=count(j),z=count(i);
            if(v==1){
                diff[a].x++;diff[z].x--;
                audit+=hit1+prefix[z].x-prefix[a].x;
            }else audit+=hit2;
            diff[a].y++;diff[z].y--;
            audit+=prefix[z].y-prefix[a].y;
        }
        assert(want==audit-i64(prefix.back().x)*ca-i64(prefix.back().y)*cb);
        return erased;
    }
    // Integer price search. The output of every single iteration is
    // already a certificate. Update only changes tightness.
    Result search(const Chain&c,const Intervals&h,u penalty,u tries){
        V<Price> at(count(c.n),{512u,96u});
        Result best;best.certificate=std::numeric_limits<i64>::min();
        for(u t=0;t<tries;t++){
            i64 score=price(c,h,at,penalty,t&1);
            auto erase=witness(c,h,penalty,score);
            if(score>best.certificate)best={score,erase,at,route,t};
            int x=0,y=0;
            for(u i=0;i<at.size();i++){
                x+=diff[i].x;y+=diff[i].y;
                assert(x>=0&&y>=x);
                auto step=[&](u p,int load,u budget,u start){
                    // Diminishing projected change with symmetric cap.
                    if(!budget)return u(8*unit);
                    auto denom=(t<3?2:t<8?3:t<14?5:8);
                    i64 move=(i64(load)-budget)*std::max(p,start)/(budget*denom);
                    return u(std::clamp<i64>(i64(p)+move,p/3,8*unit));
                };
                at[i]={step(at[i].x,x,ca,180),step(at[i].y,y,cb,45)};
            }
        }
        return best;
    }
    struct Pair{u kept=0,miss1=0,miss2=0;wide hash=0;};
    Pair actual(const Chain&c,const Result&z){
        Chain retained;retained.lines=c.lines;
        wide hash=0;
        for(u i=1;i<=c.n;i++)if(z.witness.at(i)<4){
            retained.see(c.line(i),true);hash=hash*509+i;
        }
        assert(retained.n+z.erase==c.n);
        Intervals k;k.build(retained);V<u> p;
        k.best(retained,ca,p);u a=p.back();
        k.best(retained,cb,p);u b=p.back();
        return {retained.n,a,b,hash};
    }
};
using Coupled=Priced<256>;
}
