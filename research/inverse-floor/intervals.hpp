#pragma once
#include "residence.hpp"
namespace residence{
// Set of selected deadlines. Keys 1..m. Hierarchy for largest key
// deletion independent of the number of lines in the cache.
struct Deadlines{
    V<V<wide>> level;
    u size=0;
    explicit Deadlines(u n){
        for(++n;;){
            n=(n+63)>>6;
            level.emplace_back(n,0);
            if(n==1)break;
        }
    }
    void add(u i){
        size++;
        for(auto&a:level){
            auto&v=a[i>>6];bool empty=!v;
            assert(!(v&(wide(1)<<(i&63))));
            v|=wide(1)<<(i&63);
            if(!empty)break;
            i>>=6;
        }
    }
    bool has(u i)const{return (level[0][i>>6]>>(i&63))&1;}
    void erase(u i){
        assert(size&&has(i));size--;
        for(auto&a:level){
            auto&v=a[i>>6];
            v&=~(wide(1)<<(i&63));
            if(v)break;
            i>>=6;
        }
    }
    u last()const{
        assert(size);u j=0;
        for(auto it=level.rbegin();it!=level.rend();it++){
            auto v=(*it)[j];assert(v);j=(j<<6)+63-std::countl_zero(v);
        }
        return j;
    }
};
struct Intervals{
    V<u> previous,next,initial,work,first;
    void build(const Chain&c){
        u n=c.count();
        previous.resize(n+1);next.assign(n+1,0);work.resize(n+1);work[0]=0;
        initial.clear();V<u> time(c.lines);
        first.assign(n+1,0);
        // Store counts by index of the previous observation. All
        // charged demands through j have predecessor <= j.
        V<u> tree(n+2,0);
        for(u i=1;i<=n;i++){
            u line=c.line(i),j=time[line];time[line]=i;
            previous[i]=j;
            work[i]=work[i-1]+c.cost(i);
            if(c.cost(i)){
                if(!j)initial.push_back(i);
                else next[j]=i;
                u v=0;
                for(u k=j+1;k;k&=k-1)v+=tree[k];
                for(u k=j+1;k<=n;k+=k&-k)tree[k]++;
                assert(v>=work[j]);first[i]=v-work[j];
            }
        }
    }
    void best(const Chain&c,u cap,V<u>&prefix)const{
        u n=c.count();
        prefix.resize(n+1);prefix[0]=0;
        Deadlines d(n);
        for(u i=0;i<std::min(cap,u(initial.size()));i++)d.add(initial[i]);
        for(u i=1;i<=n;i++){
            prefix[i]=prefix[i-1]+c.cost(i);
            if(d.has(i)){assert(c.cost(i));prefix[i]--;d.erase(i);}
            u end=next[i];
            if(end&&cap){
                if(d.size<cap)d.add(end);
                else{
                    u k=d.last();
                    if(k>end){d.erase(k);d.add(end);}
                }
            }
        }
        assert(!d.size);
    }
    // For the work between previous[i] and i, independent even
    // of any initial contents or any subset of the given offers.
    u span(u i,u cap,const V<u>&prefix)const{
        u a=prefix[i-1]-prefix[previous[i]];
        return std::max(cap,std::max(a,first[i]))-cap;
    }
    u steps(u i)const{return work[i-1]-work[previous[i]];}
};
}
