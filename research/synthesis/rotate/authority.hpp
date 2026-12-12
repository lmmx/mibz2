#pragma once
#include "rotation.hpp"
#ifdef VARIABLE
#include "dispatch.hpp"
#else
#include "model.hpp"
#endif
namespace policy {
using rotor::A;using rotor::B;
struct Time{
    A issue,retire,free;
    u finish=0,pending=0;
    Time(const Delivery &d,const Demand &work,const B &flip,const A *lower=nullptr):
        issue(d.m),retire(d.m),free(d.m) {
        auto need=rotor::release(flip);
        u done=0,next=0,queue=0,available=0;
        auto pay=[&](u t){
            auto drain=std::min(queue,t-done);queue-=drain;
            available+=t-done-drain;done=t;
        };
        auto publish=[&](){
            pay(retire[next]);
            queue+=work.bytes[next+1]-work.bytes[next];
            pending=std::max(pending,queue);next++;
        };
        for(u i=0;i<d.m;i++){
            u t=i?issue[i-1]+1:0;
            if(need[i]!=d.m){
                u q=need[i];assert(q<i);
                t=std::max(t,issue[q]+d.ticks[q]);
            }
            if(lower)t=std::max(t,(*lower)[i]);
            issue[i]=t;
            retire[i]=std::max(t+d.ticks[i],i?retire[i-1]+1:0);
            while(next<i&&retire[next]<=t)publish();
            pay(t);free[i]=available;
        }
        while(next<d.m)publish();
        finish=done+queue;
        assert(finish==available+work.bytes.back());
    }
};
struct Layout{
    A q;
    u f;
    explicit Layout(const Delivery &d):q(d.m),f(d.active){
        A at(d.s.size());u k=0;
        for(u i=0;i<d.m;i++){
            u line=d.cursor[i]/16;
            if(!at[line])at[line]=++k;
            q[i]=at[line];
        }
        assert(k==f);
    }
    A limits(const Delivery &d,const A&budget,u lead)const{
        A h(f+1,f);
        for(u k=f;k>0;k--){
            u a=(lead+budget[d.first[k-1]])/2;
            assert(a>=2*k);
            h[k]=std::min(k==f?f:h[k+1],a-k);
            assert(h[k]>=std::min(k+1,f));
        }
        return h;
    }
};
struct Record{
    Bill delivered,prepared,sparse;
    u e512=0,p512=0,after=0,flips=0,dmax=0,unseen=0;
    wide work=0;
    Record(const Delivery &d,const Layout&l,const Time &t,const B &s){
        u f=l.f,m=d.m;
        A native(f+1);std::iota(native.begin(),native.end(),0u);
        auto r=rotor::owner(s);
        u first=rotor::first(s),seed=0;
        for(u i=0;i<m;i++){
            u row=l.q[i];
            if(i<=first&&first<m){
                native[row]=1;seed=std::max(seed,row);
            }
            if(!s[i])continue;
            flips++;
            u distance=r[i]>i?r[i]-i:m+r[i]-i;
            dmax=std::max(dmax,distance);
            work+=distance;
            for(u j=i;j<i+distance;j++){
                u k=j+1>=m?j+1-m:j+1;
                native[l.q[k]]=std::min(native[l.q[k]],row);
            }
        }
        assert(work==(flips?m:0));
        A by(f+1),front(f+1);
        for(u rank=1;rank<=f;rank++){
            ++by[native[rank]];
            front[native[rank]]=std::max(front[native[rank]],rank);
        }
        u total=0,later=0,seen=0;
        for(u i=0;i<m;i++){
            if(s[i]){
                u cnt=r[i]>i?r[i]-i:m+r[i]-i;
                for(u j=i;j<i+cnt&&j+1<m;j++)seed=std::max(seed,l.q[j+1]);
            }
            seed=std::max(seed,l.q[i]);
            if(d.fresh[i]){
                seen++;total+=by[seen];later=std::max(later,front[seen]);
                assert(total>=seed&&seed>=seen&&later>=total);
                delivered.due(2*seen,t.free[i],i);
                prepared.due(2*(seen+total),t.free[i],i);
                if(seen==std::min(512u,f))e512=total,p512=seed;
                after=std::max(after,total-seen);
                unseen=std::max(unseen,later-seen);
            }
            sparse.due(2*(seen+seed),t.free[i],i);
        }
        assert(seen==f&&total==f);
    }
};
} // namespace policy
