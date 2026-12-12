#pragma once
#include "islands_bound.hpp"
namespace residence{
struct Paths{
    struct Pick{
        wide hash=0,gain=0;
        u erased=0,runs=0,m1=0,m2=0,work=0,peak=0;
    };
    V<fee> price;
    V<b> flag;
    i64 choose(u lambda,u toll){
        flag.resize(price.size());
        i64 buy=-i64(toll),out=0;
        for(u i=0;i<price.size();i++){
            bool start=buy<out-toll;
            buy=std::max(buy,out-toll)+price[i]-lambda;
            bool sale=out<buy;
            flag[i]=b(2*start+sale);
            out=std::max(buy,out);
        }
        bool on=false;
        for(u i=u(price.size());i--;){
            auto v=flag[i];on|=bool(v&1);flag[i]=on;
            if(v&2)on=false;
        }
        return out;
    }
    V<u> next,seen;
    u optimal(const Chain&c,u cap){
        u n=c.n;next.resize(n);seen.assign(c.lines,n);
        u count=0,loss=0;
        for(u i=n;i--;){
            auto x=c.rows[i];next[i]=seen[x];count+=seen[x]==n;seen[x]=i;
        }
        if(count<=cap)return 0;
        Deadlines d(n);
        for(u i=0;i<n;i++){
            if(d.has(i))d.erase(i);
            if(next[i]<n){
                if(d.size<cap)d.add(next[i]);
                else{
                    auto j=d.last();
                    if(j>next[i]){d.erase(j);d.add(next[i]);}
                    loss++;
                }
            }
        }
        return loss+count-cap;
    }
    Chain kept;
    Pick result(const Chain&c,u lambda,u toll){
        Pick z;
        i64 expected=choose(lambda,toll),gain=0;
        kept.lines=c.lines;kept.n=kept.offers=0;kept.rows.clear();
        u segment=0;
        for(u i=0;i<c.n;i++){
            if(flag[i]){
                if(!segment){z.runs++;gain-=toll;}
                z.erased++;gain+=i64(price[i])-lambda;
                z.peak=std::max(z.peak,++segment);
            }else{
                segment=0;kept.see(c.rows[i],true);z.hash=z.hash*509+i+1;
            }
        }
        assert(expected==gain&&gain>=0&&kept.n+z.erased==c.n);
        z.gain=gain;
        z.m1=optimal(kept,512);z.m2=optimal(kept,4096);
        z.work=4*kept.n+8*z.m1+24*z.m2;
        return z;
    }
};
}
