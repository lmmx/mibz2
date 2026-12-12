#pragma once
#include "together.hpp"
namespace residence{
using fee=std::uint16_t;
struct Primitive{
    static constexpr u unit=1024,base=4*unit,factor=720720,max=16;
    using Price=Coupled::Price;
    // Input is the toll prefix at the m successive appearances.
    // Index 0 is the virtual prefill.
    u m,g[17][17]{},best[17]{},mark[17]{},hull[17]{},h;
    wide label[17]{};
    static u cell(Price a,Price b){
        assert(a.x<=b.x&&a.y<=b.y);
        return base+std::min(32*unit,b.y-a.y+std::min(8*unit,b.x-a.x));
    }
    void reset(u n,const Price*p){
        assert(n<=max);m=n;
        for(u j=1;j<=n;j++)for(u i=0;i<j;i++)g[i][j]=cell(p[i],p[j]);
    }
    void assign(){
        // Shortest increasing paths. Ties can only matter away from
        // strict vertices of the lower convex hull.
        u dp[17][17],which[17][17];
        for(u k=1;k<=m;k++){
            best[k]=inf;
            for(u j=k;j<=m;j++){
                u v=g[0][j],z=0;
                if(k>1){
                    v=inf;
                    for(u i=k-1;i<j;i++){
                        u a=dp[k-1][i]+g[i][j];
                        if(a<v){v=a;z=i;}
                    }
                }
                dp[k][j]=v;which[k][j]=(z?which[k-1][z]:0)|(1u<<j);
                if(v<best[k]){best[k]=v;mark[k]=which[k][j];}
            }
        }
        h=1;hull[0]=0;
        for(u k=1;k<=m;k++){
            while(h>=2){
                u a=hull[h-2],b=hull[h-1];
                if((best[k]-best[b])*(b-a)>(best[b]-best[a])*(k-b))break;
                h--;
            }
            hull[h++]=k;
        }
        for(u j=1;j<h;j++){
            u a=hull[j-1],b=hull[j];
            assert(!(mark[a]&~mark[b])&&best[b]>=best[a]);
            wide price=wide(best[b]-best[a])*(factor/(b-a));
            u v=mark[b]^mark[a];
            assert(u(std::popcount(v))==b-a&&price>=wide(base)*factor&&price<=wide(36*unit)*factor);
            while(v){auto i=std::countr_zero(v);v&=v-1;label[i]=price;}
        }
    }
    // Compute the most violated supporting inequality over all
    // subsets without using the convex hull or submodularity theorem.
    void audit()const{
        i64 d[17];d[0]=0;wide sum=0;
        for(u j=1;j<=m;j++){
            i64 best=std::numeric_limits<i64>::max();
            for(u i=0;i<j;i++)best=std::min(best,d[i]+i64(g[i][j])*factor);
            d[j]=best-i64(label[j]);assert(d[j]>=0);sum+=label[j];
        }
        if(m)assert(!d[m]&&sum==wide(best[m])*factor);
    }
    u answer(u charge)const{
        wide total=0;
        for(u i=1;i<=m;i++)total+=std::min(wide(charge)*factor,label[i]);
        assert(total%factor==0);return u(total/factor);
    }
};
struct Weights{
    struct Line{u at[16];};
    V<Line> visits;
    Bytes lengths;
    V<fee> tape;
    Primitive word;
    wide dust=0,total=0,loss=0,rent=0;
    u passes=0,groups=0,edges=0;
    void make(const Chain&c,const Coupled::Result&q){
        dust=total=loss=rent=0;passes=q.pass;groups=edges=0;
        V<Coupled::Price> pos(1);
        for(auto&v:q.at)pos.push_back({pos.back().x+v.x,pos.back().y+v.y});
        rent=wide(pos.back().x)*512+wide(pos.back().y)*4096;
        visits.resize(c.lines);lengths.assign(c.lines,0);tape.resize(c.n);
        for(u i=0;i<c.n;i++){
            auto x=c.rows[i];assert(lengths[x]<16);
            visits[x].at[lengths[x]++]=i;
        }
        for(u j=0;j<c.lines;j++){
            u m=lengths[j];auto&v=visits[j];
            Coupled::Price prefix[17];prefix[0]={};
            for(u k=0;k<m;k++)prefix[k+1]=pos[1+v.at[k]/256];
            word.reset(m,prefix);word.assign();word.audit();
            groups+=word.h-1;
            u cut=16*1024;
            auto opt=word.answer(cut);total+=opt;
            for(u k=0;k<m;k++){
                u p=word.label[k+1]/word.factor;
                tape[v.at[k]]=fee(p);
                dust+=word.label[k+1]%word.factor;
                opt-=std::min(p,cut);
            }
            loss+=opt;
            for(u k=1;k<word.h;k++)edges+=word.hull[k]-word.hull[k-1]>1;
        }
        assert(total==rent+q.certificate);
    }
};
}
