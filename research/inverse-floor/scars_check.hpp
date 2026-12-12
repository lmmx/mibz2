#pragma once
#include "sparse.hpp"
#include <chrono>
#include <fstream>
using namespace chains;
using namespace std;
using Clock=chrono::steady_clock;
u read32(istream&f){u x;f.read((char*)&x,4);assert(f);return x;}
uint64_t elapsed(Clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-t).count();
}
struct Dense{
    V<u> psi;
    Bytes f;
    V<Start> tags;
    explicit Dense(const Builder&b):psi(b.n){
        array<u,256> c{};
        for(auto x:b.l)c[x.a]+=x.last-x.first;
        for(u a=0;a<256;++a){
            u k=c[a];c[a]=f.size();f.insert(f.end(),k,byte_t(a));
        }
        for(auto x:b.l)for(u j=x.first;j<x.last;++j)psi[c[x.a]++]=j;
        for(u i=0;i<b.n;i++){
            auto a=f[i];
            u j=psi[i],k=1;
            while(k<4&&f[j]==a){++k;j=psi[j];}
            if(k==4)tags.push_back({i,a,f[j]});
        }
    }
};
uint64_t marks=0,full=0,invalid=0,accepted=0,constant=0,hand=0;
void check(const Bytes&raw,const V<Start>&sorted,const Edits&ed){
    V<Start> ok;
    u tail=0,i=0;
    while(i<raw.size()){
        byte_t a=raw[i++];++tail;
        if(i+3<=raw.size()&&a==raw[i]&&a==raw[i+1]&&a==raw[i+2]){
            i+=3;tail+=3;
            if(i==raw.size()){assert(!ed.valid);++invalid;return;}
            byte_t n=raw[i++];tail+=n;
            ok.push_back({i-5,a,n});
        }
    }
    assert(is_sorted(sorted.begin(),sorted.end())&&ed.valid&&ed.ok==ok&&ed.end==tail);
    accepted+=ok.size();
}
void episode(V<u>&,u,u,const Bytes&);
void tiny(u k,u limit){
    for(u n=1,d=k;n<=limit;++n,d*=k)for(u z=0;z<d;++z){
        V<u> w;
        for(u i=0,x=z;i<n;++i,x/=k){
            byte_t a=x%k;
            if(w.empty()||byte_t(w.back())!=a)w.push_back(a);
            w.back()+=256;
        }
        episode(w,0,0,{});
    }
}
void handmade(){
    for(u a=0;a<256;++a)for(u b=0;b<256;++b)for(u n:{4,5,8,9,10,14,15,16}){
        Bytes raw(n,byte_t(a));
        for(u j=4;j<n;j+=5)raw[j]=byte_t(b);
        V<Start> starts;
        for(u i=0;i<n;i++){
            u j=1;
            while(j<4&&raw[(i+j)%n]==raw[i])++j;
            if(j==4)starts.push_back({i,raw[i],raw[(i+4)%n]});
        }
        Edits ed(n,starts);check(raw,starts,ed);++hand;
    }
}
