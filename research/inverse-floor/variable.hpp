#pragma once
#include "powers.hpp"
namespace variable {
using namespace powers;
struct Pair{
    u p=0,a=0,b=0;
    auto operator<=>(const Pair&)const=default;
};
struct Outcome{
    u ties=0,arcs=0,blocked=0,depth=1,invalid=0;
    V<u> counts;
};
struct Summary{
    u conflict=0,cycles=0,invalid=0,total=0,peak=0,first=0,depth=0,stuck=0;
    void record(const Outcome&o){
        conflict+=bool(o.ties);cycles+=bool(o.blocked&&!o.invalid);invalid+=o.invalid;
        total+=o.ties;peak=std::max(peak,o.ties);depth=std::max(depth,o.depth);
        if(!o.invalid)stuck+=o.blocked;
    }
};
struct Variables{
    u n=0;
    V<int> label;
    V<Pair> pairs;
    V<V<u>> wake;
    V<u> deg,distance,vertices,queue;
    Bytes live;
    V<Outcome> small[2];
    Summary overall[2];
    void make(const Spectrum&s,u upto=64){
        n=s.n;label=s.label;pairs.clear();
        wake.resize(n);deg.assign(n,0);distance.assign(n,1);live.assign(n,0);
        for(u j=0;j<2;j++){
            small[j].assign(upto+1,Outcome{});
            overall[j]={};overall[j].first=n;
        }
        V<V<u>> lag(n);
        for(auto&g:s.positions)for(u x:g)for(u y:g)if(x!=y)
            lag[(n+y-x)%n].push_back(x);
        for(u d=1;d<n;d++){
            for(u x:lag[d]){
                auto y=(x+d)%n;
                if(x>y)continue;
                for(u t:lag[d])if(x!=t)pairs.push_back({(n+t-x)%n,x,y});
            }
        }
        std::sort(pairs.begin(),pairs.end());
        assert(std::adjacent_find(pairs.begin(),pairs.end())==pairs.end());
    }
    void use(u x){
        if(!live[x]){
            assert(!deg[x]&&distance[x]==1&&wake[x].empty());live[x]=1;vertices.push_back(x);
        }
    }
    void add(u x,u y){
        use(x);use(y);wake[y].push_back(x);deg[x]++;
    }
    Outcome solve(const Spectrum&s,u from,u end,u p,u mode,bool detail){
        vertices.clear();queue.clear();
        Outcome r;
        for(u j=from;j<end;j++){
            auto [which,a,b]=pairs[j];assert(which==p);
            u x=(a+p)%n,y=(b+p)%n;
            assert(a<b&&label[a]==label[b]&&label[x]==label[y]&&label[x]>=0);
            if(mode&&label[x]==label[a]){
                // Equal-depth exits can be ambiguous. The corresponding
                // first steps must themselves be tied inside this group.
                while(label[x]==label[a]&&label[y]==label[a]){
                    if(x==a){assert(y==b);r.invalid=1;break;}
                    x=(x+p)%n;y=(y+p)%n;
                }
                if(r.invalid)break;
                if(label[x]<0||label[x]!=label[y])continue;
            }
            r.ties++;add(a,x);add(a,y);add(b,x);add(b,y);
        }
        for(u x:vertices){
            auto&w=wake[x];
            if(w.size()>1){
                std::sort(w.begin(),w.end());u previous=n;
                for(u y:w){
                    if(previous==y){assert(deg[y]);deg[y]--;}
                    previous=y;
                }
                w.erase(std::unique(w.begin(),w.end()),w.end());
            }
            r.arcs+=w.size();
        }
        for(u x:vertices)if(!deg[x])queue.push_back(x);
        for(u j=0;j<queue.size();j++){
            auto x=queue[j];r.depth=std::max(r.depth,distance[x]);
            for(u y:wake[x]){
                assert(deg[y]);
                distance[y]=std::max(distance[y],distance[x]+1);
                if(!--deg[y])queue.push_back(y);
            }
        }
        r.blocked=vertices.size()-queue.size();
        if(detail&&!r.invalid){
            r.counts.assign(r.depth+1,r.blocked);
            r.counts[0]=0;
            for(auto&g:s.positions)r.counts[0]+=g.size();
            for(u x:queue)for(u j=1;j<distance[x];j++)r.counts[j]++;
            if(r.counts[0]==0){r.depth=0;r.counts.resize(1);}
        }
        for(u x:vertices){wake[x].clear();live[x]=0;distance[x]=1;deg[x]=0;}
        if(r.invalid){r.ties=r.arcs=r.blocked=r.depth=0;}
        return r;
    }
    void run(const Spectrum&s,u upto=64){
        make(s,upto);u start=0;
        for(u p=1;p<n;p++){
            u end=start;while(end<pairs.size()&&pairs[end].p==p)end++;
            for(u j=0;j<2;j++){
                auto&z=overall[j];
                if(start==end&&p>upto){
                    if(p>=2)z.first=std::min(z.first,p);
                    continue;
                }
                auto r=solve(s,start,end,p,j,p<=upto);
                if(!j)assert(r.ties==end-start);
                z.record(r);
                if(p>=2&&!r.invalid&&!r.blocked)z.first=std::min(z.first,p);
                if(p<=upto)small[j][p]=r;
            }
            start=end;
        }
        assert(start==pairs.size());
    }
};
}
