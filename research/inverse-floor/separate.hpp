#pragma once
#include "twins.hpp"
namespace separate{
using namespace twins;
struct Choice{
    Twist twist;
    u lo,hi,d,e;
    static Choice from(const Block&z,const Lap&l,const Twist&t){
        auto [lo,hi]=t.limits(z);
        u d=l.before[t.x],e=l.before[t.x+1];if(d>e)std::swap(d,e);
        assert(d&&d<e&&e<l.decoded.size());
        return {t,lo/8,hi/8,d,e};
    }
};
inline V<Choice> prepare(const Block&z,const Lap&l){
    V<Choice> y;
    auto v=candidates(z,l);
    for(auto&t:v)y.push_back(Choice::from(z,l,t));
    std::sort(y.begin(),y.end(),[](const Choice&a,const Choice&b){
        if(a.hi!=b.hi)return a.hi<b.hi;
        if(a.lo!=b.lo)return a.lo<b.lo;
        return a.twist.i<b.twist.i;
    });return y;
}
struct Half{
    static constexpr u cap=26;
    using Signed=std::int64_t;
    // Root = cut between last and first. A switch sees two outgoing
    // edges, one for each of its incidences in temporal order.
    V<std::pair<u,u>> times;
    void build(const V<Choice>&group,const V<u>&set){
        times.clear();
        for(u j=0;j<set.size();j++){
            auto&q=group[set[j]];times.emplace_back(q.d,j);times.emplace_back(q.e,j);
        }
        std::sort(times.begin(),times.end());
    }
    u count()const{
        Signed a[cap][cap]{};
        u n=times.size(),m=n/2;assert(m<=cap&&m);
        for(u j=0;j<n;j++){
            auto r=times[j].second;
            a[r][r]++;
            if(j+1<n)a[r][times[j+1].second]--;
        }
        Signed prev=1;
        for(u i=0;i+1<m;i++){
            auto p=a[i][i];
            assert(0<p&&p<=(1LL<<(i+1)));
            for(u j=i+1;j<m;j++){
                auto q=a[j][i];
                if(!q&&p==prev)continue;
                for(u k=i+1;k<m;k++){
                    auto val=a[j][k]*p-q*a[i][k];
                    assert(!(val%prev));a[j][k]=val/prev;
                }
            }
            prev=p;
        }
        assert(a[m-1][m-1]>0&&a[m-1][m-1]<=(1LL<<m));return u(a[m-1][m-1]);
    }
};
struct Partition{
    V<Choice> group;
    V<std::pair<u,u>> pos;
    V<u> take[2],seen;
    Half calc;
    u a=0,b=0,score=0,lo=0,hi=0;
    void reset(){
        for(auto&v:take)v.clear();
        group.clear();pos.clear();
        a=b=score=hi=0;lo=inf;
    }
    void append(const Choice&c){
        u j=group.size();
        for(u x:{c.d,c.e}){
            auto item=std::make_pair(x,j);
            auto it=std::lower_bound(pos.begin(),pos.end(),item);
            assert(it==pos.end()||it->first!=x);
            pos.insert(it,item);
        }
        group.push_back(c);
        lo=std::min(c.lo,lo);hi=std::max(c.hi,hi);
    }
    void solve(){
        u n=group.size(),in=0,best=0;
        seen.assign(n,0);score=0;
        for(u j=0;j<2*n;j++){
            if(j>=n)in-=--seen[pos[j-n].second]==1;
            in+=++seen[pos[j].second]==2;
            if(j+1>=n&&j+1<2*n&&in>score){score=in;best=j+1-n;}
        }
        a=best?pos[best].first:0;
        b=pos[best+n].first;
    }
    void choose(u m){
        for(auto&v:take)v.clear();
        for(u j=0;j<group.size();j++){
            auto&s=group[j];
            auto u=a<=s.d&&s.d<b,v=a<=s.e&&s.e<b;
            if(u==v)take[!u].push_back(j);
        }
        for(auto&v:take){assert(v.size()==score&&m<=score);v.resize(m);}
    }
    u orders(u side){calc.build(group,take[side]);return calc.count();}
};
struct Segregate{
    Partition part;
    Bytes occupied;
    u cur=0,blocked=0,used=0;
    void reset(const Block&z){
        occupied.assign(z.symbol.size(),0);cur=blocked=used=0;part.reset();
    }
    bool cut(const V<Choice>&all,u m,u gap=32){
        part.reset();
        for(;cur<all.size();){
            auto&h=all[cur++];
            if(h.lo<blocked||!h.twist.clear(occupied))continue;
            h.twist.take(occupied);used++;part.append(h);
            if(part.group.size()<2*m)continue;
            part.solve();
            if(part.score<m)continue;
            part.choose(m);blocked=part.hi+gap;
            return true;
        }
        return false;
    }
};
}
