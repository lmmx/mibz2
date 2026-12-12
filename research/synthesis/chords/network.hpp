#pragma once
#include "../chains/paths.hpp"
#include <array>
namespace chords {
using namespace diag;
constexpr int OUT=0,IN=1;
struct Arc {
    int at[2],w,label;
    int next[2]={-1,-1};
    int peer(int v)const{return at[0]^at[1]^v;}
};
struct List {
    int a=-1,b=-1;
    bool empty()const{return a<0;}
};
struct Joint {
    List l[2];int w=0;
};
struct Net {
    vector<Joint> v;
    vector<Arc> e;
    int mark=-1,n=0; // mark is the unique width-one arrival
    int order()const{return v.size();}
    int size()const{return e.size();}
    int vertex(){
        int i=order();v.emplace_back();return i;
    }
    int add(int i,int j,int w,int label){
        assert(w>0&&label>=0); // allow empty connector words
        int t=size();e.push_back({{i,j},w,label});n+=w;v[j].w+=w;return t;
    }
    void append(List& a,List b,int s){
        if(b.empty())return;
        if(a.empty())a=b;
        else{e[a.b].next[s]=b.a;a.b=b.b;}
    }
    void join(int i,int s){append(v[e[i].at[s]].l[s],{i,i},s);}
    template<class Call> void each(int i,int s,Call f)const{
        for(int j=v[i].l[s].a;j>=0;j=e[j].next[s])f(j);
    }
    template<class Call> void incident(int i,Call f)const{
        for(int s:{OUT,IN})each(i,s,f);
    }
    void load(const Column& c){
        paths::Order o;o.load(c);
        v.resize(o.e.size());int f=0,l=0;
        while(n<c.n){
            int i=o.L[l],j=o.F[f];
            auto x=o.e[i],y=o.e[j];
            int a=x.l+x.w,b=y.f+y.w;
            if(n==c.primary)mark=size();
            int t=add(i,j,std::min(a,b)-n,x.word);
            for(int s:{OUT,IN})join(t,s);
            l+=n==a;f+=n==b;
        }
        assert(mark>=0&&e[mark].w==1&&n==c.n);
    }
};
struct Bill {
    int keep=0,primary=0,orientation[2]={},votes[2]={},rank=0;
    int seed=0,chosen=0,tree=0,opened=0,extension=0;
    int arcs=0,closed=0,height=0,reach=0,counts=0,depth=0;
    int no_loop=0,loops=0,cw=0,ccw=0,turn=0,folded=0,step=0;
    int nodes=0,pieces=0,powers=0,labels=0,passes=0,widest=0;
    long long mass=0,vol=0;
};
struct Ends {
    int x=-1,y=-1;
};
}
