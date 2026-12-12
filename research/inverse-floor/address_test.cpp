#include "address.hpp"
using namespace address;
// Arbitrary positive-width interval exchanges. Every orbit must have
// some unit source; no relation to alphabet labels is required.
struct Trial{
    u state=0x243f6a88;
    u sample(u n){state^=state<<13;state^=state>>17;state^=state<<5;return state%n;}
    template<class T>void permute(V<T>&v){
        for(u i=1;i<v.size();i++)std::swap(v[i],v[sample(i+1)]);
    }
    V<S> p;V<u> unit,roots,order;Walk a,b;Bytes expected,emitted;
    u m=0,n=0;
    wide trials=0,full=0,opened=0,multiple=0,refused=0,visits=0;
    void create(){
        trials++;m=1+sample(45);n=0;p.clear();unit.clear();order.clear();
        for(u j=0;j<m;j++){
            u width=sample(2)?1:1+sample(7);
            if(width==1)unit.push_back(j);
            p.push_back({n,width,0,inf,burst::b(sample(256)),burst::b(sample(6))});
            order.push_back(j);n+=width;
        }
        permute(order);u x=0;
        for(u j:order){p[j].to=x;x+=p[j].width;}
        assert(x==n);
    }
    bool cut(bool all){
        V<u> step(n),id(n);Bytes seen(n);
        for(u j=0;j<p.size();j++){
            p[j].cut=inf;
            auto t=p[j];for(u x=0;x<t.width;x++){
                step[t.from+x]=t.to+x;id[t.from+x]=j;
            }
        }
        roots.clear();
        for(u i=0;i<n;i++)if(!seen[i]){
            V<u> options;u x=i;
            while(!seen[x]){
                seen[x]=1;u j=id[x];if(p[j].width==1)options.push_back(j);
                x=step[x];
            }
            assert(x==i);
            if(options.empty())return false;
            permute(options);if(!all)options.resize(1+sample(options.size()));
            for(u k:options){p[k].cut=roots.size();roots.push_back(k);}
        }
        permute(roots);
        return true;
    }
    void measure(Walk&h){
        h.start(p,n);h.run(p,roots);
        visits+=h.c.find;opened+=roots.size();multiple+=roots.size()>1;
    }
    void same(){
        assert(a.tile==b.tile);
        auto&x=a.c;auto&y=b.c;
        assert(x.frames==y.frames&&x.fresh==y.fresh&&x.copy==y.copy&&x.joins==y.joins);
        assert(x.live==y.live&&x.find==y.find&&x.hist==y.hist);
        for(u j=0;j<p.size();j++)if(p[j].width>1)assert(a.m[j]==b.m[j]);
    }
    void run(){
        create();if(!cut(true)){refused++;return;}
        full++;measure(a);
        for(u i=0;i<3;i++){
            for(u j=1;j<unit.size();j++)
                std::swap(p[unit[j]].to,p[unit[sample(j+1)]].to);
            assert(cut(i==0));measure(b);same();
        }
    }
};
int main(){
    Trial t;for(u j=0;j<120000;j++)t.run();
    std::cout<<"trials "<<t.trials<<" all cycles cut "<<t.full<<" refused "<<t.refused
         <<" openings "<<t.opened<<" multiroot "<<t.multiple<<" lookups "<<t.visits<<'\n';
}
