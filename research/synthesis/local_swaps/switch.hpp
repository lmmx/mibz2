#pragma once
#include "../coarse/geometry.hpp"
#include <numeric>
#include <iostream>
#include <random>
namespace wiring {
using namespace coarse;
struct UF {
    V r;
    explicit UF(int n):r(n,-1){}
    int root(int j){
        int k=j;while(r[k]>=0)k=r[k];
        while(j!=k){int l=r[j];r[j]=k;j=l;}
        return k;
    }
    bool merge(int i,int j){
        i=root(i);j=root(j);
        if(i==j)return false;
        if(r[i]>r[j])std::swap(i,j);
        r[i]+=r[j];r[j]=i;return true;
    }
};
struct Edge{int x,y;int other(int t)const{assert(t==x||t==y);return x^y^t;}};
struct Public {
    V base,incoming;
    vector<Edge> sw;
    int start=0;
    int size()const{return base.size();}
    int count()const{return sw.size();}
    V circuit(const Bytes&flag)const{
        assert(int(flag.size())==count());
        V p=base;
        for(int i=0;i<count();i++)if(flag[i])std::swap(p[sw[i].x],p[sw[i].y]);
        return p;
    }
    // Find one single lap if there is one, without reading a private flag.
    int splice(Bytes&f,V&p)const{
        f.assign(count(),0);
        UF a(size());int c=0;
        for(int i=0;i<size();i++)c+=!a.merge(i,base[i]);
        int need=c-1;
        for(int i=0;i<count()&&need;i++)if(a.merge(sw[i].x,sw[i].y)){
            f[i]=1;need--;
        }
        if(need)return 0;
        p=circuit(f);return c;
    }
};
inline Public prepare(const Model&q,int mark){
    Public x;x.start=mark;
    x.incoming.resize(q.m);x.base.resize(q.m);
    for(int i=0;i<q.m;++i)x.incoming[q.dest[i]]=q.word[i];
    for(auto u:q.cells){
        assert(u.n<=2);
        int j=u.pos;
        for(int k=u.first;k<u.last;++k){
            auto a=q.parts[k];
            for(int i=0;i<a.n;++i)x.base[q.x[j++]]=q.dest[a.t+i];
        }
        if(u.last>u.first+1)x.sw.push_back({q.x[u.pos],q.x[u.pos+1]});
        assert(j==u.pos+u.n);
    }
    return x;
}
inline Bytes answers(const Model&q,const Data&d,const Public&x){
    auto v=q.actual(d.letters);
    Bytes f(x.count());
    for(int i=0;i<x.count();++i){
        auto a=x.sw[i];f[i]=d.letters[a.x]>d.letters[a.y];
        assert(d.letters[a.x]!=d.letters[a.y]);
    }
    auto actual=x.circuit(f);
    for(int i=0;i<x.size();i++)assert(actual[i]==q.dest[v[i]]);
    return f;
}
inline V inverse(const V&p){
    V a(p.size(),-1);
    for(int k=0;k<int(p.size());++k){assert(a[p[k]]<0);a[p[k]]=k;}
    return a;
}
inline V order(const V&p){
    int n=p.size(),k=0;
    V a(n,-1);for(int i=0;i<n;i++){assert(a[k]<0);a[k]=i;k=p[k];}
    assert(k==0);return a;
}
// An occurrence at the right endpoint of a chord stores the left endpoint
// and conversely. Ignore unpaired rows. Earlier/later interlacings are
// detected by monotone stacks of these endpoints.
inline Bytes mobile(const Public&g,const V&p){
    V pos=order(p),to(g.size(),-1),name(g.size(),-1),stk;
    Bytes a(g.count(),0);
    for(int j=0;j<g.count();++j){
        int x=pos[g.sw[j].x],y=pos[g.sw[j].y];
        to[x]=y;to[y]=x;name[x]=name[y]=j;
    }
    for(int i=g.size();i-->0;)if(to[i]>=0){
        while(!stk.empty()&&to[stk.back()]<to[i])stk.pop_back();
        if(to[i]>i&&!stk.empty()&&stk.back()<to[i])a[name[i]]=1;
        stk.push_back(i);
    }
    stk.clear();
    for(int i=0;i<g.size();++i)if(to[i]>=0){
        while(!stk.empty()&&to[stk.back()]>to[i])stk.pop_back();
        if(to[i]<i&&!stk.empty()&&stk.back()>to[i])a[name[i]]=1;
        stk.push_back(i);
    }
    return a;
}
// Two public matchings. Edge 2i is on switch inputs; 2i+1 on their images.
struct Graph {
    int n,k;
    vector<Edge> edges;
    V a[2];
    Graph(const Public&g):n(g.size()),k(g.count()){
        a[0].assign(n,-1);a[1].assign(n,-1);
        for(auto e:g.sw){
            add(e,0);
            add({g.base[e.x],g.base[e.y]},1);
        }
    }
    void add(Edge e,int s){
        assert(a[s][e.x]<0&&a[s][e.y]<0&&e.x!=e.y);
        a[s][e.x]=a[s][e.y]=int(edges.size());edges.push_back(e);
    }
    template<class F>void parts(const Bytes&skip,F fn)const{
        Bytes seen(n);
        V path,es;
        auto edge=[&](int s,int x){
            int e=a[s][x];return e<0||skip[e>>1]?-1:e;
        };
        for(int ring=0;ring<2;++ring)for(int i=0;i<n;++i){
            if(seen[i])continue;
            int b=edge(0,i),c=edge(1,i);
            if(!ring&&b>=0&&c>=0)continue;
            int x=i,side=b<0;path.clear();es.clear();
            while(!seen[x]){
                seen[x]=1;path.push_back(x);
                int e=edge(side,x);if(e<0)break;
                es.push_back(e);
                x=edges[e].other(x);side^=1;
            }
            assert((es.size()==path.size())==bool(ring));
            fn(path,es,ring);
        }
    }
    // No values supplied to this selection. Removing both occurrences
    // of a chosen variable can only split these components.
    Bytes cut(int cap,int&cycles,int&longest,int&paid,bool open=false)const{
        Bytes a(k);
        longest=cycles=paid=0;
        parts(Bytes(k),[&](const V&p,const V&e,bool ring){
            int h=p.size();longest=std::max(h,longest);cycles+=ring;
            for(int j=cap;j<h;j+=cap){a[e[j-1]>>1]=1;paid++;}
            if(ring&&(open||h>cap)){a[e.back()>>1]=1;paid++;}
        });
        return a;
    }
};
inline int sum(const Bytes&v){return std::accumulate(v.begin(),v.end(),0);}
}
