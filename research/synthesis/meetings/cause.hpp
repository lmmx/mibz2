#pragma once
#include "../prefixes/discover.hpp"
#include "../line_dates/policy.hpp"
namespace meetings{
using namespace physical;
constexpr u K=4;
using Clock=std::array<u,K>;
struct Stamp{u t,j;};
struct Op{u d,s,n;};
struct Pred {
    std::array<Clock,K> past{};
    void need(Stamp a,Stamp b){
        if(a.j==b.j)return;
        if(b.t>a.t)std::swap(a,b);
        assert(a.t>b.t&&b.t);
        past[a.j][b.j]=std::max(past[a.j][b.j],b.t);
    }
};
struct Date {
    Pred due;
    std::array<V<Op>,K> q;
    Clock load{};
    bool active()const{return *std::max_element(load.begin(),load.end())>0;}
};
struct BlockPlan {
    V<Date> dates;
    u size=0;
};
struct Make{
    using M=launch::Clock::Mask;
    struct Line {
        M when=0;
        std::array<Stamp,8> put{};
        u n=0;
        void update(Stamp a){
            assert(n<put.size());
            put[n++]=a;when|=launch::Clock::flag(int(a.t));
        }
    };
    struct Service {
        std::array<u,8> load{};
        u previous=inf,seat=inf;
    };
    struct Name{Clock observed;};
    V<Service> levels;
    V<Line> line;
    V<Clock> branch;
    BlockPlan g;
    u done=0,trueReads=0,announced=0,incident=0;
    explicit Make(u n):line((n+63)/64){g.size=n;}
    int start(){
        int z=branch.size();branch.push_back({});
        return z;
    }
    void small(int open){
        assert(size_t(open)+1==branch.size());
        for(auto x:branch.back())assert(!x);
        branch.pop_back();
    }
    Name close(int,int open){
        assert(size_t(open)+1==branch.size());
        auto x=branch.back();branch.pop_back();
        if(!branch.empty())for(u j=0;j<K;j++)branch.back()[j]=std::max(branch.back()[j],x[j]);
        return {x};
    }
    void put(u d,u s,u n,const Clock&inside){
        auto&v=g.dates;
        u x=d/64,y=(d+n-1)/64,a=s/64,b=(s+n-1)/64;
        assert(n>=9&&x<=y&&y<=a&&a<=b);
        M omit=(a>y?line[a].when:0u)|(b>y?line[b].when:0u);
        u ready=1+*std::max_element(inside.begin(),inside.end());
        u t=launch::Clock::next(int(ready),omit);
        if(v.size()<=t){v.resize(t+1);levels.resize(t+1);}
        auto&h=levels[t];
        if(h.previous!=y)h.seat=std::min_element(h.load.begin(),h.load.end())-h.load.begin();
        h.previous=x;h.load[h.seat]+=n;
        u j=h.seat%K;
        Stamp z{t,j};
        for(u k=0;k<K;k++)if(inside[k]){
            v[t].due.need(z,{inside[k],k});trueReads++;
        }
        auto contact=[&](u which){
            auto&l=line[which];
            for(u i=0;i<l.n;i++){
                auto q=l.put[i];incident++;
                v[std::max(q.t,t)].due.need(z,q);
            }
        };
        contact(y);
        if(a>y)contact(a);
        if(b>a)contact(b);
        line[x].update(z);if(x!=y)line[y].update(z);
        if(!branch.empty())branch.back()[j]=std::max(branch.back()[j],t);
        v[t].load[j]+=n;v[t].q[j].push_back({d,s,n});
        announced+=n;done++;
    }
    void issue(const Name&z,u d,u s,u n){put(d,s,n,z.observed);}
    void finish(){assert(branch.empty());}
};
inline V<Pred> audit(const BlockPlan&g){
    const auto&v=g.dates;
    struct Info{Clock write{},read{};};
    V<Info> lines((g.size+63)/64);V<Pred> want(v.size());
    for(u t=1;t<v.size();t++)for(u j=0;j<K;j++)for(auto a:v[t].q[j]){
        auto touch=[&](u b,bool w){
            for(u x=b/64;x<=(b+a.n-1)/64;x++){
                auto&l=lines[x];
                for(u i=0;i<K;i++){
                    if(l.write[i])want[t].need({t,j},{l.write[i],i});
                    if(w&&l.read[i])want[t].need({t,j},{l.read[i],i});
                }
                (w?l.write:l.read)[j]=t;
            }
        };
        touch(a.d,true);touch(a.s,false);
    }
    for(u t=1;t<v.size();t++)assert(want[t].past==v[t].due.past);
    return want;
}
}
