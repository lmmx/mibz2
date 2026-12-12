#pragma once
#include "contract.hpp"
namespace trees {
inline void verify(const Product& t){
    auto& a=t.a;auto& b=t.out;auto& g=t.g;
    vector<int> first(a.n,-1),after(b.n,-1),keep(a.n,-1),st;
    for(int i=0;i<int(a.e.size());i++){
        auto v=a.e[i];
        std::fill_n(first.begin()+v.f,v.w,i);
    }
    for(int i=0;i<int(b.e.size());i++){
        auto v=b.e[i];
        std::fill_n(after.begin()+v.f,v.w,i);
    }
    int n=0,m=0;
    for(auto e:t.h.edges)for(int k=0;k<e.w;k++,n++)if(!e.internal)keep[n]=m++;
    assert(m==b.n&&b.p==keep[a.p]);
    vector<int> yesterday;int prev=-2;
    for(int i=0;i<a.n;i++)if(keep[i]>=0){
        int j=i;Bytes known,got;
        vector<int> path;
        do{
            int u=first[j];path.push_back(u);
            auto e=a.e[u];g.spell(e.word,known,st);j=e.l+j-e.f;
        }while(keep[j]<0);
        int v=after[keep[i]];auto r=b.e[v];
        g.spell(r.word,got,st);
        assert(known==got&&int(got.size())==g.len(r.word)&&keep[j]==r.l+keep[i]-r.f);
        bool same=prev==i-1&&path==yesterday;
        assert(same==(keep[i]>r.f));prev=i;yesterday=path;
    }
}
inline std::optional<Bytes> deliver(const Order& o,const Grammar& g,int n){
    vector<int> at(o.n),st;
    for(int i:o.F){
        auto v=o.e[i];
        std::fill_n(at.begin()+v.f,v.w,i);
    }
    int p=o.p;
    Bytes raw;raw.reserve(n);
    do{
        auto x=o.e[at[p]];
        g.spell(x.word,raw,st);
        p+=x.l-x.f;
    }while(p!=o.p);
    if(int(raw.size())!=n)return {};
    Bytes out;
    int k=0,c=-1;
    for(int y:raw){
        if(k==4){out.insert(out.end(),y,Byte(c));k=0;c=-1;}
        else{out.push_back(Byte(y));k=y==c?k+1:1;c=y;}
    }
    if(k==4)return {};
    return out;
}
}
