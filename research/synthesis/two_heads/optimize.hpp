#pragma once
#include "../rotate/rotation.hpp"
namespace tworeg {
using namespace rotor;
using std::max;
using std::min;
using Size=uint64_t;
struct Cost {
    U start=0,other=0,retired=0,finish=0;
    void issue(U latency,U stores){
        retired=max(retired+1,start+latency);
        finish=max(finish,retired)+stores;
    }
    void advance(U latency,bool turn){
        U ready=start+latency;
        if(turn){
            start=max(start+1,other);
            other=max(start,ready);
        }else{
            start=ready;
            other=max(start,other);
        }
    }
};
struct Path: Cost {
    U allowance=0,parent=0;
    bool dominates(const Path&b)const{
        return allowance>=b.allowance&&start<=b.start&&other<=b.other&&
               retired<=b.retired&&finish<=b.finish;
    }
};
struct Answer {
    B s;
    U finish=0;
    U width=0;
    Size reached=0,attempts=0;
};
// First switch at index 0 fixes the seed and removes the wrap-around
// condition since q[0]==1. No physical charge for state assignment here.
inline Answer best(const A &q,const A &h,const B&speed,const A&stores){
    U n=q.size();
    assert(n>0&&q[0]==1&&speed.size()==n&&stores.size()==n+1);
    std::vector<Path> states(1),next;
    states[0].allowance=h.size()-1;
    A history;history.reserve(3*n);
    Path final;
    final.finish=UINT32_MAX;
    Answer z;z.s.resize(n);
    for(U i=0;i<n;i++){
        auto put=[&](const Path&p){
            z.attempts++;
            for(auto &r:next)if(r.dominates(p))return;
            for(U j=0;j<next.size();){
                if(p.dominates(next[j])){next[j]=next.back();next.pop_back();}
                else ++j;
            }
            next.push_back(p);
        };
        next.clear();
        for(auto u:states){
            if(q[i]>u.allowance)continue;
            u.issue(speed[i],stores[i+1]-stores[i]);
            U link=u.parent;
            if(i+1==n){
                if(u.finish<final.finish)final=u;
                continue;
            }
            // Can serve the next issue in the same lane, or swap lanes.
            if(i>0){
                Path same=u;
                same.advance(speed[i],false);same.parent=2*link;
                put(same);
            }
            u.allowance=h[q[i]];
            u.advance(speed[i],true);u.parent=2*link+1;
            put(u);
        }
        if(i+1==n)break;
        assert(!next.empty());
        for(auto &u:next){
            U k=history.size();
            assert(k<UINT32_MAX/2);
            history.push_back(u.parent);
            u.parent=k;
        }
        z.width=max(z.width,U(next.size()));
        z.reached+=next.size();
        next.swap(states);
    }
    assert(final.finish<UINT32_MAX);
    z.finish=final.finish;
    U k=final.parent;
    z.s[n-1]=n==1;
    for(U i=n-1;i-->0;){
        z.s[i]=history[k]&1;
        k=history[k]>>1;
    }
    assert(z.s[0]&&fits(q,h,z.s));
    return z;
}
inline B earliest(const B&speed){
    U n=speed.size();
    Cost x;
    B choose(n);
    for(U i=0;i<n;i++){
        choose[i]=x.other<=x.start+speed[i];
        x.advance(speed[i],choose[i]);
    }
    return choose;
}
// Require t_i at every request i. +1 gap, given on entry. The two
// machines have complete state only through their availability times.
struct Constraints{
    B forced,allowed;
    bool ok=true;
    Constraints(const A &time,const B&speed):forced(time.size()),allowed(time.size(),1){
        U n=time.size(),until=0;
        for(U i=0;i+1<n;i++){
            if(time[i]+speed[i]>time[i+1])forced[i]=1;
            if(until>time[i+1])allowed[i]=0;
            if(forced[i]&&!allowed[i])ok=false;
            until=max(until,time[i]+speed[i]);
        }
    }
    // Return empty if impossible. H(q)>=q. An eligible site with
    // allowance f can always be included. One is necessary for any turn.
    B match(const A&q,const A&h)const{
        if(!ok)return {};
        U n=q.size(),f=h.size()-1,anchor=n;
        for(U i=0;i<n;i++)if(allowed[i]&&h[q[i]]==f){anchor=i;break;}
        B z(n);
        if(anchor==n)return first(forced)==n?z:B{};
        U r=q[anchor];
        for(U k=n;k;k--){
            U i=(anchor+k-1)%n;
            z[i]=allowed[i]&&r<=h[q[i]];
            if(forced[i]&&!z[i])return {};
            r=z[i]?q[i]:max(q[i],r);
        }
        assert(fits(q,h,z));
        return z;
    }
};
} // namespace tworeg
