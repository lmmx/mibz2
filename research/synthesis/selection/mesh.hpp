#pragma once
#include "../complement/program.hpp"
#include "flow.hpp"
namespace selectq {
using namespace rest;
struct Fees {Price step=4,join=0,gap=0,word=1,desc=8;};
struct Mode {
    Price n=0,build=0,labels=0,memory=0,fragments=0,active=0,letters=0,flat=0;
    Price score(Fees f)const{return n*f.step+build*f.join+labels*f.desc+memory*f.word+fragments*f.gap;}
    Mode& operator+=(const Mode& b){
        n+=b.n;build+=b.build;labels+=b.labels;memory+=b.memory;fragments+=b.fragments;
        active+=b.active;letters+=b.letters;flat+=b.flat;return *this;
    }
};
struct Vertex {
    int w,span,d;
    vector<int> from; // -1 for any uncovered interval
    vector<int> children;
};
struct Mesh {
    vector<Vertex> v;
    int n;
    int size()const{return int(v.size());}
    Mesh()=default;
    explicit Mesh(const Builder& u):v(u.heads.size()),n(u.col.n) {
        vector<int> id(u.g.size(),-1);
        using Ticket=std::pair<int,int>;
        vector<vector<Ticket>> incoming(size());
        for(int i=0;i<size();i++){
            int h=u.heads[i];
            auto& a=v[i];
            id[h]=i;a.w=u.width(h);a.span=u.g[h].span;a.d=-1;
            for(int j=h;j>=0;j=u.g[j].next){
                a.d+=1+u.g[j].count;
                for(int t=0;t<u.g[j].count;t++){
                    auto e=u.children[u.g[j].begin+t];int p=id[e.id];
                    assert(p>=0&&p<i&&v[p].w>a.w);
                    incoming[p].push_back({e.delta,i});
                    a.children.push_back(p);
                }
            }
        }
        for(int i=0;i<size();i++){
            auto& a=v[i];
            std::sort(incoming[i].begin(),incoming[i].end());
            int x=0;
            for(auto [y,p]:incoming[i]){
                assert(y>=x);
                if(y>x)a.from.push_back(-1);
                a.from.push_back(p);x=y+v[p].w;
            }
            assert(x<=a.w);
            if(x<a.w)a.from.push_back(-1);
        }
    }
    void valid(const Bytes& x)const{
        assert(int(x.size())==size());
        for(int i=0;i<size();i++)if(x[i])for(int j:v[i].children)assert(x[j]);
    }
    Mode measure(const Bytes& x)const{
        valid(x);
        Mode s;s.n=n;
        for(int i=0;i<size();i++)if(x[i]) {
            auto& a=v[i];
            s.n-=Price(a.w)*a.d;
            s.build+=a.d;
            s.flat+=a.span;
            s.active++;
            int used=0,live=0;
            bool old=true;
            for(int p:a.from){
                bool paid=p>=0&&x[p];
                s.fragments+=old&&!paid;old=paid;
                if(paid)used+=v[p].w;else ++live;
            }
            assert((bool(live)==(a.w!=used))&&used<=a.w);
            if(live&&a.span>1){++s.labels;s.memory+=a.span;}
            s.letters+=live&&a.span==1;
        }
        return s;
    }
    std::pair<Mode,Bytes> optimum(Fees f)const{
        int m=size();
        Flow g(m*2);
        g.offset=Price(n)*f.step;
        for(int i=0;i<m;i++){
            auto& a=v[i];
            g.unary(i,Price(a.d)*(f.join-f.step*a.w));
            for(int j:a.children)g.add(i,j,INF);
            if(a.span>1)g.add(i,m+i,f.desc+f.word*a.span);
            int prev=i;
            for(int p:a.from) {
                int x=p<0?g.sink:p;
                g.add(m+i,x,INF);
                g.add(prev,x,f.gap);
                prev=x;
            }
        }
        Price best=g.solve();Bytes chosen(m);
        for(int i=0;i<m;++i)chosen[i]=g.d[i]>=0;
        auto s=measure(chosen);
        assert(best==s.score(f));
        return {s,chosen};
    }
    Bytes threshold(int h)const {
        Bytes x(size());
        for(int i=0;i<size();i++)x[i]=v[i].w>h;
        return x;
    }
    void use(const Bytes& x,Residual& r)const{
        r.selection.resize(r.u.g.size());
        for(int i=0;i<size();i++)if(x[i]){
            for(int j=r.u.heads[i];j>=0;j=r.u.g[j].next)r.selection[j]=1;
        }
        r.build();
        auto s=measure(x);
        assert(r.q.n==s.n&&r.q.edge==s.fragments&&r.q.inner==s.active&&r.q.span==unsigned(s.flat));
    }
};
}
