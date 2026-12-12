#pragma once
#include "interval.hpp"
namespace tally {
struct Inv {
    struct Part{int l,h,at,total;};
    struct Totals{
        Price ntiles=0,entries=0,prefix=0,rank=0,select=0,inspect=0,opened=0,runs=0,letters=0,
            coarse=0,interior=0,steps=0;
    }b;
    int n,p,size;
    const vector<Run>& input;
    Cuts c{};
    std::array<vector<Part>,256> q;
    Bytes seen;
    vector<int> origin;
    Inv(const Column& a,int width):n(a.n),p(a.primary),size(width),input(a.runs) {
        Cuts h{},prior{};
        vector<int> live;
        for(int k=0;k<int(input.size());k+=size){
            int r=min(k+size,int(input.size()));
            ++b.ntiles;origin.push_back(input[k].source);
            seen.push_back(0);
            for(int j=k;j<r;j++){
                auto& t=input[j];int a=t.symbol;
                if(!h[a])live.push_back(a);
                h[a]+=t.len;
            }
            for(int x:live){
                q[x].push_back({k,r,prior[x],h[x]});
                prior[x]+=h[x];h[x]=0;++b.entries;
            }
            live.clear();
        }
        origin.push_back(n);
        std::partial_sum(prior.begin(),prior.begin()+256,c.begin()+1);
        assert(c.back()==n);
    }
    int left(Part t)const{return origin[t.l/size];}
    int right(Part t)const{return origin[t.l/size+1];}
    void open(Part t){
        ++b.inspect;
        if(!seen[t.l/size]){
            seen[t.l/size]=1;++b.opened;b.runs+=t.h-t.l;b.letters+=right(t)-left(t);
        }
    }
    Range rank(int a,int x,bool exact){
        ++b.rank;b.coarse+=!exact;
        if(x==0)return {0,0};
        if(x==n){int z=c[a+1]-c[a];return {z,z};}
        auto& v=q[a];int l=0,h=v.size();
        while(l<h){int j=(l+h)/2;++b.prefix;if(right(v[j])<=x)l=j+1;else h=j;}
        if(l==int(v.size())){int z=c[a+1]-c[a];return {z,z};}
        auto t=v[l];
        if(x<=left(t))return {t.at,t.at};
        ++b.interior;
        int u=t.at+max(0,t.total-(right(t)-x)),z=t.at+min(t.total,x-left(t));
        if(u==z||(!exact&&!seen[t.l/size]))return {u,z};
        open(t);int y=t.at;
        for(int i=t.l;i<t.h&&input[i].source<x;++i){
            auto& r=input[i];++b.steps;
            if(r.symbol==a)y+=min(r.len,x-r.source);
        }
        assert(u<=y&&y<=z);return {y,y};
    }
};
}
