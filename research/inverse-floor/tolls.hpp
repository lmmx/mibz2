#pragma once
#include "intervals.hpp"
#include <numeric>
namespace residence{
struct Piece{
    u size=0,small=0,big=0;
    u gain(u x,u y)const{return size*4+small*x+big*y;}
    Piece&operator+=(const Piece&q){
        size+=q.size;small+=q.small;big+=q.big;return *this;
    }
};
struct Picks{
    wide count[17][17][2]{};
    // Delete complete episodes of an optimal full-trace schedule.
    template<class F>static void cuts(const b*r,u m,u x,u y,F act){
        for(u j=0;j<m;){
            Piece z[16];u start=j,k=0;
            do{
                u t=j++;
                while(j<m&&!r[j])j++;
                z[k++]={j-t,u(r[t]!=0),0};
            }while(j<m&&r[j]!=2);
            auto better=[&](auto&a,auto&b){return a.gain(x,y)*b.size>b.gain(x,y)*a.size;};
            std::sort(z,z+k,better);
            z[k-1].big=r[start]==2;
            while(k>1&&better(z[k-1],z[k-2])){
                z[k-2]+=z[k-1];k--;
            }
            for(u i=0;i<k;i++)act(z[i]);
        }
    }
    void add(const Chain&c,const V<u>&p,const V<u>&q,u x,u y){
        V<std::array<b,16>> r(c.lines);Bytes n(c.lines);
        for(u i=1;i<=c.count();i++){
            auto j=c.line(i);assert(n[j]<16&&c.cost(i));
            r[j][n[j]++]=p[i]-p[i-1]+q[i]-q[i-1];
        }
        for(u j=0;j<c.lines;j++)cuts(r[j].data(),n[j],x,y,[&](Piece a){
            assert(a.size<=16&&a.size>=a.small&&a.small>=a.big);
            count[a.size][a.small][a.big]++;
        });
    }
};
// Unit cost to omit a demand. Cost d to miss. Boundary tolls buy a
// lower bound on every possible no-refresh schedule of erasures.
// This implements all d=1..8 in parallel. Lanes store a 7-bit residual.
inline constexpr wide one=0x0101010101010101ULL,ceilings=0x0807060504030201ULL;
inline wide update(wide v,u gap,wide&sum){
    wide w=v+wide(std::min(8u,gap))*one;
    wide delta=((w+128*one-ceilings)>>7)&one;
    wide clamp=delta*255;
    wide next=(w&~clamp)|(ceilings&clamp);
    wide served=((next+127*one)>>7)&one;
    sum+=served;
    return next-served;
}
using Scores=std::array<u,8>;
inline Scores tokens(const Chain&c,const V<u>&prior,u step,u offset,u&paid){
    u n=c.count();assert(step&&offset<step);
    Scores scores{};
    V<wide> residual(c.lines);
    wide sum=0;
    auto flush=[&](){
        for(u j=0;j<8;j++)scores[j]+=b(sum>>(8*j));
        sum=0;
    };
    V<u> ticks(n+1,0);
    paid=0;
    for(u i=1;i<=n;i++){
        if(i-1>=offset&&(i-1-offset)%step==0)paid++;
        ticks[i]=paid;
        auto&v=residual[c.line(i)];
        v=update(v,paid-ticks[prior[i]],sum);
        if(i%240==0)flush();
    }
    flush();return scores;
}
inline u freebest(u cap,u d,const Chain&c,const V<u>&prices){
    V<u> delta(c.lines),last(c.lines);
    u count=0,tot=0;
    for(u i=1;i<=c.count();i++){
        tot+=prices[i-1];
        u k=c.line(i),x=std::min(d,delta[k]+tot-last[k]);
        count+=bool(x);delta[k]=x-bool(x);last[k]=tot;
    }
    return count>cap*tot?count-cap*tot:0;
}
}
