#pragma once
#include "paths.hpp"
namespace paths {
// Slow independent verifier. Explicitly track surviving ranks and
// compare every substring after a stage on tiny examples.
inline void verify(const Order& a,const Pick& p,const Order& b,const Grammar& g){
    vector<int> A(a.n),B(b.n),ord(a.n,-1),st;
    for(int i=0;i<int(a.e.size());i++){
        auto x=a.e[i];
        for(int k=0;k<x.w;k++)A[x.f+k]=i;
        if(p.next[i]<0)continue;
        auto y=a.e[p.next[i]];
        for(int t=std::max(x.l,y.f);t<std::min(x.l+x.w,y.f+y.w);t++)ord[t]=-2;
    }
    int m=0;
    for(int& t:ord)if(t==-1)t=m++;
    assert(m==b.n&&ord[a.p]==b.p);
    for(int i=0;i<int(b.e.size());i++){
        auto x=b.e[i];
        for(int k=0;k<x.w;k++)B[x.f+k]=i;
    }
    int y=0;
    for(int j=0;j<a.n;j++)if(ord[j]>=0){
        Bytes u,v;int r=j;
        do{
            auto x=a.e[A[r]];g.spell(x.word,u,st);
            r=x.l+r-x.f;
        }while(ord[r]==-2);
        auto x=b.e[B[y]];
        g.spell(x.word,v,st);
        assert(x.l+y-x.f==ord[r]&&u==v);++y;
    }
}
struct Answer {
    Bytes bytes;
    int visits=0;
    bool full=false,legal=false;
};
inline Answer readout(const Order& a,const Grammar& g,int n){
    Answer b;
    vector<int> at(a.n),stack;
    for(int i:a.F){
        auto v=a.e[i];
        std::fill_n(at.begin()+v.f,v.w,i);
    }
    int x=a.p;
    Bytes z;z.reserve(n);
    do{
        auto v=a.e[at[x]];
        x=x-v.f+v.l;++b.visits;
        g.spell(v.word,z,stack);
    }while(x!=a.p);
    if(int(z.size())!=n)return b;
    b.full=true;
    int c=-1,k=0;
    for(int y:z){
        if(k==4){b.bytes.insert(b.bytes.end(),y,Byte(c));k=0;c=-1;}
        else{b.bytes.push_back(Byte(y));k=y==c?k+1:1;c=y;}
    }
    b.legal=k!=4;
    return b;
}
}
