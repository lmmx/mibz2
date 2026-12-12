#pragma once
#include "levels.hpp"
#include <random>
namespace entrant {
using namespace levels;
// Dense reference and witnesses are only for the structural census.
struct Truth{
    Meter meter;
    struct Path{u end,raw,length;};
    V<Path> path;
    V<u> cuts;
    Bytes terminal;
    u singles=0;
    void load(const V<Stripe>&p){
        V<u> order;
        singles=0;
        for(u k=0;k<p.size();k++){
            if(p[k].cut!=inf)order.push_back(k);
            singles+=p[k].width==1;
        }
        meter.run(p,order);
    }
    void split(const V<Stripe>&p,u stride){
        terminal.assign(p.size(),0);
        cuts.clear();
        u count=0;
        for(u k=0;k<p.size();k++)if(p[k].width==1){
            if(p[k].cut!=inf||(stride&&!(count%stride))){
                cuts.push_back(k);terminal[k]=1;
            }
            count++;
        }
        assert(count==singles&&!cuts.empty());
        auto&v=meter.which;
        Bytes seen(v.size());
        path.clear();
        u sum=0,n=0;
        for(auto k:cuts){
            u y=p[k].from,t=k,l=0,j=0;
            do{
                assert(!seen[y]++);
                auto&s=p[t];l+=s.times;j++;
                y=y-s.from+s.to;t=v[y];
            }while(!terminal[t]);
            path.push_back({t,j,l});
            sum+=l;n+=j;
        }
        assert(sum==meter.pos&&n==v.size());
    }
    void shuffle(std::mt19937&g){
        for(u j=1;j<cuts.size();j++){
            auto k=g()%(j+1);
            std::swap(cuts[j],cuts[k]);std::swap(path[j],path[k]);
        }
    }
};
struct Laboratory{
    struct Frame{u id,off,h,raw,born;};
    struct Lane{
        V<Frame> stack;
        u x=0,w=1,path=inf,since=0,raw=0,h=0,steps=0,need=0,work=0,stall=0;
        bool active=false;
    };
    struct Record{u owner=inf,to=0,raw=0,n=0;};
    struct Report{
        u rounds=0,actions=0,lost=0,wait=0,probes=0,tail=0,lanewait=0,peak=0,peakpath=0,
        locks=0,duration=0,open=0,scope=0,live=0,span=0,first=0,copies=0,foreign=0,
        longcopy=0,elsewhere=0,across=0,extra=0,zero=0,maxwait=0,maxdef=0,maxcalls=0;
    };
    V<Lane> lanes;
    V<Record> memo;
    V<u> order,rawused;
    Bytes taken;
    template<bool random=false>
    Report trial(const V<Stripe>&p,const Truth&t,u K,std::mt19937*gen=nullptr){
        Report b;
        lanes.assign(K,{});
        order.resize(K);std::iota(order.begin(),order.end(),0u);
        memo.assign(p.size(),{});taken.assign(p.size(),0);
        rawused.assign(p.size(),0);
        u next=0,finished=0,total=t.cuts.size(),open=0,active=0;
        while(finished<total){
            if constexpr(random)std::shuffle(order.begin(),order.end(),*gen);
            b.rounds++;
            u work=0,blocked=0;
            auto count=[&](Lane&q){work++;q.work++;q.steps++;q.stall=0;};
            auto emit=[&](u k,Lane&q){
                auto&s=p[k];
                assert(!taken[k]++);
                q.h+=s.times;q.raw++;
                b.first++;q.x=s.to;
            };
            for(u j:order){
                auto&q=lanes[j];
                if(!q.active){
                    if(next==total){b.tail++;continue;}
                    assert(q.stack.empty()&&q.w==1);
                    q.active=true;active++;q.path=next++;
                    q.since=q.h;q.need=q.raw;q.steps=0;
                    count(q);emit(t.cuts[q.path],q);continue;
                }
                assert(q.x<t.meter.which.size());
                u k=t.meter.which[q.x];
                auto&s=p[k];auto&r=memo[k];
                u off=q.x-s.from;
                if(q.w>s.width-off){
                    assert(!q.stack.empty());
                    auto a=q.stack.back();q.stack.pop_back();open--;
                    auto&v=memo[a.id];
                    assert(v.owner==j&&!v.raw&&q.raw>a.raw);
                    v.to=q.x;v.n=q.h-a.h;v.raw=q.raw-a.raw;
                    auto&e=t.meter.state[a.id];
                    assert(e.ready==v.to+1&&e.length==v.n&&e.mass==v.raw);
                    q.x+=a.off;q.w=q.stack.empty()?1:p[q.stack.back().id].width;
                    b.maxdef=std::max(b.maxdef,b.rounds-a.born+1);
                    count(q);continue;
                }
                if(t.terminal[k]){
                    auto c=t.path[q.path];
                    assert(q.w==1&&q.stack.empty()&&k==c.end&&q.raw-q.need==c.raw&&q.h-q.since==c.length);
                    count(q);
                    b.peakpath=std::max(b.peakpath,c.length);
                    b.maxcalls=std::max(b.maxcalls,q.steps);
                    q.active=false;finished++;active--;
                    continue;
                }
                if(q.w==s.width){
                    assert(!off&&r.owner==inf);
                    count(q);emit(k,q);continue;
                }
                if(r.owner==inf){
                    r.owner=j;
                    q.stack.push_back({k,off,q.h,q.raw,b.rounds});
                    q.w=s.width;open++;b.open++;
                    rawused[k]+=q.stack.size()>1?p[q.stack[q.stack.size()-2].id].width:1;
                    b.scope=std::max(b.scope,u(q.stack.size()));b.live=std::max(b.live,open);
                    count(q);emit(k,q);
                }else if(!r.raw){
                    assert(r.owner!=j&&lanes[r.owner].w>=s.width&&s.width>q.w);
                    b.wait++;blocked++;b.probes+=!q.stall;
                    b.maxwait=std::max(b.maxwait,++q.stall);
                }else{
                    count(q);
                    b.copies++;b.foreign+=r.owner!=j;b.zero+=!r.n;
                    b.longcopy+=r.n>8;b.elsewhere+=r.n>8&&r.owner!=j;
                    b.across+=(r.owner!=j)*r.n;
                    b.extra+=r.n;
                    rawused[k]+=q.w;
                    q.raw+=r.raw;q.h+=r.n;q.x=r.to+off;
                }
            }
            assert(work&&work<=K);
            b.actions+=work;b.lanewait=std::max(b.lanewait,blocked);
            b.locks+=blocked>0;b.duration+=active==K;
        }
        b.lost=b.rounds*K-b.actions;
        assert(b.wait+b.tail==b.lost&&!open&&!active&&b.first==p.size()&&b.open==t.meter.close.size());
        assert(b.copies==t.meter.hits&&b.longcopy==t.meter.refs.size());
        assert(b.actions==b.first+b.open+b.copies+total);
        for(u i=0;i<p.size();i++){
            assert(taken[i]&&rawused[i]==t.meter.state[i].count);
        }
        u sum=0,raw=0;
        for(auto&q:lanes){
            assert(q.stack.empty());
            b.span=std::max(q.work,b.span);b.peak=std::max(q.h,b.peak);
            sum+=q.h;raw+=q.raw;
        }
        assert(sum==t.meter.pos&&raw==t.meter.which.size());
        return b;
    }
};
}
