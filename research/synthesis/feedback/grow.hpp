#pragma once
#include "graph.hpp"
namespace feedback{
struct Growth{
    const Graph&g;
    int remaining;
    VI due,order,ready;
    bool backward;
    Growth(const Graph&v,bool reverse):g(v),remaining(g.r),due(g.r),backward(reverse){
        order.reserve(g.r);ready.reserve(g.r);
        for(int i=0;i<g.r;i++)due[i]=g.mark[i].w;
    }
    template<class F>void process(int v,F change){
        assert(due[v]>0);
        ready.push_back(v);
        while(!ready.empty()){
            int i=ready.back();ready.pop_back();order.push_back(i);
            due[i]=-1;remaining--;
            auto a=backward?g.mark[i].in:g.mark[i].out;
            g.each(a,[&](Port p,int){
                auto j=backward?p.tail:p.head;
                if(due[j]<0)return;
                assert(due[j]>=p.len);
                due[j]-=p.len;
                if(!due[j])ready.push_back(j);
                else change(j);
            });
        }
    }
    VI end(){
        assert(!remaining);
        if(backward)std::reverse(order.begin(),order.end());
        return order;
    }
    VI prescribed(const VI&a){
        for(int i:a)if(due[i]>0)process(i,[](int){});
        return end();
    }
    VI score(int mode){
        using Score=std::pair<int64_t,int>;
        std::priority_queue<Score> q;
        auto grade=[&](int i)->int64_t{
            int64_t w=g.mark[i].w,d=due[i],done=w-d;
            switch(mode){
                case 0:return -d;
                case 1:return done;
                case 2:return 100000000LL*done/w;
                case 3:return 1000000LL*(done+1)/(d*d);
                case 4:return done-d;
                case 5:return -d*(g.n+1LL)+w;
                default:return -d;
            }
        };
        auto touched=[&](int v){q.emplace(grade(v),v);};
        process(g.big,touched);
        while(remaining){
            assert(!q.empty());
            auto [w,i]=q.top();q.pop();
            if(due[i]<=0||w!=grade(i))continue;
            process(i,touched);
        }
        return end();
    }
    // Intrusive candidate buckets. Every touched vertex has strictly
    // decreasing, positive missing mass until ready, then is ignored.
    VI cheap(int mode){
        int peak=g.mark[g.big].w,cur=peak;
        VI heads(peak+1,-1),next(g.r,-1),prev(g.r,-1),old(g.r,-1);
        auto add=[&](int i){
            if(old[i]>=0){
                if(next[i]>=0)prev[next[i]]=prev[i];
                if(prev[i]>=0)next[prev[i]]=next[i];else heads[old[i]]=next[i];
            }
            int w=g.mark[i].w;
            int d=mode==0?due[i]:mode==1?(peak*int64_t(due[i])/w):0;
            old[i]=d;prev[i]=-1;next[i]=heads[d];heads[d]=i;
            if(next[i]>=0)prev[next[i]]=i;
            cur=min(cur,d);
        };
        process(g.big,add);
        while(remaining){
            while(cur<=peak&&heads[cur]<0)cur++;
            assert(cur<=peak);
            int i=heads[cur];heads[cur]=next[i];
            if(heads[cur]>=0)prev[heads[cur]]=-1;
            if(due[i]>0)process(i,add);
        }
        return end();
    }
};
}// namespace feedback
