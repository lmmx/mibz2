#pragma once
#include "incumbent.hpp"
namespace residence{
struct Reflect:Promise{
    Bytes left,prior;
    void flip(){
        std::reverse(row.begin(),row.end());
        std::reverse(kept.begin(),kept.end());
    }
    Result charge(u m){
        if(m==0||m==3){
            if(m)flip();
            Result z=quote();
            if(m){flip();std::reverse(cost.begin(),cost.end());}
            return z;
        }
        Result z;
        setup();
        if(m==1)z.b=add(4096,24,z.base);
        else z.a=add(512,8,z.base);
        left.swap(cost);flip();setup();
        if(m==1)z.a=add(512,8,z.base);
        else z.b=add(4096,24,z.base);
        flip();std::reverse(cost.begin(),cost.end());
        u bound=z.base;
        for(u j=0;j<n;j++){
            cost[j]+=left[j]-4;
            if(kept[j]){
                z.k++;bound+=cost[j];
            }
        }
        z.work=4*z.k+8*z.a+24*z.b;
        assert(z.work==bound);return z;
    }
    // Mandatory primary. All paths are extended from position zero.
    void step(Result&z){
        assert(kept[0]&&n);
        from.resize(n+2);best.resize(n+2);
        best[1]=cost[0];from[1]=0;
        for(u i=2;i<=n+1;i++){
            u k=i>3?i-3:1;
            for(u j=k+1;j<i;j++)if(best[j]<best[k])k=j;
            best[i]=best[k]+(i>n?0:cost[i-1]);from[i]=k;
        }
        z.target=z.base+best[n+1];
        assert(z.target<=z.work);
        prior.swap(kept);kept.assign(n,0);
        u high=n;
        for(u i=from[n+1];i;i=from[i]){
            assert(high-(i-1)<=3);high=i-1;
            kept[high]=1;
        }
        assert(!high&&kept[0]);
        for(u j=0;j<n;j++)z.changes+=kept[j]!=prior[j];
    }
    using Sequence=std::array<Result,13>;
    Sequence settle(const Phase&v,u pair){
        init(v,40,false);
        u stop=0,lim=pair?2:4;Sequence path{};
        constexpr u arms[]={0,3,2,1};
        for(u i=0;i<12;i++){
            auto z=charge(arms[i%lim]);
            if(i)assert(z.work<=path[i-1].target);
            step(z);path[i]=z;
            stop=z.changes?0:stop+1;
            if(stop==lim){
                for(u j=i+1;j<12;j++)path[j]=z;
                break;
            }
        }
        auto z=quote();assert(z.work<=path[11].target);z.target=z.work;
        path[12]=z;
        return path;
    }
};
}
